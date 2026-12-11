//! Claude Code, asked for one answer: how it is started, what it is sent and how its answer is
//! read. It runs on the plan the person signed it in with (`claude auth login`), with no tool, no
//! settings, no session kept and no server of the person's, so it is only a model.
//!
//! Not `--bare`: that mode never reads the plan's sign-in.

use std::{ffi::OsString, path::Path};

use serde_json::{Value, json};
use sid_harness::ports::{Error, ErrorKind, Usage};

use super::{
    model::Reply,
    process::Finished,
    prompt::Piece,
    status::{Login, Status},
};

/// How the harness's reasoning setting is asked of the program: any of the efforts it takes (`--effort`). It has no
/// way to ask for none, so the least is asked, which is the nearest.
pub(super) fn effort(reasoning: &str) -> &'static str {
    let asked = reasoning.trim();
    ["medium", "high", "xhigh", "max"]
        .into_iter()
        .find(|effort| *effort == asked)
        .unwrap_or("low")
}

pub(super) fn arguments(model: Option<&str>, effort: &str, system_file: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "-p",
        "--tools",
        "",
        "--no-session-persistence",
        "--disable-slash-commands",
        "--strict-mcp-config",
        "--setting-sources",
        "",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        // The answer as it streams, many lines a second: a call that stops writing is seen to have stopped (`process::run`).
        "--include-partial-messages",
        "--effort",
    ]
    .map(OsString::from)
    .to_vec();
    args.push(effort.into());
    args.push("--system-prompt-file".into());
    args.push(system_file.into());
    if let Some(model) = model {
        args.push("--model".into());
        args.push(model.into());
    }
    args
}

/// The one message that is written to the program's input: the text and the pictures, in order.
/// The block that ends the history keeps the harness's mark for the cache, which Claude Code
/// passes on as it is; it marks the end of the message itself.
pub(super) fn input(pieces: &[Piece]) -> Vec<u8> {
    let content: Vec<Value> = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => json!({"type": "text", "text": text}),
            Piece::Cached(text) => json!({
                "type": "text", "text": text, "cache_control": {"type": "ephemeral"},
            }),
            Piece::Picture(picture) => json!({
                "type": "image",
                "source": {"type": "base64", "media_type": picture.media_type, "data": picture.data},
            }),
        })
        .collect();
    let mut line =
        json!({"type": "user", "message": {"role": "user", "content": content}}).to_string();
    line.push('\n');
    line.into_bytes()
}

/// Whether a line the program wrote is its `result` event: the answer is whole, and what it does
/// after that is no part of the call (`process::run`).
pub(super) fn answered(line: &str) -> bool {
    serde_json::from_str::<Value>(line.trim()).is_ok_and(|event| event["type"] == "result")
}

