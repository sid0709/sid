//! The plan as a model of the harness (`sid_harness::ports::Model`): each call starts the
//! person's program, hands it the prompt and the pictures, and reads its answer.

use std::{
    fs, io,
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
    /// Whether a call that failed in a way that may pass is asked again.
    retries: bool,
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
        Self::named(
            subscription,
            subscription.program_model(id),
            id,
            reasoning,
            timeout,
        )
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
            name: model.clone().unwrap_or_else(|| match id.trim() {
                "" => subscription.program_title().to_owned(),
                id => id.to_owned(),
            }),
            model,
            effort,
            timeout,
            program: None,
            retries: true,
        }
    }

    /// The same model, which is asked once and gives up: for what the run waits for.
    pub(crate) fn once_only(mut self) -> Self {
        self.retries = false;
        self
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

    fn claude(&self, program: &Path, prompt: &Prompt, folder: &Path) -> Result<Reply, Error> {
        let system = folder.join("system.txt");
        fs::write(&system, &prompt.system).map_err(|error| local(&error))?;
        let done = process::run(Call {
            program,
            args: claude::arguments(self.model.as_deref(), self.effort, &system),
            input: claude::input(&prompt.pieces),
            folder,
            unset: self.subscription.keys(),
            set: self.subscription.quiet(),
            answered: Some(claude::answered),
            timeout: self.timeout,
        })
        .map_err(|trouble| self.trouble(&trouble))?;
        claude::reply(&done)
    }

    fn codex(&self, program: &Path, prompt: &Prompt, folder: &Path) -> Result<Reply, Error> {
        let pictures: Vec<PathBuf> = prompt::save_pictures(prompt, folder)?;
        let last = folder.join("last-message.txt");
        let mut strict = true;
        loop {
            let done = process::run(Call {
                program,
                args: codex::arguments(
                    self.model.as_deref(),
                    self.effort,
                    strict,
                    &last,
                    &pictures,
                ),
                input: codex::input(prompt),
                folder,
                unset: self.subscription.keys(),
                set: self.subscription.quiet(),
                answered: None,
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
        let (kind, heard) = match trouble {
            Trouble::TooSlow { stdout, stderr, .. } => {
                (ErrorKind::Transport, process::heard(stdout, stderr))
            }
            Trouble::Start(_) => (ErrorKind::BadRequest, String::new()),
        };
        Error::new(
            kind,
            format!("{}: {trouble}.{heard}", self.subscription.program_title()),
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
        if !self.retries {
            let answer = self.once(&request)?;
            return Ok(ModelResponse {
                latency: started.elapsed(),
                attempts: 1,
                ..answer
            });
        }
        let mut attempts = 0;
        // A call that waited long for nothing is not started again as it was: the program that did not answer
        // in time would not answer the same prompt in time again, and each try waits as long as the last.
        let answer = recover::with_retries_unless_slow(
            recover::SLOW_ATTEMPT,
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
        CliModel::new(
            subscription,
            "anthropic/claude-sonnet-5.5",
            "none",
            Duration::from_secs(30),
        )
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
        assert_eq!(
            answer.content,
            "model=claude-sonnet-5-5 system=Say ok. picture"
        );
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
    fn a_model_asked_once_is_not_asked_again_when_it_is_too_slow() {
        let temp = tempfile::tempdir().unwrap();
        let counter = temp.path().join("count");
        let stand_in = program(
            temp.path(),
            "claude",
            &format!("echo x >> \"{}\"\nexec sleep 30", counter.display()),
        );
        let model = CliModel::new(Subscription::Claude, "", "none", Duration::from_millis(300))
            .once_only()
            .with_program(&stand_in);
        let error = model.complete(request()).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Transport);
        assert_eq!(fs::read_to_string(&counter).unwrap().lines().count(), 1);
    }

    /// Asks the real Claude Code, signed in on this computer, to read a picture and answer in
    /// JSON. It spends a few tokens of the person's plan, so it runs only when asked:
    /// `cargo test -p desktop live_claude -- --ignored`.
    #[test]
    #[ignore = "starts the real program and spends a few tokens of the plan"]
    fn live_claude_reads_a_picture_and_answers_in_json() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let mut png = Vec::new();
        image::RgbImage::from_pixel(32, 32, image::Rgb([220, 30, 30]))
            .write_to(&mut io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let model = CliModel::new(
            Subscription::Claude,
            "haiku",
            "none",
            Duration::from_secs(120),
        );
        let answer = model
            .complete(ModelRequest {
                messages: vec![
                    Message {
                        role: Role::System,
                        text: "You answer with only one JSON object, like {\"color\":\"blue\"}."
                            .into(),
                        ..Message::default()
                    },
                    Message {
                        role: Role::User,
                        text: "What is the main color of this picture?".into(),
                        images: vec![format!("data:image/png;base64,{}", STANDARD.encode(&png))],
                        ..Message::default()
                    },
                ],
                ..ModelRequest::default()
            })
            .unwrap();
        eprintln!("{answer:?}");
        assert!(
            answer.content.to_lowercase().contains("red"),
            "{}",
            answer.content
        );
        assert!(answer.usage.input_tokens > 0);
        assert!(answer.model.starts_with("claude"), "{}", answer.model);
    }

    /// A call of 2026-12-08 waited 180 s for Claude Code and was told only that it had: what the program had printed was thrown away
    /// with it, and with it whether it had started, was retrying or had said nothing at all.
    #[test]
    fn a_program_that_is_given_up_on_says_what_it_had_written() {
        let temp = tempfile::tempdir().unwrap();
        let stand_in = program(
            temp.path(),
            "claude",
            r#"[ "$1" = "warm" ] && exit 0
printf '%s\n' '{"type":"system","subtype":"init"}'
printf '%s\n' '{"type":"system","subtype":"api_retry","attempt":2,"max_retries":10,"error_status":529,"retry_delay_ms":4000}'
echo "overloaded, waiting" >&2
exec sleep 30"#,
        );
        // The first start of a file that was just written can take the system a long while (it looks at it first), and the program is to
        // have said its words before the limit: it is started once before, to get that over.
        std::process::Command::new(&stand_in)
            .arg("warm")
            .status()
            .unwrap();
        let model = CliModel::new(Subscription::Claude, "", "none", Duration::from_secs(2))
            .once_only()
            .with_program(&stand_in);
        let error = model.complete(request()).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Transport);
        assert!(error.message.contains("did not answer within 2 seconds"), "{}", error.message);
        assert!(
            error.message.contains(
                "It had written: system:init, system:api_retry (attempt 2/10, status 529, wait 4000 ms); on its error stream: \"overloaded, waiting\"."
            ),
            "{}",
            error.message
        );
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
