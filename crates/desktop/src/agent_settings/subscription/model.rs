//! The plan as a model of the harness (`sid_harness::ports::Model`): each call starts the
//! person's program, hands it the prompt and the pictures, and reads its answer.

use std::{
    fs,
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use sid_harness::{
    ports::{Error, ErrorKind, Model, ModelRequest, ModelResponse, Usage},
    recover,
};

use super::{
    Subscription, claude, codex, find,
    process::{self, Call, Trouble},
    prompt::{self, Prompt},
};

/// How long a call waits for the program before it gives up: the harness's own limit for one
/// request, and the program has more to start than a request has.
pub(crate) const CALL_LIMIT: Duration = Duration::from_secs(180);

/// What a program answered.
pub(super) struct Reply {
    pub text: String,
    /// The model that answered, as the program names it; empty when it did not say.
    pub model: String,
    pub usage: Usage,
}

pub(crate) struct CliModel {
    subscription: Subscription,
    /// The model's name for the trace.
    name: String,
    /// What the program is told to run, or none to leave it to the program.
    model: Option<String>,
    effort: &'static str,
    timeout: Duration,
    /// A program to run in place of the one that is looked for: for a test.
    program: Option<PathBuf>,
}

impl CliModel {
    /// A model for the settings' `id`. `reasoning` is the harness's own word for how much to
    /// think (`none`, `low`, ...).
    pub(crate) fn new(
        subscription: Subscription,
        id: &str,
        reasoning: &str,
        timeout: Duration,
    ) -> Self {
        Self::named(subscription, subscription.program_model(id), id, reasoning, timeout)
    }

    /// The same for a quick job: with no model named, the plan's quick model.
    pub(crate) fn quick(
        subscription: Subscription,
        id: &str,
        reasoning: &str,
        timeout: Duration,
    ) -> Self {
        let model = if id.trim().is_empty() {
            subscription.quick().map(str::to_owned)
        } else {
            subscription.program_model(id)
        };
        Self::named(subscription, model, id, reasoning, timeout)
    }

    fn named(
        subscription: Subscription,
        model: Option<String>,
        id: &str,
        reasoning: &str,
        timeout: Duration,
    ) -> Self {
        let effort = match subscription {
            Subscription::Claude => claude::effort(reasoning),
            Subscription::ChatGpt => codex::effort(reasoning),
        };
        Self {
            subscription,
            name: model.clone().unwrap_or_else(|| {
                match id.trim() {
                    "" => subscription.program_title().to_owned(),
                    id => id.to_owned(),
                }
            }),
            model,
            effort,
            timeout,
            program: None,
        }
    }

    #[cfg(test)]
    pub(super) fn with_program(mut self, program: &Path) -> Self {
        self.program = Some(program.to_path_buf());
        self
    }

    fn once(&self, request: &ModelRequest) -> Result<ModelResponse, Error> {
        let program = self
            .program
            .clone()
            .or_else(|| find::find(self.subscription))
            .ok_or_else(|| self.missing())?;
        let prompt = prompt::flatten(request);
        let scratch = tempfile::Builder::new()
            .prefix("sid-plan-")
            .tempdir()
            .map_err(|error| local(&error))?;
        let reply = match self.subscription {
            Subscription::Claude => self.claude(&program, &prompt, scratch.path())?,
            Subscription::ChatGpt => self.codex(&program, &prompt, scratch.path())?,
        };
        Ok(ModelResponse {
            content: reply.text,
            model: if reply.model.is_empty() {
                self.name.clone()
            } else {
                reply.model
            },
            finish_reason: "stop".into(),
            usage: reply.usage,
            ..ModelResponse::default()
        })
    }

    fn claude(
        &self,
        program: &Path,
        prompt: &Prompt,
        folder: &Path,
    ) -> Result<Reply, Error> {
        let system = folder.join("system.txt");
        fs::write(&system, &prompt.system).map_err(|error| local(&error))?;
        let done = process::run(Call {
            program,
            args: claude::arguments(self.model.as_deref(), self.effort, &system),
            input: claude::input(&prompt.pieces),
            folder,
            unset: self.subscription.keys(),
            timeout: self.timeout,
        })
        .map_err(|trouble| self.trouble(&trouble))?;
        claude::reply(&done)
    }

    fn codex(
        &self,
        program: &Path,
        prompt: &Prompt,
        folder: &Path,
    ) -> Result<Reply, Error> {
        let pictures: Vec<PathBuf> = prompt::save_pictures(prompt, folder)?;
        let last = folder.join("last-message.txt");
        let mut strict = true;
        loop {
            let done = process::run(Call {
                program,
                args: codex::arguments(self.model.as_deref(), self.effort, strict, &last, &pictures),
                input: codex::input(prompt),
                folder,
                unset: self.subscription.keys(),
                timeout: self.timeout,
            })
            .map_err(|trouble| self.trouble(&trouble))?;
            if strict && codex::rejects_switches(&done) {
                strict = false;
                continue;
            }
            return codex::reply(&done, fs::read_to_string(&last).ok());
        }
    }

    fn missing(&self) -> Error {
        Error::new(
            ErrorKind::BadRequest,
            format!(
                "{} was not found on this computer. Install it and sign in with “{}”, then try again.",
                self.subscription.program_title(),
                self.subscription.sign_in(),
            ),
        )
    }

    fn trouble(&self, trouble: &Trouble) -> Error {
        let kind = match trouble {
            Trouble::TooSlow(_) => ErrorKind::Transport,
            Trouble::Start(_) => ErrorKind::BadRequest,
        };
        Error::new(
            kind,
            format!("{}: {trouble}.", self.subscription.program_title()),
        )
    }
}

fn local(error: &io::Error) -> Error {
    Error::new(
        ErrorKind::Other,
        format!("a folder for the call could not be made: {error}"),
    )
}

impl Model for CliModel {
    fn complete(&self, request: ModelRequest) -> Result<ModelResponse, Error> {
        let started = Instant::now();
        let mut attempts = 0;
        let answer = recover::with_retries(
            || {
                attempts += 1;
                self.once(&request)
            },
            |_| None,
            thread::sleep,
        )?;
        Ok(ModelResponse {
            latency: started.elapsed(),
            attempts,
            ..answer
        })
    }

    fn name(&self) -> &str {
        &self.name
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use sid_harness::ports::{Message, Role};
    use std::os::unix::fs::PermissionsExt;

    /// A program that stands in for `claude`: it reads the message from its input, and answers
    /// as Claude Code does in `stream-json`. `body` is the shell that decides what it says.
    fn program(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn model_with(subscription: Subscription, program: &Path) -> CliModel {
        CliModel::new(subscription, "anthropic/claude-sonnet-5.5", "none", Duration::from_secs(30))
            .with_program(program)
    }

    fn request() -> ModelRequest {
        ModelRequest {
            messages: vec![
                Message {
                    role: Role::System,
                    text: "Say ok.".into(),
                    ..Message::default()
                },
                Message {
                    role: Role::User,
                    text: "Go.".into(),
                    images: vec!["data:image/png;base64,iVBORw0KGgo=".into()],
                    ..Message::default()
                },
            ],
            ..ModelRequest::default()
        }
    }

    #[test]
    fn a_call_runs_the_program_and_reads_the_answer_it_gives() {
        let temp = tempfile::tempdir().unwrap();
        // It checks what it was given: the model, the system file and a picture in the message.
        let stand_in = program(
            temp.path(),
            "claude",
            r#"
model=""; system=""
while [ $# -gt 0 ]; do
  case "$1" in
    --model) model="$2"; shift;;
    --system-prompt-file) system="$(cat "$2")"; shift;;
  esac
  shift
done
input="$(cat)"
case "$input" in *'"type":"image"'*) seen=picture;; *) seen=none;; esac
printf '%s\n' '{"type":"result","is_error":false,"result":"model='"$model"' system='"$system"' '"$seen"'","usage":{"input_tokens":5,"output_tokens":2},"modelUsage":{"claude-sonnet-5-5":{}}}'
"#,
        );
        let model = model_with(Subscription::Claude, &stand_in);
        let answer = model.complete(request()).unwrap();
        assert_eq!(answer.content, "model=claude-sonnet-5-5 system=Say ok. picture");
        assert_eq!(answer.model, "claude-sonnet-5-5");
        assert_eq!(answer.usage.input_tokens, 5);
        assert_eq!(answer.finish_reason, "stop");
        assert_eq!(answer.attempts, 1);
        assert_eq!(model.name(), "claude-sonnet-5-5");
    }

    #[test]
    fn a_program_that_is_signed_out_says_so_and_is_asked_only_once() {
        let temp = tempfile::tempdir().unwrap();
        let counter = temp.path().join("count");
        let stand_in = program(
            temp.path(),
            "claude",
            &format!(
                r#"
echo x >> "{}"
cat > /dev/null
printf '%s\n' '{{"type":"result","is_error":true,"api_error_status":401,"result":"Invalid API key · Please run /login"}}'
"#,
                counter.display()
            ),
        );
        let model = model_with(Subscription::Claude, &stand_in);
        let error = model.complete(request()).err().unwrap();
        assert_eq!(error.kind, ErrorKind::BadRequest);
        assert!(error.message.contains("claude auth login"));
        assert_eq!(fs::read_to_string(&counter).unwrap().lines().count(), 1);
    }

    #[test]
    fn a_program_that_never_answers_is_given_up_on() {
        let temp = tempfile::tempdir().unwrap();
        let stand_in = program(temp.path(), "claude", "exec sleep 30");
        let model = CliModel::new(Subscription::Claude, "", "none", Duration::from_millis(300))
            .with_program(&stand_in);
        let started = Instant::now();
        let error = model.complete(request()).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Transport);
        assert!(error.message.contains("did not answer"));
        assert!(started.elapsed() < Duration::from_secs(60));
    }
}
