//! The `sid` command's page commands, as sid-browser names them: `open`, `tab`, `map`, `find`,
//! `read`, `shot`, `click`, `fill`, `type`, `press`, `select`, `check`, `uncheck`, `scroll`,
//! `wait`, `back`, `forward`, `reload`, and `mcp`. Each talks to the running Sid, which asks
//! the person once whether the program running it may use Sid. `--json` prints one object
//! (`{"v":1,"ok":…}`); exit codes are sid-browser's.

use std::{
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::Duration,
};

use base64::Engine as _;
use serde_json::{Value, json};

use super::session::{Element, FAILED, Failure, Session, Target, USAGE};

/// The commands; any other first word is an address to open, as before.
pub(crate) const COMMANDS: &[&str] = &[
    "open", "tab", "tabs", "map", "find", "read", "shot", "click", "fill", "type", "press",
    "select", "check", "uncheck", "scroll", "wait", "back", "forward", "reload", "mcp", "launch",
    "status", "quit", "agent",
];

/// Options every command takes.
#[derive(Debug, Default, PartialEq)]
struct Options {
    json: bool,
    tab: Option<String>,
    css: bool,
    all: bool,
    full: bool,
    new_tab: bool,
    submit: bool,
    double: bool,
    right: bool,
    config: bool,
    out: Option<PathBuf>,
    url: Option<String>,
    seconds: Option<f32>,
    words: Vec<String>,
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
            "--json" => options.json = true,
            "--tab" => options.tab = Some(value("--tab")?),
            "--css" => options.css = true,
            "--all" => options.all = true,
            "--full" => options.full = true,
            "--new-tab" => options.new_tab = true,
            "--submit" => options.submit = true,
            "--double" => options.double = true,
            "--right" => options.right = true,
            "--config" => options.config = true,
            "--out" => options.out = Some(value("--out")?.into()),
            "--url" => options.url = Some(value("--url")?),
            "--timeout" => {
                // Not NaN or infinite: a duration is made of it.
                options.seconds = Some(
                    value("--timeout")?
                        .parse::<f32>()
                        .ok()
                        .filter(|seconds| seconds.is_finite() && *seconds >= 0.)
                        .ok_or_else(|| "--timeout takes seconds.".to_owned())?,
                )
            }
            flag if flag.starts_with("--") => return Err(format!("Sid does not know {flag}.")),
            word => options.words.push(word.to_owned()),
        }
    }
    Ok(options)
}

pub(crate) const HELP: &str =
    "Page commands (the running Sid asks you once whether the program running them may use it):
  sid open <address> [--new-tab]     open in this session's tab, or a new one
  sid tab [list|use <n>|close [<n>]] the tabs of Sid's regular windows
  sid map [--all]                    number the page's controls (on screen, or --all)
  sid find <words>                   the controls whose name holds the words
  sid read [<element>]               the page's text, or an element's
  sid shot [--full] [--out file.png] a picture of the page
  sid click <element> [--double|--right]
  sid fill <element> <text> [--submit]
  sid type <text>  ·  sid press <keys>   (as Enter, Tab, cmd+a)
  sid select <element> <choice>  ·  sid check <element>  ·  sid uncheck <element>
  sid scroll down|up|top|bottom  ·  sid back  ·  sid forward  ·  sid reload
  sid wait [<words>] [--url <part>] [--timeout <s>]
  sid mcp [--config]                 serve these as MCP tools on standard input and output
An element is a number from the last map, a name, or a CSS selector with --css.
Every command takes --json and --tab <tab>. Exit codes: 0 done, 1 failed, 2 usage,
4 element not found, 5 timeout, 6 Sid not running or not allowing other programs.

