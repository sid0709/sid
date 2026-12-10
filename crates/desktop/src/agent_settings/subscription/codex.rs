//! Codex, asked for one answer: how it is started, what it is sent and how its answer is read. It
//! runs on the ChatGPT plan the person signed it in with (`codex login`), in a folder of its own
//! that it may only read, and keeps no session. It is only asked to answer, not to work.
//!
//! Written from OpenAI's documentation of `codex exec` (`--json`, `--output-last-message`,
//! `--image`, `--ephemeral`, `codex login status`): Codex was not on the computer it was written
//! on, so nothing here has been run against it.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use serde_json::Value;
use sid_harness::ports::{Error, ErrorKind, Usage};

use super::{
    model::Reply,
    process::Finished,
    prompt::Prompt,
    status::{Login, Status},
};

/// What Codex is told in its configuration, call by call, so that the text of a page it is shown
/// cannot make it run a command, read a file or search the web: it is a model here, and the
/// tools it has as an agent are switched off. A switch a version does not know is left unread.
const LOCKED: [(&str, &str); 9] = [
    ("features.shell_tool", "false"),
    ("features.unified_exec", "false"),
    ("features.apply_patch_freeform", "false"),
    ("features.js_repl", "false"),
    ("features.view_image", "false"),
    ("features.web_search", "false"),
    ("features.web_search_request", "false"),
    ("features.multi_agent", "false"),
    ("web_search", "\"disabled\""),
];

/// Tells the program that it is asked to answer, and not to work in the folder it runs in.
const ANSWER_ONLY: &str = "Answer this request directly in your reply. Do not run commands, read or change files, or use any tool.";

/// How the harness's reasoning setting is asked of the program: the least for none, which is the
/// nearest it has.
pub(super) fn effort(reasoning: &str) -> &'static str {
    match reasoning.trim() {
        "medium" => "medium",
        "high" => "high",
        _ => "low",
    }
}

/// The arguments of one call. `strict` also leaves out the person's own configuration and rules,
/// which a version of Codex without those switches does not know.
pub(super) fn arguments(
    model: Option<&str>,
    effort: &str,
    strict: bool,
    last_message: &Path,
    pictures: &[PathBuf],
) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "exec",
        "--skip-git-repo-check",
        "--ephemeral",
        "--sandbox",
        "read-only",
        "--color",
        "never",
        "--json",
    ]
    .map(OsString::from)
    .to_vec();
    if strict {
        args.push("--ignore-user-config".into());
        args.push("--ignore-rules".into());
    }
    for (name, value) in LOCKED {
        args.push("-c".into());
        args.push(format!("{name}={value}").into());
    }
    args.push("-c".into());
    args.push(format!("model_reasoning_effort=\"{effort}\"").into());
    if let Some(model) = model {
        args.push("--model".into());
        args.push(model.into());
    }
    args.push("--output-last-message".into());
    args.push(last_message.into());
    for picture in pictures {
        args.push("--image".into());
        args.push(picture.into());
    }
    // The prompt is read from the input.
    args.extend(["--", "-"].map(OsString::from));
    args
}

/// What is written to the program's input: what it is asked to do, the system text and the
/// conversation. Its pictures are files, named where they stand.
pub(super) fn input(prompt: &Prompt) -> Vec<u8> {
    let mut text = format!("{ANSWER_ONLY}\n\n");
    if !prompt.system.trim().is_empty() {
        text.push_str("Instructions:\n");
        text.push_str(&prompt.system);
        text.push_str("\n\n");
    }
    text.push_str("Request:\n");
    text.push_str(&prompt.text());
    text.into_bytes()
}

/// Whether the program refused the switches of a strict call, which an older Codex does.
pub(super) fn rejects_switches(done: &Finished) -> bool {
    !done.success && done.stderr.to_lowercase().contains("unexpected argument")
}