/// Reads what the program wrote: its last `result` event.
pub(super) fn reply(done: &Finished) -> Result<Reply, Error> {
    let mut result = None;
    let mut spoken = String::new();
    for line in String::from_utf8_lossy(&done.stdout).lines() {
        let Ok(event) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        match event["type"].as_str() {
            Some("result") => result = Some(event),
            Some("assistant") => {
                spoken = event["message"]["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|block| block["type"] == "text")
                    .filter_map(|block| block["text"].as_str())
                    .collect();
            }
            _ => {}
        }
    }
    let Some(result) = result else {
        return Err(match done.stderr.trim() {
            "" => Error::new(ErrorKind::Server, "Claude Code ended without an answer."),
            said => failure(said, None),
        });
    };
    let said = result["result"].as_str().unwrap_or_default();
    if result["is_error"].as_bool() == Some(true) {
        return Err(failure(said, result["api_error_status"].as_u64()));
    }
    let text = if said.trim().is_empty() {
        spoken
    } else {
        said.to_owned()
    };
    if text.trim().is_empty() {
        return Err(Error::new(
            ErrorKind::Server,
            "Claude Code answered with nothing.",
        ));
    }
    let usage = &result["usage"];
    let count = |name: &str| usage[name].as_u64().unwrap_or(0);
    let (read, written) = (
        count("cache_read_input_tokens"),
        count("cache_creation_input_tokens"),
    );
    Ok(Reply {
        text,
        model: result["modelUsage"]
            .as_object()
            .and_then(|used| used.keys().next().cloned())
            .unwrap_or_default(),
        usage: Usage {
            input_tokens: count("input_tokens") + read + written,
            output_tokens: count("output_tokens"),
            cached_tokens: read,
            cache_write_tokens: written,
            // The plan pays for it, and a price per token would say what it does not cost.
            cost: 0.0,
        },
    })
}

/// What an answer that says it failed means for the person, and whether it is worth asking again.
fn failure(said: &str, status: Option<u64>) -> Error {
    let lower = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if status == Some(401)
        || has(&[
            "not logged in",
            "/login",
            "invalid api key",
            "oauth token",
            "auth login",
        ])
    {
        return Error::new(
            ErrorKind::BadRequest,
            "Claude Code is not signed in. Run “claude auth login” in a terminal, then try again.",
        );
    }
    let text = clip(said.trim());
    // A prompt that is too long for the model is a kind of its own: the run shortens it and asks again (`run::model_step`).
    if Error::says_prompt_too_long(said) {
        return Error::new(ErrorKind::ContextWindow, text);
    }
    if status == Some(429) || has(&["usage limit", "limit reached", "rate limit", "quota"]) {
        return Error::new(
            ErrorKind::BadRequest,
            format!("Your Claude plan has reached a limit: {text}"),
        );
    }
    let kind = if status.is_some_and(|status| status >= 500) || has(&["overloaded"]) {
        ErrorKind::Server
    } else {
        ErrorKind::BadRequest
    };
    Error::new(
        kind,
        if text.is_empty() {
            "Claude Code failed.".into()
        } else {
            text
        },
    )
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(400) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

pub(super) fn status_arguments() -> Vec<OsString> {
    ["auth", "status"].map(OsString::from).to_vec()
}

/// Reads what `claude auth status` said.
pub(super) fn login(done: &Finished) -> Status {
    let text = String::from_utf8_lossy(&done.stdout);
    let Ok(state) = serde_json::from_str::<Value>(text.trim()) else {
        let said = done
            .stderr
            .lines()
            .next()
            .unwrap_or("its answer could not be read");
        return Status::Failed(said.trim().to_owned());
    };
    if state["loggedIn"].as_bool() != Some(true) {
        return Status::SignedOut;
    }
    let method = state["authMethod"]
        .as_str()
        .unwrap_or_default()
        .to_lowercase();
    if method.contains("claude.ai") || method.contains("oauth") {
        Status::Ready(Login::Plan(
            state["subscriptionType"].as_str().and_then(capitalized),
        ))
    } else {
        Status::Ready(Login::Key)
    }
}

fn capitalized(word: &str) -> Option<String> {
    let mut letters = word.trim().chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_settings::subscription::prompt::Picture;

    fn done(stdout: &str, stderr: &str, success: bool) -> Finished {
        Finished {
            success,
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.into(),
        }
    }

    /// What `claude -p --output-format stream-json --verbose` wrote on 2026-12-07, shortened.
    const ANSWERED: &str = r#"{"type":"system","subtype":"init"}
{"type":"rate_limit_event"}
{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"```json\n{\"color\":\"red\"}\n```"}]}}
{"type":"result","subtype":"success","is_error":false,"result":"```json\n{\"color\":\"red\"}\n```","usage":{"input_tokens":2,"cache_creation_input_tokens":556,"cache_read_input_tokens":100,"output_tokens":9},"modelUsage":{"claude-haiku-5-5":{"inputTokens":2}},"total_cost_usd":0.0002}
"#;

    #[test]
    fn only_the_result_event_says_the_program_has_answered() {
        let lines: Vec<bool> = ANSWERED.lines().map(answered).collect();
        assert_eq!(lines, [false, false, false, true]);
        assert!(
            !answered("{\"type\":\"result\""),
            "a line cut short is not the answer"
        );
    }

    #[test]
    fn the_answer_and_what_it_took_are_read_from_the_result() {
        let reply = reply(&done(ANSWERED, "", true)).unwrap();
        assert_eq!(reply.text, "```json\n{\"color\":\"red\"}\n```");
        assert_eq!(reply.model, "claude-haiku-5-5");
        assert_eq!(reply.usage.input_tokens, 2 + 556 + 100);
        assert_eq!(reply.usage.cached_tokens, 100);
        assert_eq!(reply.usage.cache_write_tokens, 556);
        assert_eq!(reply.usage.output_tokens, 9);
        assert_eq!(
            reply.usage.cost, 0.0,
            "the plan pays, not a price per token"
        );
    }

    #[test]
    fn an_answer_that_failed_says_why_and_whether_to_ask_again() {
        let model = r#"{"type":"result","is_error":true,"api_error_status":404,"result":"There's an issue with the selected model (nope). It may not exist or you may not have access to it."}"#;
        let error = reply(&done(model, "", true)).err().unwrap();
        assert_eq!(error.kind, ErrorKind::BadRequest);
        assert!(error.message.contains("selected model (nope)"));

        let signed_out = r#"{"type":"result","is_error":true,"api_error_status":401,"result":"Invalid API key · Please run /login"}"#;
        let error = reply(&done(signed_out, "", false)).err().unwrap();
        assert_eq!(error.kind, ErrorKind::BadRequest);
        assert!(error.message.contains("claude auth login"));

        let limit = r#"{"type":"result","is_error":true,"result":"You've hit your usage limit. It resets at 5pm."}"#;
        let error = reply(&done(limit, "", false)).err().unwrap();
        assert_eq!(
            error.kind,
            ErrorKind::BadRequest,
            "no number of tries mends a limit"
        );
        assert!(
            error
                .message
                .starts_with("Your Claude plan has reached a limit")
        );

        let busy =
            r#"{"type":"result","is_error":true,"api_error_status":529,"result":"Overloaded"}"#;
        assert!(reply(&done(busy, "", false)).err().unwrap().is_retryable());
    }

    /// A prompt that is too long for the model was a failed request with nothing to be done, and so were the fold of the history and the
    /// cut of an answer too long to take in, which a run does when the provider says so.
    #[test]
    fn a_prompt_that_is_too_long_is_a_kind_of_failure_of_its_own() {
        let long = r#"{"type":"result","is_error":true,"api_error_status":400,"result":"Prompt is too long"}"#;
        let error = reply(&done(long, "", true)).err().unwrap();
        assert_eq!(error.kind, ErrorKind::ContextWindow, "{error}");
        assert!(!error.is_retryable());
        let api = r#"{"type":"result","is_error":true,"api_error_status":400,"result":"API Error: 400 {\"type\":\"error\",\"error\":{\"type\":\"invalid_request_error\",\"message\":\"prompt is too long: 215000 tokens > 200000 maximum\"}}"}"#;
        assert_eq!(
            reply(&done(api, "", true)).err().unwrap().kind,
            ErrorKind::ContextWindow
        );
        // A refusal for another reason, and a plan's limit, are what they were.
        let other = r#"{"type":"result","is_error":true,"api_error_status":400,"result":"Invalid request"}"#;
        assert_eq!(
            reply(&done(other, "", true)).err().unwrap().kind,
            ErrorKind::BadRequest
        );
    }

    #[test]
    fn a_program_that_wrote_no_result_is_read_by_its_error_stream() {
        let error = reply(&done("", "", false)).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Server);
        let error = reply(&done("not json\n", "Error: Not logged in", false))
            .err()
            .unwrap();
        assert!(error.message.contains("claude auth login"));
    }

    #[test]
    fn the_arguments_make_it_a_bare_model_that_still_reads_the_plan() {
        let args: Vec<String> = arguments(
            Some("claude-sonnet-5-5"),
            "low",
            Path::new("/tmp/system.txt"),
        )
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
        for flag in [
            "-p",
            "--no-session-persistence",
            "--disable-slash-commands",
            "--strict-mcp-config",
            "stream-json",
            "--include-partial-messages",
        ] {
            assert!(
                args.iter().any(|arg| arg == flag),
                "{flag} missing in {args:?}"
            );
        }
        let after = |flag: &str| args[args.iter().position(|arg| arg == flag).unwrap() + 1].clone();
        assert_eq!(after("--tools"), "");
        assert_eq!(after("--setting-sources"), "");
        assert_eq!(after("--model"), "claude-sonnet-5-5");
        assert_eq!(after("--effort"), "low");
        assert_eq!(after("--system-prompt-file"), "/tmp/system.txt");
        assert!(
            !args.iter().any(|arg| arg == "--bare"),
            "--bare never reads the plan's sign-in"
        );
        let without = arguments(None, "high", Path::new("/tmp/s"));
        assert!(!without.iter().any(|arg| arg == "--model"));
    }

    #[test]
    fn the_harness_reasoning_is_asked_at_the_nearest_effort() {
        assert_eq!(effort("none"), "low");
        assert_eq!(effort(""), "low");
        assert_eq!(effort("medium"), "medium");
        assert_eq!(effort("high"), "high");
        assert_eq!(effort("xhigh"), "xhigh");
        assert_eq!(effort(" max "), "max");
        assert_eq!(effort("maximum"), "low");
    }

    #[test]
    fn the_input_is_one_message_of_text_and_pictures_in_order() {
        let pieces = vec![
            Piece::Text("Look.".into()),
            Piece::Picture(Picture {
                media_type: "image/png".into(),
                data: "AAAA".into(),
            }),
        ];
        let bytes = input(&pieces);
        assert!(bytes.ends_with(b"\n"));
        let message: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(message["type"], "user");
        let content = &message["message"]["content"];
        assert_eq!(content[0]["text"], "Look.");
        assert_eq!(content[1]["source"]["media_type"], "image/png");
        assert_eq!(content[1]["source"]["data"], "AAAA");
    }

    #[test]
    fn the_end_of_the_history_carries_the_mark_for_the_cache_and_nothing_else_does() {
        let pieces = vec![
            Piece::Text("This is the conversation so far.".into()),
            Piece::Cached("[Assistant]\nTyped.".into()),
            Piece::Text("[User]\nLook.".into()),
        ];
        let message: Value = serde_json::from_slice(&input(&pieces)).unwrap();
        let content = &message["message"]["content"];
        assert_eq!(content[1]["text"], "[Assistant]\nTyped.");
        assert_eq!(content[1]["cache_control"], json!({"type": "ephemeral"}));
        assert!(content[0].get("cache_control").is_none());
        assert!(content[2].get("cache_control").is_none());
    }

    #[test]
    fn the_sign_in_is_read_from_the_status() {
        let plan = r#"{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty","subscriptionType":"max"}"#;
        assert_eq!(
            login(&done(plan, "", true)),
            Status::Ready(Login::Plan(Some("Max".into())))
        );
        let key = r#"{"loggedIn":true,"authMethod":"api_key"}"#;
        assert_eq!(login(&done(key, "", true)), Status::Ready(Login::Key));
        assert_eq!(
            login(&done(r#"{"loggedIn":false}"#, "", false)),
            Status::SignedOut
        );
        assert_eq!(
            login(&done("", "error: unknown command 'auth'\nmore", false)),
            Status::Failed("error: unknown command 'auth'".into())
        );
    }
}