A Sid of your own, for tests and agents (nothing of yours in it, nobody asked):
  sid launch [<address>] [--cdp[=<port>]] [--data-dir <folder>] [--keep] [--timeout <s>] [--json]
                                     start Sid in a temporary data folder and print how to
                                     reach it; Ctrl-C quits it and deletes the folder
  sid launch [options] -- <command>  run the command with SID_DATA_DIR (and SID_CDP_URL) set,
                                     then quit Sid; the exit code is the command's
  sid launch --detach [--json]       start it and leave it running
  sid status [--json]                which Sid answers, and whether sid launch started it
  sid quit [--timeout <s>]           quit a Sid that sid launch started (SID_DATA_DIR names it)";

/// Runs a command; its exit code.
pub(crate) fn run(command: &str, args: &[String], data: &Path) -> u8 {
    // Its flags are its own, and what follows -- is another program's.
    if command == "launch" {
        return super::launch::run(args);
    }
    // The agent, in debug mode, with options of its own (`agent_cli.rs`).
    if command == "agent" {
        return super::agent_cli::run(args, data);
    }
    let options = match parse(args) {
        Ok(options) => options,
        Err(error) => return fail(&Failure::new(USAGE, "usage", error), false),
    };
    let socket = super::server::socket_path(data);
    if command == "quit" {
        let wait = Duration::from_secs_f32(options.seconds.unwrap_or(30.).clamp(0.1, 600.));
        let mut session = Session::new(socket, Some(super::session::session_file(data)), "cli");
        return match super::launch::quit(data, &mut session, wait) {
            Ok(answer) => {
                print(&Answer::Value(answer), &options);
                0
            }
            Err(failure) => fail(&failure, options.json),
        };
    }
    if command == "mcp" {
        if options.config {
            println!("{}", mcp_config());
            return 0;
        }
        return super::tools::serve_mcp(socket);
    }
    let mut session = Session::new(socket, Some(super::session::session_file(data)), "cli");
    match command_result(command, &options, &mut session) {
        Ok(answer) => {
            print(&answer, &options);
            0
        }
        Err(failure) => fail(&failure, options.json),
    }
}

/// The MCP entry an assistant or an editor takes.
pub(crate) fn mcp_config() -> String {
    let command = std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "sid".into());
    serde_json::to_string_pretty(&json!({
        "mcpServers": { "sid": { "command": command, "args": ["mcp"] } }
    }))
    .unwrap_or_default()
}

/// What a command answered, for printing.
enum Answer {
    Value(Value),
    Status(Value),
    Map(Vec<Element>),
    Tabs(Value),
    Text(Value),
    Picture(PathBuf),
}

fn need<'a>(options: &'a Options, index: usize, what: &str) -> Result<&'a str, Failure> {
    options
        .words
        .get(index)
        .map(String::as_str)
        .ok_or_else(|| Failure::new(USAGE, "usage", format!("Give {what}.")))
}

