//! The plan as a model of the harness (`sid_harness::ports::Model`): each call starts the
//! person's program, hands it the prompt and the pictures, and reads its answer.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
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
    prompt::{self, Piece, Prompt},
};

/// How long a call waits for the program before it gives up: the harness's own limit for one
/// request, and the program has more to start than a request has.
pub(crate) const CALL_LIMIT: Duration = Duration::from_secs(180);
/// How long Claude Code may write nothing before a call is taken to have stopped. It streams the
/// answer as it comes, many times a second; the longest wait measured was the first token of a step
/// (2 to 4 s). A call that stopped is made once more: one that wrote its start and then nothing for
/// 180 s answered the same prompt in 4 to 5 s each time it was asked again.
const SILENCE: Duration = Duration::from_secs(45);
/// How many times a call is made when the ones before it stopped.
const STALLED_TRIES: u32 = 2;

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
    /// How long Claude Code may write nothing (`SILENCE`).
    silence: Duration,
    /// The provider refused the history's mark for the cache once: the rest of this model's calls
    /// go without it (`prompt::Piece::Cached`).
    unmarked: AtomicBool,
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
            silence: SILENCE,
            unmarked: AtomicBool::new(false),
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

    #[cfg(test)]
    pub(super) fn with_silence(mut self, silence: Duration) -> Self {
        self.silence = silence;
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
        let mut tries = 0;
        loop {
            tries += 1;
            let marked = !self.unmarked.load(Ordering::Acquire);
            let plain;
            let pieces: &[Piece] = if marked {
                &prompt.pieces
            } else {
                plain = prompt::unmarked(&prompt.pieces);
                &plain
            };
            let done = process::run(Call {
                program,
                args: claude::arguments(self.model.as_deref(), self.effort, &system),
                input: claude::input(pieces),
                folder,
                unset: self.subscription.keys(),
                set: self.subscription.quiet(),
                answered: Some(claude::answered),
                silence: Some(self.silence),
                timeout: self.timeout,
            });
            match done {
                // It stopped writing partway: the prompt is not why, so it is asked again, whether or not this model asks again
                // after other troubles.
                Err(Trouble::Stalled { .. }) if tries < STALLED_TRIES => continue,
                done => {
                    let reply = claude::reply(&done.map_err(|trouble| self.trouble(&trouble))?);
                    // A provider that refuses the mark (more marks than it takes, or one kept
                    // longer after it) is asked again without it, and is not given it again.
                    if marked && reply.as_ref().is_err_and(refuses_mark) {
                        self.unmarked.store(true, Ordering::Release);
                        continue;
                    }
                    return reply;
                }
            }
        }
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
                silence: None,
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
            Trouble::TooSlow { stdout, stderr, .. } | Trouble::Stalled { stdout, stderr, .. } => {
                (ErrorKind::Transport, process::heard(stdout, stderr))
            }
            // Not one to ask again: the run it was for is over.
            Trouble::Start(_) | Trouble::Stopped => (ErrorKind::BadRequest, String::new()),
        };
        Error::new(
            kind,
            format!("{}: {trouble}.{heard}", self.subscription.program_title()),
        )
    }
}

/// Whether the provider refused a call for its marks for the cache.
fn refuses_mark(error: &Error) -> bool {
    error.message.contains("cache_control")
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
mod tests;