/// Reads what the program wrote: the file of its last message, else the last message of its
/// events, and what it used.
pub(super) fn reply(done: &Finished, last_message: Option<String>) -> Result<Reply, Error> {
    let mut spoken = String::new();
    let mut failed = None;
    let mut ended = false;
    let mut usage = Usage::default();
    for line in String::from_utf8_lossy(&done.stdout).lines() {
        let Ok(event) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        match event["type"].as_str() {
            Some("item.completed") if event["item"]["type"] == "agent_message" => {
                if let Some(text) = event["item"]["text"].as_str() {
                    spoken = text.to_owned();
                }
            }
            Some("turn.completed") => {
                ended = true;
                let count = |name: &str| event["usage"][name].as_u64().unwrap_or(0);
                usage = Usage {
                    input_tokens: count("input_tokens"),
                    output_tokens: count("output_tokens") + count("reasoning_output_tokens"),
                    cached_tokens: count("cached_input_tokens"),
                    ..Usage::default()
                };
            }
            Some("turn.failed") => {
                failed = event["error"]["message"].as_str().map(str::to_owned);
            }
            Some("error") if failed.is_none() => {
                failed = event["message"].as_str().map(str::to_owned);
            }
            _ => {}
        }
    }
    let text = last_message
        .filter(|text| !text.trim().is_empty())
        .unwrap_or(spoken);
    if text.trim().is_empty() {
        let said = failed.unwrap_or_else(|| done.stderr.trim().to_owned());
        return Err(match said.trim() {
            "" if ended => Error::new(ErrorKind::Server, "Codex answered with nothing."),
            "" => Error::new(ErrorKind::Server, "Codex ended without an answer."),
            said => failure(said),
        });
    }
    Ok(Reply {
        text,
        model: String::new(),
        usage,
    })
}

/// What a failure of the program means for the person, and whether it is worth asking again.
fn failure(said: &str) -> Error {
    let lower = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&["not logged in", "log in", "login", "unauthorized", "401"]) {
        return Error::new(
            ErrorKind::BadRequest,
            "Codex is not signed in. Run “codex login” in a terminal, then try again.",
        );
    }
    let text = clip(said);
    // A prompt that is too long for the model is a kind of its own: the run shortens it and asks again (`run::model_step`).
    if Error::says_prompt_too_long(said) {
        return Error::new(ErrorKind::ContextWindow, text);
    }
    if has(&["usage limit", "limit reached", "rate limit", "quota"]) {
        return Error::new(
            ErrorKind::BadRequest,
            format!("Your ChatGPT plan has reached a limit: {text}"),
        );
    }
    let kind = if has(&["overloaded", "internal server error", "503", "502"]) {
        ErrorKind::Server
    } else {
        ErrorKind::BadRequest
    };
    Error::new(kind, text)
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(400) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

pub(super) fn status_arguments() -> Vec<OsString> {
    ["login", "status"].map(OsString::from).to_vec()
}