fn command_result(
    command: &str,
    options: &Options,
    session: &mut Session,
) -> Result<Answer, Failure> {
    let tab = options.tab.as_deref();
    let element = |session: &mut Session| -> Result<String, Failure> {
        let word = need(
            options,
            0,
            "an element: a number from the last map, a name, or --css",
        )?;
        session.selector(&Target::parse(word, options.css), tab)
    };
    Ok(match command {
        "open" => Answer::Value(session.open(need(options, 0, "an address")?, options.new_tab)?),
        "tab" | "tabs" => match options.words.first().map(String::as_str) {
            None | Some("list") => Answer::Tabs(session.tabs()?),
            Some("use") => Answer::Value(session.use_tab(need(options, 1, "a tab")?)?),
            Some("close") => {
                Answer::Value(session.close_tab(options.words.get(1).map(String::as_str))?)
            }
            Some(other) => {
                return Err(Failure::new(
                    USAGE,
                    "usage",
                    format!("sid tab {other}: use list, use or close."),
                ));
            }
        },
        "status" => Answer::Status(session.call("status", json!({}))?),
        "map" => Answer::Map(session.map(options.all, tab)?),
        "find" => Answer::Map(session.find(&options.words.join(" "), tab)?),
        "read" => {
            let selector = match options.words.first() {
                Some(_) => Some(element(session)?),
                None => None,
            };
            Answer::Text(session.page("read", json!({ "selector": selector }), tab)?)
        }
        "shot" => {
            let answer = session.page("shot", json!({ "full": options.full }), tab)?;
            let png = answer["png"]
                .as_str()
                .and_then(|data| base64::engine::general_purpose::STANDARD.decode(data).ok())
                .ok_or_else(|| Failure::new(FAILED, "failed", "Sid sent no picture."))?;
            let path = options.out.clone().unwrap_or_else(|| {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs());
                PathBuf::from(format!("sid-shot-{stamp}.png"))
            });
            std::fs::write(&path, png).map_err(|error| {
                Failure::new(
                    FAILED,
                    "failed",
                    format!("The picture could not be saved: {error}"),
                )
            })?;
            Answer::Picture(path)
        }
        "click" => {
            let selector = element(session)?;
            Answer::Value(session.page(
                "click",
                json!({ "selector": selector, "double": options.double, "right": options.right }),
                tab,
            )?)
        }
        "fill" => {
            let selector = element(session)?;
            let text = need(options, 1, "the text to fill in")?;
            Answer::Value(session.page(
                "fill",
                json!({ "selector": selector, "text": text, "submit": options.submit }),
                tab,
            )?)
        }
        "type" => {
            Answer::Value(session.page("type", json!({ "text": options.words.join(" ") }), tab)?)
        }
        "press" => {
            Answer::Value(session.page("press", json!({ "keys": options.words.join(" ") }), tab)?)
        }
        "select" => {
            let selector = element(session)?;
            let option = need(options, 1, "the choice")?;
            Answer::Value(session.page(
                "select",
                json!({ "selector": selector, "option": option }),
                tab,
            )?)
        }
        "check" | "uncheck" => {
            let selector = element(session)?;
            Answer::Value(session.page(
                "check",
                json!({ "selector": selector, "checked": command == "check" }),
                tab,
            )?)
        }
        "scroll" => {
            let way = options.words.first().map_or("down", String::as_str);
            Answer::Value(session.page("scroll", json!({ "way": way }), tab)?)
        }
        "back" | "forward" | "reload" => Answer::Value(session.page(command, json!({}), tab)?),
        "wait" => {
            let text = (!options.words.is_empty()).then(|| options.words.join(" "));
            let limit = Duration::from_secs_f32(options.seconds.unwrap_or(30.).clamp(0.1, 600.));
            Answer::Value(session.wait(text.as_deref(), options.url.as_deref(), limit, tab)?)
        }
        other => {
            return Err(Failure::new(
                USAGE,
                "usage",
                format!("Sid does not know the command {other}."),
            ));
        }
    })
}

