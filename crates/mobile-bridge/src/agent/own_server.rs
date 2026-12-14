//! A mission on a model server of the person's own (docs/agent-core.md H4.6 in the app): a server on this computer that
//! speaks OpenAI's chat API, as Ollama does, takes every call of the run, the router's and the checks' included, and
//! needs no key. The web view is the scripted one of `tests`.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Map, Value, json};

use super::*;
use crate::agent::{
    tests::{NoPage, Scripted, URL},
    view::{MobileHow, MobileLine},
};

/// What the server answers the step on the page: the answer, with the line of the page it stands on.
const DONE: &str = r#"{"status":"done","message":"Found it.","answer":"The library is open from 9 to 5.","source":[{"node":1,"text":"Open 9 to 5"}],"actions":[]}"#;

/// A model server on this computer that answers each call as a model would, and keeps what it was asked.
struct ModelServer {
    address: String,
    /// What each call was (`decide`, `sheet`, `step`, `words`) and the key it carried.
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

impl ModelServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = asked.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let kept = kept.clone();
                thread::spawn(move || serve(stream, &kept));
            }
        });
        Self { address, asked }
    }

    fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }
}

/// One call: the request read, its answer written, the connection closed.
fn serve(mut stream: TcpStream, asked: &Mutex<Vec<(String, String)>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let (mut length, mut bearer) = (0, String::new());
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        let (name, value) = line.split_once(':').unwrap_or((&line, ""));
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "authorization" => bearer = value.trim().to_owned(),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let request: Value = serde_json::from_slice(&body).unwrap_or_default();
    let (kind, content) = reply(&request);
    asked.lock().unwrap().push((kind.to_owned(), bearer));
    let (kind, body) = if request["stream"] == json!(true) {
        let chunk = json!({"choices": [{"index": 0, "delta": {"content": content}}]});
        let last = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}});
        (
            "text/event-stream",
            format!("data: {chunk}\n\ndata: {last}\n\ndata: [DONE]\n\n"),
        )
    } else {
        let answer = json!({"model": request["model"], "choices": [{"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 1, "completion_tokens": 1}});
        ("application/json", answer.to_string())
    };
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// What a model answers a call, told apart by what it asks: the decisions in words, the step on the page (its reply's
/// schema), the reading of the request into its sheet, and words for anything else.
fn reply(request: &Value) -> (&'static str, String) {
    let text: String = request["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|message| match &message["content"] {
            Value::String(text) => text.clone(),
            Value::Array(parts) => parts
                .iter()
                .filter_map(|part| part["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    if text.contains("You are a decision model.") {
        ("decide", decisions(&text))
    } else if request["response_format"]["json_schema"]["name"] == "step" {
        ("step", DONE.to_owned())
    } else if text.contains("done_when") && text.contains("start_url") {
        let sheet = json!({"start_url": URL, "done_when": "the opening hours are read", "approach": [], "watch_out": [], "allow": {},
            "relentless": false, "show_screen": false, "summary": "Find the library's opening hours"});
        ("sheet", sheet.to_string())
    } else {
        ("words", "Done.".to_owned())
    }
}

/// The router takes the browser (`act`, else the first option of a choice), and every yes/no question is no.
fn decisions(text: &str) -> String {
    let mut answers = Map::new();
    let mut choice: Option<(String, Vec<String>)> = None;
    let settle = |choice: Option<(String, Vec<String>)>, answers: &mut Map<String, Value>| {
        if let Some((key, options)) = choice {
            let pick = options
                .iter()
                .find(|option| *option == "act")
                .or(options.first())
                .cloned()
                .unwrap_or_default();
            answers.insert(
                key,
                json!({"choice": pick, "probabilities": {pick.clone(): 1.0}}),
            );
        }
    };
    for line in text.lines() {
        if let Some(asked) = line.strip_prefix("- ") {
            settle(choice.take(), &mut answers);
            if let Some((key, _)) = asked.split_once(" (yes/no):") {
                answers.insert(key.to_owned(), json!({"probability": 0.0}));
            } else if let Some((key, _)) = asked.split_once(" (choice):") {
                choice = Some((key.to_owned(), Vec::new()));
            }
        } else if let (Some((_, options)), Some(option)) =
            (choice.as_mut(), line.trim_start().strip_prefix("option "))
        {
            options.extend(
                option
                    .split_once(':')
                    .map(|(name, _)| name.trim().to_owned()),
            );
        }
    }
    settle(choice.take(), &mut answers);
    json!({"answers": answers}).to_string()
}

#[test]
fn a_mission_runs_on_a_model_server_of_the_persons_own_and_nothing_goes_elsewhere() {
    let server = ModelServer::start();
    let folder = tempfile::tempdir().unwrap();
    let page = Arc::new(Scripted::default());
    let agent = MobileAgent::new(
        folder.path().to_string_lossy().into_owned(),
        MobileAgentSettings {
            provider: MobileKeyProvider::OpenAi,
            key: String::new(),
            server: Some(server.address.clone()),
            driving_model: "local-model".into(),
            decision_model: String::new(),
            language: String::new(),
        },
        page.clone(),
        Arc::new(NoPage),
    );
    let id = agent.open();
    agent
        .send(
            id.clone(),
            MobileIntent::Type {
                text: "When is the library open?".into(),
            },
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let mission = loop {
        let mission = agent.mission(id.clone()).unwrap();
        if mission.ended.is_some() && !agent.running(id.clone()) {
            break mission;
        }
        assert!(
            Instant::now() < deadline,
            "the run did not end: {mission:#?}\n{:?}",
            server.asked()
        );
        thread::sleep(Duration::from_millis(20));
    };
    let ended = mission.ended.clone().unwrap();
    assert_eq!(
        ended.how,
        MobileHow::Done,
        "{ended:?}\n{:#?}\n{:?}",
        mission.lines,
        server.asked()
    );
    assert!(ended.text.contains("9 to 5"), "{}", ended.text);
    assert!(
        mission.lines.iter().any(|line| matches!(line, MobileLine::Sources { sources } if sources.iter().any(|source| source.url == URL))),
        "the answer names the page it stands on: {:#?}",
        mission.lines
    );
    let asked = server.asked();
    let kinds: Vec<&str> = asked.iter().map(|(kind, _)| kind.as_str()).collect();
    // The router asked the server in words; the request was read, and the page was worked on.
    for kind in ["decide", "sheet", "step"] {
        assert!(kinds.contains(&kind), "no {kind} call: {kinds:?}");
    }
    assert!(
        asked.iter().all(|(_, bearer)| bearer == "Bearer local"),
        "{asked:?}"
    );
    assert!(
        page.asked()
            .iter()
            .any(|asked| asked.starts_with("navigate")),
        "{:?}",
        page.asked()
    );
}
