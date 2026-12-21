//! `sid agent`: the agent of the running Sid from the command line, in debug mode (Settings > Command Line > Debug
//! mode: let these programs run the agent; docs/debug-relay.md). It runs a task as the person would type it in the
//! panel of Sid's front window, so that a task that failed can be run again and its logs read:
//!
//! - `sid agent run "<request>" [--url ADDRESS] [--wait] [--timeout SECONDS] [--out FOLDER]`: starts it; with `--wait`
//!   the run's lines are printed as they come until it ends or waits for the person, and its logs are saved (in
//!   Downloads, or `--out`) and where is printed.
//! - `sid agent state`, `say "<words>"`, `answer <leg:id> "<answer>"`, `skip <leg:id>`, `continue`, `stop`,
//!   `logs [--out FOLDER]`: what the panel's own controls do. `--json` prints Sid's answer as it is.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::session::{Failure, Session, TIMEOUT, USAGE};

const HOW: &str = "Usage: sid agent run \"<request>\" [--url ADDRESS] [--wait] [--timeout SECONDS] [--out FOLDER]\n       \
    sid agent state | say \"<words>\" | answer <leg:id> \"<answer>\" | skip <leg:id> | continue | stop | logs [--out FOLDER]\n\
    Add --json to print Sid's answers as they are. Needs Settings > Command Line > Debug mode on.";
/// How often a waiting command asks how the run stands.
const EVERY: Duration = Duration::from_millis(1500);
/// How long a run just asked for may stay before its first step, before an idle agent counts as done.
const START: Duration = Duration::from_secs(20);

#[derive(Debug, Default, PartialEq)]
struct Options {
    words: Vec<String>,
    url: Option<String>,
    out: Option<String>,
    wait: bool,
    json: bool,
    timeout: Option<u64>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| {
            args.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value."))
        };
        match arg.as_str() {
            "--url" => options.url = Some(value("--url")?),
            "--out" => options.out = Some(value("--out")?),
            "--timeout" => {
                let seconds = value("--timeout")?;
                options.timeout = Some(
                    seconds
                        .parse()
                        .map_err(|_| format!("{seconds} is not a number of seconds."))?,
                );
            }
            "--wait" => options.wait = true,
            "--json" => options.json = true,
            flag if flag.starts_with("--") => {
                return Err(format!("sid agent has no option {flag}."));
            }
            word => options.words.push(word.to_owned()),
        }
    }
    Ok(options)
}

pub(crate) fn run(args: &[String], data: &Path) -> u8 {
    let options = match parse(args) {
        Ok(options) if !options.words.is_empty() => options,
        Ok(_) => {
            eprintln!("{HOW}");
            return USAGE;
        }
        Err(error) => {
            eprintln!("sid agent: {error}\n{HOW}");
            return USAGE;
        }
    };
    let mut session = Session::new(super::server::socket_path(data), None, "cli");
    match act(&options, &mut session) {
        Ok(()) => 0,
        Err(failure) => {
            eprintln!("sid agent: {}", failure.message);
            failure.code
        }
    }
}

fn act(options: &Options, session: &mut Session) -> Result<(), Failure> {
    let word = |index: usize, what: &str| {
        options
            .words
            .get(index)
            .cloned()
            .ok_or_else(|| Failure::new(USAGE, "usage", format!("Give {what}.\n{HOW}")))
    };
    let out = options
        .out
        .as_ref()
        .map(|out| json!(out))
        .unwrap_or(Value::Null);
    let answer = match options.words[0].as_str() {
        "run" => {
            let started = session.call(
                "agent.run",
                json!({ "text": word(1, "the request")?, "url": options.url }),
            )?;
            if !options.wait {
                return show(&started, options.json);
            }
            let ended = wait(
                session,
                Duration::from_secs(options.timeout.unwrap_or(900)),
                options.json,
            )?;
            let logs = session.call("agent.logs", json!({ "out": out }))?;
            if options.json {
                println!("{}", json!({ "state": ended, "logs": logs }));
            } else {
                summary(&ended);
                println!("Logs: {}", logs["folder"].as_str().unwrap_or("?"));
            }
            return Ok(());
        }
        "state" => session.call("agent.state", json!({}))?,
        "say" => session.call("agent.say", json!({ "text": word(1, "the words")? }))?,
        "answer" => session.call(
            "agent.answer",
            json!({ "ask": word(1, "the question, as leg:id")?, "text": word(2, "the answer")? }),
        )?,
        "skip" => session.call(
            "agent.skip",
            json!({ "ask": word(1, "the question, as leg:id")? }),
        )?,
        "continue" => session.call("agent.continue", json!({}))?,
        "stop" => session.call("agent.stop", json!({}))?,
        "logs" => {
            let logs = session.call("agent.logs", json!({ "out": out }))?;
            if !options.json {
                println!("{}", logs["folder"].as_str().unwrap_or("?"));
                return Ok(());
            }
            logs
        }
        other => {
            return Err(Failure::new(
                USAGE,
                "usage",
                format!("sid agent has no command {other}.\n{HOW}"),
            ));
        }
    };
    show(&answer, options.json)
}

