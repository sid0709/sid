use std::{collections::VecDeque, sync::Mutex};

use sid_harness::{
    ports::{Error, Model, ModelRequest, ModelResponse, ToolPort},
    profile::Profile,
    run::{Agent, Config},
    task::{Mode, Task},
};

use super::*;
use crate::sidebar::agent::{conduct::Journey, execution::run};

#[test]
fn a_private_detail_is_typed_by_its_key_and_taken_out_of_all_the_run_is_told() {
    let page = Page {
        password_box: true,
        filled: true,
        ..Page::default()
    };
    let (mut browser, chromium, look) = looking(page, with_a_secret());
    assert_eq!(look.page.unwrap().nodes[0].value, "[private]");
    let mut read = Action::new("s1a2", Kind::Read);
    read.target = Some(node(1, "textbox", "ID number"));
    let results = browser.act(&[typing("s1a1", KEY), read]).unwrap();
    assert!(results[0].ok, "{}", results[0].error);
    assert_eq!(results[1].detail, "Your ID: [private]");
    // A detail the run was not handed stops the batch there.
    let results = browser
        .act(&[
            typing("s2a1", "passport"),
            Action::new("s2a2", Kind::Wait { ms: 1 }),
        ])
        .unwrap();
    assert_eq!(
        results[0].error,
        "the value of the vault detail \"passport\" was not handed to the runner by the app, so it was not typed"
    );
    assert_eq!(results[1].error, format!("not run: {}", results[0].error));
    // Words that are no secret are not typed into a password box.
    let plain = Action::new(
        "s3a1",
        Kind::Type {
            text: "hello".into(),
            secret: false,
            vault: None,
        },
    );
    let results = browser.act(&[plain]).unwrap();
    assert_eq!(
        (results[0].unreached, results[0].error.as_str()),
        (true, "No editable field has focus.")
    );
    drop(browser);
    let typed: Vec<_> = chromium
        .join()
        .unwrap()
        .into_iter()
        .filter(|line| line.starts_with("type "))
        .collect();
    assert_eq!(typed, [format!("type {SECRET}")]);
}

/// A model that replies in turn, and keeps all it was told.
struct Replies {
    replies: Mutex<VecDeque<&'static str>>,
    heard: Arc<Mutex<Vec<String>>>,
}

impl Model for Replies {
    fn name(&self) -> &str {
        "vault-test"
    }

    fn complete(&self, request: ModelRequest) -> Result<ModelResponse, Error> {
        self.heard
            .lock()
            .unwrap()
            .extend(request.messages.into_iter().map(|message| message.text));
        Ok(ModelResponse {
            content: self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("one scripted reply per step")
                .into(),
            ..ModelResponse::default()
        })
    }
}

struct NoTools;

impl ToolPort for NoTools {
    fn call(&self, _: &sid_harness::tools::Tool, _: Value) -> Result<String, String> {
        unreachable!("no tool is connected")
    }
}

#[test]
fn a_run_waits_for_a_private_detail_and_types_it_without_ever_reading_it() {
    let asks = r#"{"status":"need_person","message":"The form needs your national ID number.","question":{"text":"What is your national ID number?","about":"National ID number","options":null,"private":true},"stop":{"reason":"missing_detail","problem":"The form needs a national ID number.","action":"Give it in the chat."},"actions":[]}"#;
    let types = r#"{"status":"working","message":"Entering it.","actions":[{"kind":"type","text":"","vault":"national-id"}]}"#;
    let done = r#"{"status":"done","answer":"The number is entered."}"#;
    let heard = Arc::new(Mutex::new(Vec::new()));
    let model = Replies {
        // The source check makes one extra pass when the answer has no page citation.
        replies: Mutex::new(VecDeque::from([asks, types, done, done])),
        heard: heard.clone(),
    };
    let (events, received) = mpsc::channel();
    let (commands, command_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let config = Config {
            answer_waits: true,
            stop_passes: 0,
            max_stale: 100,
            ..Config::default()
        };
        let agent = Agent::new(config, Box::new(model));
        let mut task = Task::new("Apply with my details");
        task.mode = Mode::Dom;
        let id = agent.start(task, Profile::default());
        let finished = events.clone();
        let mut browser = tab_browser(events, Arc::new(AtomicBool::new(false)), None, None);
        let result = run(
            &agent,
            &id,
            &mut browser,
            &command_rx,
            &NoTools,
            &mut Journey::default(),
        );
        let _ = finished.send(Event::Finished(result));
    });

    let mut chromium = Chromium::new(Page {
        password_box: true,
        ..Page::default()
    });
    let mut order = Vec::new();
    let result = loop {
        match received.recv_timeout(WAIT).expect("an agent event") {
            Event::Page(request, reply) => {
                let _ = reply.send(chromium.answer(request));
            }
            Event::Told(Told::Question(question)) => {
                assert!(question.private);
                assert_eq!(question.about, "National ID number");
                order.push("question");
            }
            Event::Told(Told::Awaiting(question)) => {
                order.push("awaiting");
                assert!(chromium.done.is_empty(), "{:?}", chromium.done);
                commands
                    .send(RunCommand::Private {
                        id: question,
                        key: KEY.into(),
                        label: "National ID number".into(),
                        value: SECRET.into(),
                    })
                    .unwrap();
            }
            Event::Told(Told::Resumed) => order.push("resumed"),
            Event::Told(Told::Paused(why)) => panic!("the run paused: {why}"),
            Event::Finished(result) => break result,
            _ => {}
        }
    };
    worker.join().unwrap();
    assert_eq!(result.unwrap(), "The number is entered.");
    assert_eq!(order, ["question", "awaiting", "resumed"]);
    assert!(
        chromium.done.contains(&format!("type {SECRET}")),
        "{:?}",
        chromium.done
    );
    let heard = heard.lock().unwrap();
    assert!(
        heard.iter().any(|text| text.contains("privately")),
        "the run is told how the detail was given"
    );
    assert!(
        heard
            .iter()
            .any(|text| text.contains("value=\"[private]\"")),
        "the run looked at the filled field"
    );
    assert!(
        heard.iter().all(|text| !text.contains(SECRET)),
        "the model read the number"
    );
}
