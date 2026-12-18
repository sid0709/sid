//! The computer's clock as a tool of every run: `getCurrentTime`.

use std::{
    sync::{
        Arc, Mutex,
        atomic::AtomicBool,
        mpsc::{self, Receiver},
    },
    thread,
    time::Duration,
};

use engine_cef::PageRequest;
use serde_json::json;
use sid_harness::{
    ports::{Error, Model, ModelRequest, ModelResponse},
    profile::Profile,
    resource::{ResourceKind, ResourceStatus},
    run::{Agent, Config},
    task::{Mode, Task},
    tools::Tool,
};

use super::{Toolbox, toolbox};
use crate::{
    clock,
    sidebar::agent::{Event, Told, browser::tab_browser, conduct::Journey, execution::run},
};

const TIMEOUT: Duration = Duration::from_secs(5);

fn with_clock() -> (Toolbox, Tool) {
    let (events, _) = mpsc::channel();
    let (mut tools, catalog) = toolbox(None, &events).unwrap();
    assert!(
        catalog.is_empty(),
        "a profile with no connections has no tools of its own"
    );
    let tool = tools.with_clock();
    (tools, tool)
}

/// A model that answers from a script and keeps what it was asked.
struct Recorder {
    script: Mutex<std::vec::IntoIter<&'static str>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Model for Recorder {
    fn name(&self) -> &str {
        "clock-test"
    }

    fn complete(&self, request: ModelRequest) -> Result<ModelResponse, Error> {
        let text: Vec<_> = request.messages.iter().map(|m| m.text.as_str()).collect();
        self.asked.lock().unwrap().push(text.join("\n"));
        Ok(ModelResponse {
            content: self
                .script
                .lock()
                .unwrap()
                .next()
                .expect("one scripted reply per step")
                .into(),
            ..ModelResponse::default()
        })
    }
}

#[test]
fn a_model_that_asks_for_the_time_is_given_it_without_a_question() {
    let (tools, tool) = with_clock();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (events_tx, events): (_, Receiver<Event>) = mpsc::channel();
    let (_commands, commands_rx) = mpsc::channel();
    let day = clock::get_current_time().date();
    let worker = {
        let asked = asked.clone();
        thread::spawn(move || {
            let done = r#"{"status":"done","answer":"It is late in the evening."}"#;
            let agent = Agent::new(
                Config::default(),
                Box::new(Recorder {
                    script: Mutex::new(
                        vec![
                            r#"{"status":"working","tool":{"id":"get-current-time","argumentsJson":"{}"},"actions":[]}"#,
                            done,
                            // The check of the answer's sources makes one more pass.
                            done,
                        ]
                        .into_iter(),
                    ),
                    asked,
                }),
            );
            let mut task = Task::new("What time is it?");
            task.mode = Mode::Dom;
            task.tools.push(tool);
            let id = agent.start(task, Profile::default());
            let finished = events_tx.clone();
            let mut browser = tab_browser(events_tx, Arc::new(AtomicBool::new(false)), None, None);
            let result = run(
                &agent,
                &id,
                &mut browser,
                &commands_rx,
                &tools,
                &mut Journey::default(),
            );
            let _ = finished.send(Event::Finished(result));
        })
    };
    let mut activity = Vec::new();
    loop {
        match events.recv_timeout(TIMEOUT).expect("agent event") {
            Event::Page(PageRequest::Frame, reply) => {
                reply.send(Ok(json!({"startPage": true}))).unwrap();
            }
            Event::Told(Told::Question(question)) => {
                panic!(
                    "the clock needs no answer from the person: {}",
                    question.text
                )
            }
            Event::Told(Told::Resources(events)) => {
                for event in events {
                    activity.push((event.kind, event.status, event.title));
                }
            }
            Event::Finished(result) => {
                assert_eq!(result.unwrap(), "It is late in the evening.");
                break;
            }
            _ => {}
        }
    }
    worker.join().unwrap();
    assert_eq!(
        activity,
        [
            (
                ResourceKind::App,
                ResourceStatus::Started,
                "Current time".to_owned()
            ),
            (
                ResourceKind::App,
                ResourceStatus::Succeeded,
                "Current time".to_owned()
            ),
        ]
    );
    let asked = asked.lock().unwrap();
    // The model is told of the tool before it asks for it, and given the answer after.
    assert!(
        asked[0].contains("get-current-time") && asked[0].contains("getCurrentTime"),
        "the first prompt lists the tool"
    );
    let next = asked
        .get(1)
        .expect("the model was asked again with the answer");
    assert!(
        next.contains("\"iso8601\""),
        "the clock's answer is in the next prompt"
    );
    assert!(
        next.contains(&day) || next.contains(&clock::get_current_time().date()),
        "and it is today's date: {day}"
    );
}