/// Reads what `codex login status` said: it ends well when credentials are there.
pub(super) fn login(done: &Finished) -> Status {
    let said = format!("{} {}", String::from_utf8_lossy(&done.stdout), done.stderr).to_lowercase();
    if !done.success {
        return Status::SignedOut;
    }
    if said.contains("api key") || said.contains("api-key") {
        Status::Ready(Login::Key)
    } else {
        Status::Ready(Login::Plan(None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_settings::subscription::prompt::{Picture, Piece};

    fn done(stdout: &str, stderr: &str, success: bool) -> Finished {
        Finished {
            success,
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.into(),
        }
    }

    /// The stream OpenAI's documentation shows for `codex exec --json`.
    const STREAM: &str = r#"{"type":"thread.started","thread_id":"0199a213"}
{"type":"turn.started"}
{"type":"item.completed","item":{"id":"item_3","type":"agent_message","text":"{\"ok\":true}"}}
{"type":"turn.completed","usage":{"input_tokens":24763,"cached_input_tokens":24448,"output_tokens":122,"reasoning_output_tokens":8}}
"#;

    #[test]
    fn the_file_of_the_last_message_is_the_answer_and_the_stream_says_what_it_took() {
        let answered = reply(
            &done(STREAM, "", true),
            Some("{\"ok\":\"from the file\"}\n".into()),
        )
        .unwrap();
        assert_eq!(answered.text.trim(), "{\"ok\":\"from the file\"}");
        assert_eq!(answered.usage.input_tokens, 24763);
        assert_eq!(answered.usage.cached_tokens, 24448);
        assert_eq!(answered.usage.output_tokens, 130);
        assert_eq!(answered.usage.cost, 0.0);
        let streamed = reply(&done(STREAM, "", true), None).unwrap();
        assert_eq!(streamed.text, "{\"ok\":true}");
    }

    #[test]
    fn a_failed_turn_says_why_and_whether_to_ask_again() {
        let stream = r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit. Try again later."}}"#;
        let error = reply(&done(stream, "", false), None).err().unwrap();
        assert_eq!(error.kind, ErrorKind::BadRequest);
        assert!(
            error
                .message
                .starts_with("Your ChatGPT plan has reached a limit")
        );

        let signed_out = r#"{"type":"error","message":"401 Unauthorized: not logged in"}"#;
        let error = reply(&done(signed_out, "", false), None).err().unwrap();
        assert!(error.message.contains("codex login"));

        let error = reply(&done("", "", false), None).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Server);
        let error = reply(&done("", "boom: 503", false), None).err().unwrap();
        assert!(error.is_retryable());
    }

    #[test]
    fn a_context_that_is_too_long_is_a_kind_of_failure_of_its_own() {
        let stream = r#"{"type":"turn.failed","error":{"message":"Codex ran out of room in the model's context window. Start a new thread or clear earlier history."}}"#;
        let error = reply(&done(stream, "", false), None).err().unwrap();
        assert_eq!(error.kind, ErrorKind::ContextWindow, "{error}");
    }

    #[test]
    fn the_arguments_run_it_read_only_with_the_prompt_on_the_input() {
        let pictures = [
            PathBuf::from("/tmp/a/picture-1.png"),
            PathBuf::from("/tmp/a/picture-2.jpg"),
        ];
        let strings = |args: Vec<OsString>| -> Vec<String> {
            args.iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let args = strings(arguments(
            Some("gpt-x"),
            "low",
            true,
            Path::new("/tmp/a/last.txt"),
            &pictures,
        ));
        assert_eq!(args[0], "exec");
        assert_eq!(&args[args.len() - 2..], ["--", "-"]);
        let after = |flag: &str| args[args.iter().position(|arg| arg == flag).unwrap() + 1].clone();
        assert_eq!(after("--sandbox"), "read-only");
        assert_eq!(after("--model"), "gpt-x");
        assert_eq!(after("--output-last-message"), "/tmp/a/last.txt");
        assert_eq!(args.iter().filter(|arg| *arg == "--image").count(), 2);
        assert!(args.contains(&"model_reasoning_effort=\"low\"".to_owned()));
        for (name, value) in LOCKED {
            assert!(
                args.contains(&format!("{name}={value}")),
                "{name} is not locked"
            );
        }
        assert!(args.contains(&"features.shell_tool=false".to_owned()));
        assert!(args.contains(&"web_search=\"disabled\"".to_owned()));
        assert!(args.contains(&"--ephemeral".to_owned()));
        assert!(args.contains(&"--ignore-user-config".to_owned()));
        let lenient = strings(arguments(None, "high", false, Path::new("/tmp/l"), &[]));
        assert!(!lenient.contains(&"--ignore-user-config".to_owned()));
        assert!(!lenient.contains(&"--model".to_owned()));
        assert!(!lenient.contains(&"--image".to_owned()));
    }

    #[test]
    fn an_older_codex_that_does_not_know_a_switch_is_asked_again_without_it() {
        assert!(rejects_switches(&done(
            "",
            "error: unexpected argument '--ignore-rules' found",
            false
        )));
        assert!(!rejects_switches(&done(
            "",
            "error: unexpected argument",
            true
        )));
        assert!(!rejects_switches(&done("", "something else", false)));
    }

    #[test]
    fn the_input_says_to_answer_and_names_each_picture_where_it_stands() {
        let prompt = Prompt {
            system: "Be brief.".into(),
            pieces: vec![
                Piece::Text("What is this? ".into()),
                Piece::Picture(Picture {
                    media_type: "image/png".into(),
                    data: "AAAA".into(),
                }),
            ],
        };
        let text = String::from_utf8(input(&prompt)).unwrap();
        assert!(text.starts_with(ANSWER_ONLY));
        assert!(text.contains("Instructions:\nBe brief."));
        assert!(text.ends_with("Request:\nWhat is this? [picture 1]\n"));
    }

    #[test]
    fn the_sign_in_is_read_from_the_status() {
        assert_eq!(
            login(&done("Logged in using ChatGPT\n", "", true)),
            Status::Ready(Login::Plan(None))
        );
        assert_eq!(
            login(&done("", "Logged in using an API key - sk-***\n", true)),
            Status::Ready(Login::Key)
        );
        assert_eq!(
            login(&done("", "Not logged in\n", false)),
            Status::SignedOut
        );
    }
}
