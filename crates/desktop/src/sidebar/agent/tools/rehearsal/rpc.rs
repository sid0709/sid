//! The models of a rehearsal are answered by hand: a request is written to a file, and the answer is read from another that
//! whoever sits at the keyboard writes (here, a subagent that reads the request and writes its reply). Nothing is sent anywhere.

use std::{
    collections::{BTreeMap, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use sid_harness::ports::{
    Answer, Decider, Decision, Error, ErrorKind, Model, ModelRequest, ModelResponse, Part, Role,
    Verdicts,
};

/// How long a request waits for its answer.
const PATIENCE: Duration = Duration::from_secs(20 * 60);

pub(super) struct Hand {
    dir: PathBuf,
    next: AtomicU32,
}

impl Hand {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            next: AtomicU32::new(0),
        }
    }

    /// The system prompt of a request, written once under a name of its own, so that a request names it instead of holding it.
    fn system(&self, text: &str) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let path = self
            .dir
            .join(format!("system-{:08x}.txt", hasher.finish() as u32));
        if !path.exists() {
            let _ = fs::write(&path, text);
        }
        path
    }

    /// Writes the request, waits for the answer file, and gives what it holds.
    pub(super) fn ask(
        &self,
        kind: &str,
        system: Option<&str>,
        body: &str,
    ) -> Result<String, Error> {
        let number = self.next.fetch_add(1, Ordering::AcqRel) + 1;
        let answer = self.dir.join(format!("resp-{number:03}.txt"));
        let system = system.map(|text| self.system(text));
        let request = format!(
            "# Request {number} ({kind})\n\nSystem prompt: {}\nWrite your answer (the JSON object only, nothing else) to: {}\n\n---\n\n{body}\n",
            system
                .as_ref()
                .map_or("none: this request holds everything".to_owned(), |path| {
                    path.display().to_string()
                }),
            answer.display()
        );
        let file = self.dir.join(format!("req-{number:03}-{kind}.md"));
        fs::write(&file, request).map_err(|why| {
            Error::new(ErrorKind::Other, format!("write {}: {why}", file.display()))
        })?;
        let started = Instant::now();
        loop {
            if let Ok(text) = fs::read_to_string(&answer)
                && !text.trim().is_empty()
            {
                return Ok(text.trim().to_owned());
            }
            if started.elapsed() > PATIENCE {
                return Err(Error::new(
                    ErrorKind::Transport,
                    "timeout: nobody answered the request",
                ));
            }
            thread::sleep(Duration::from_millis(250));
        }
    }
}

/// The driving model, and the model that reads a request into its sheet.
pub(super) struct FileModel(pub(super) Arc<Hand>);

impl Model for FileModel {
    fn complete(&self, request: ModelRequest) -> Result<ModelResponse, Error> {
        let mut messages = request.messages.iter();
        let mut system = None;
        let mut body = String::new();
        for message in messages.by_ref() {
            if message.role == Role::System && system.is_none() {
                system = Some(message.text.as_str());
                continue;
            }
            let who = match message.role {
                Role::System => "system",
                Role::User => "user",
                Role::Assistant => "assistant (your earlier answer)",
            };
            body.push_str(&format!("[{who}]\n{}\n", message.text));
            if !message.images.is_empty() {
                body.push_str(&format!(
                    "({} picture(s) came with this message; they are not shown in a rehearsal)\n",
                    message.images.len()
                ));
            }
            body.push('\n');
        }
        let kind = if request.schema_name == "task_sheet" {
            "sheet"
        } else {
            "step"
        };
        let content = self.0.ask(kind, system, &body)?;
        Ok(ModelResponse {
            content,
            model: "rehearsal".into(),
            ..Default::default()
        })
    }

    fn name(&self) -> &str {
        "rehearsal"
    }
}

/// The decision model, for the one question a rehearsal puts to it: how to route the request.
pub(super) struct FileDecider(pub(super) Arc<Hand>);

impl Decider for FileDecider {
    fn decide(&self, decision: Decision) -> Result<Verdicts, Error> {
        let mut body = String::new();
        for part in &decision.state {
            match part {
                Part::Text(text) => body.push_str(&format!("{text}\n\n")),
                Part::Image(_) => {
                    body.push_str("(a picture came with this; it is not shown in a rehearsal)\n\n")
                }
            }
        }
        body.push_str("Answer each question below by its key. A yes/no question: {\"probability\": <0..1, the probability of yes>}. A choice: {\"choice\": \"<option key>\", \"probabilities\": {\"<option key>\": <0..1>, ...}} with a probability for every option. Reply with ONE JSON object whose keys are the question keys.\n\n");
        for (key, question) in &decision.questions {
            body.push_str(&format!("## {key}\n{}\n", question.instructions));
            for (option, words) in &question.options {
                body.push_str(&format!("- option `{option}`: {words}\n"));
            }
            body.push('\n');
        }
        let text = self.0.ask("decision", None, &body)?;
        let json = text
            .trim()
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim();
        let answers: BTreeMap<String, Answer> = serde_json::from_str(json).map_err(|why| {
            Error::new(
                ErrorKind::Server,
                format!("the answer to a decision was not JSON: {why}"),
            )
        })?;
        Ok(Verdicts {
            model: "rehearsal".into(),
            answers,
            ..Default::default()
        })
    }

    fn name(&self) -> &str {
        "rehearsal"
    }
}