fn show(answer: &Value, as_json: bool) -> Result<(), Failure> {
    if as_json {
        println!("{answer}");
    } else {
        summary(answer.get("state").unwrap_or(answer));
    }
    Ok(())
}

/// Prints the run's lines as they come, until the run ends or waits for the person. How it stands then.
fn wait(session: &mut Session, timeout: Duration, as_json: bool) -> Result<Value, Failure> {
    let begun = Instant::now();
    let mut printed = 0;
    let mut worked = false;
    loop {
        let state = session.call("agent.state", json!({}))?;
        let lines = state["mission"]["lines"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !as_json {
            for line in lines.iter().skip(printed) {
                println!("{}", line_text(line));
            }
        }
        printed = lines.len();
        let stands = standing(&state["mission"]["run"]);
        worked |= stands == "working";
        if stands != "working" && (worked || begun.elapsed() > START) {
            return Ok(state);
        }
        if begun.elapsed() > timeout {
            return Err(Failure::new(
                TIMEOUT,
                "timeout",
                format!(
                    "The run still works after {} s: sid agent state shows it, sid agent stop ends it.",
                    timeout.as_secs()
                ),
            ));
        }
        thread::sleep(EVERY);
    }
}

/// The run's state as one word: `idle`, `working`, `awaiting` or `handoff`, however the harness writes it.
fn standing(run: &Value) -> String {
    let name = match run {
        Value::String(name) => name.clone(),
        // The harness writes `{"kind": "working"}`; a name with what it holds reads as well.
        Value::Object(map) => map
            .get("kind")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| map.keys().next().cloned())
            .unwrap_or_default(),
        _ => String::new(),
    };
    name.to_ascii_lowercase()
}

/// A line of the run as words: its kind, then its text, or what it holds.
fn line_text(line: &Value) -> String {
    match line {
        Value::Object(map) if map.contains_key("kind") => {
            let kind = map["kind"].as_str().unwrap_or("?");
            match map.get("text").and_then(Value::as_str) {
                Some(text) => format!("[{kind}] {text}"),
                None => format!("[{kind}] {line}"),
            }
        }
        Value::Object(map) if map.len() == 1 => {
            let (kind, inner) = map.iter().next().expect("one entry");
            match inner["text"].as_str() {
                Some(text) => format!("[{kind}] {text}"),
                None => format!("[{kind}] {inner}"),
            }
        }
        other => other.to_string(),
    }
}

/// How the agent stands, for a person: the run's state, its questions, how it ended and where its runs are kept.
fn summary(state: &Value) {
    let mission = &state["mission"];
    println!(
        "Run: {}{}",
        standing(&mission["run"]),
        if state["running"] == true {
            " (a run goes on)"
        } else {
            ""
        }
    );
    for ask in mission["asks"].as_array().into_iter().flatten() {
        let id = &ask["id"];
        println!(
            "Question {}:{} {}",
            id["leg"],
            id["id"].as_str().unwrap_or("?"),
            compact(&ask["question"])
        );
    }
    if !mission["ended"].is_null() {
        println!("Ended: {}", compact(&mission["ended"]));
    }
    for folder in state["runs"].as_array().into_iter().flatten() {
        println!("Run folder: {}", folder.as_str().unwrap_or("?"));
    }
}

fn compact(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Options, line_text, parse, standing};

    #[test]
    fn a_request_and_its_options_are_read() {
        let args: Vec<String> = [
            "run",
            "Create an Apple account",
            "--wait",
            "--timeout",
            "600",
            "--url",
            "https://account.apple.com",
            "--json",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            parse(&args).unwrap(),
            Options {
                words: vec!["run".into(), "Create an Apple account".into()],
                url: Some("https://account.apple.com".into()),
                out: None,
                wait: true,
                json: true,
                timeout: Some(600),
            }
        );
        assert!(parse(&["run".into(), "--fast".into()]).is_err());
        assert!(parse(&["run".into(), "--timeout".into(), "soon".into()]).is_err());
    }

    #[test]
    fn a_run_state_and_a_line_read_as_words_however_they_are_written() {
        assert_eq!(standing(&json!("Working")), "working");
        assert_eq!(
            standing(&json!({"kind": "handoff", "message": "a phone number"})),
            "handoff"
        );
        assert_eq!(
            line_text(&json!({"kind": "step", "text": "Typing into the page"})),
            "[step] Typing into the page"
        );
        assert_eq!(
            standing(&json!({"awaiting": {"ask": {"leg": 1, "id": "q1"}}})),
            "awaiting"
        );
        assert_eq!(
            line_text(&json!({"step": {"text": "Opening a page"}})),
            "[step] Opening a page"
        );
        assert!(line_text(&json!({"ask": {"ask": {"leg": 1, "id": "q1"}}})).starts_with("[ask] "));
    }
}