fn print(answer: &Answer, options: &Options) {
    let mut out = io::stdout().lock();
    if options.json {
        let mut value = match answer {
            Answer::Value(value) | Answer::Text(value) | Answer::Status(value) => value.clone(),
            Answer::Map(map) => json!({ "elements": map }),
            Answer::Tabs(tabs) => json!({ "tabs": tabs }),
            Answer::Picture(path) => json!({ "file": path }),
        };
        if !value.is_object() {
            value = json!({ "result": value });
        }
        value["v"] = json!(1);
        value["ok"] = json!(true);
        let _ = writeln!(out, "{value}");
        return;
    }
    match answer {
        Answer::Map(map) if map.is_empty() => {
            let _ = writeln!(out, "No controls.");
        }
        Answer::Map(map) => {
            for element in map {
                let _ = writeln!(
                    out,
                    "{:>3}  {:<9} {}",
                    element.n, element.role, element.name
                );
            }
        }
        Answer::Tabs(tabs) => {
            for tab in tabs.as_array().into_iter().flatten() {
                let mark = if tab["session"] == true { "*" } else { " " };
                let _ = writeln!(
                    out,
                    "{:>3} {mark} {}  {}  [{}]",
                    tab["n"],
                    tab["title"].as_str().unwrap_or_default(),
                    tab["url"].as_str().unwrap_or_default(),
                    tab["tab"].as_str().unwrap_or_default()
                );
            }
        }
        Answer::Text(value) => {
            let _ = writeln!(out, "{}", value["text"].as_str().unwrap_or_default());
        }
        Answer::Status(value) => {
            let owned = if value["automation"] == true {
                "started with sid launch"
            } else {
                "yours, with your own tabs"
            };
            let _ = writeln!(
                out,
                "Sid {} (pid {}), {owned}: {} tabs in {} windows.\nData folder: {}",
                value["sid"].as_str().unwrap_or("?"),
                value["pid"],
                value["tabs"],
                value["windows"],
                value["data_dir"].as_str().unwrap_or_default(),
            );
        }
        Answer::Picture(path) => {
            let _ = writeln!(out, "{}", path.display());
        }
        Answer::Value(value) => {
            if let Some(tab) = value["tab"].as_str() {
                let _ = writeln!(out, "Tab {tab}");
            } else if value["quit"] == true {
                let _ = writeln!(out, "Sid quit.");
            }
        }
    }
}

pub(super) fn fail(failure: &Failure, json: bool) -> u8 {
    if json {
        println!(
            "{}",
            json!({ "v": 1, "ok": false, "error": {
                "code": failure.code, "kind": failure.kind,
                "message": failure.message, "hint": failure.hint,
            }})
        );
    } else {
        eprintln!("sid: {}", failure.message);
        if let Some(hint) = failure.hint {
            eprintln!("{hint}");
        }
    }
    failure.code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn flags_and_words_are_told_apart() {
        let options = parse(&words("Sign in --double --tab 3-12 --json")).unwrap();
        assert_eq!(options.words, ["Sign", "in"]);
        assert!(options.double && options.json);
        assert_eq!(options.tab.as_deref(), Some("3-12"));
        assert!(parse(&words("--tab")).is_err());
        assert!(parse(&words("--hidden")).is_err());
        assert_eq!(parse(&words("--timeout 2.5")).unwrap().seconds, Some(2.5));
        assert!(parse(&words("--timeout nan")).is_err());
        assert!(parse(&words("--timeout inf")).is_err());
        assert!(parse(&words("--timeout -1")).is_err());
    }

    #[test]
    fn without_sid_running_a_command_says_so_with_code_6() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(
            run("tab", &[], folder.path()),
            super::super::session::NOT_REACHABLE
        );
        assert_eq!(run("open", &[], folder.path()), USAGE);
        assert_eq!(run("click", &words("--nonsense"), folder.path()), USAGE);
    }

    #[test]
    fn status_and_quit_need_a_sid_and_launch_checks_its_flags_before_it_starts_anything() {
        let folder = tempfile::tempdir().unwrap();
        let none = super::super::session::NOT_REACHABLE;
        assert_eq!(run("status", &[], folder.path()), none);
        assert_eq!(run("quit", &[], folder.path()), none);
        assert_eq!(run("status", &words("--nonsense"), folder.path()), USAGE);
        // Nothing here starts a Sid: each of these is refused while the words are read.
        assert_eq!(run("launch", &words("--nonsense"), folder.path()), USAGE);
        assert_eq!(run("launch", &words("--cdp=80"), folder.path()), USAGE);
        assert_eq!(
            run("launch", &words("--detach -- true"), folder.path()),
            USAGE
        );
        assert_eq!(run("launch", &words("a.com b.com"), folder.path()), USAGE);
        assert!(
            COMMANDS.contains(&"launch")
                && COMMANDS.contains(&"status")
                && COMMANDS.contains(&"quit")
        );
    }
}
