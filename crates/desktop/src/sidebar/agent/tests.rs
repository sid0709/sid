use std::{sync::Mutex, time::Duration};

use sid_harness::{
    ports::{Error, Model, ModelRequest, ModelResponse, ToolPort},
    profile::Profile,
    resource::{ResourceKind, ResourceStatus},
    run::{Agent, Config},
    skill::built_in,
    task::{Mode, Task},
    tools::Tool,
    vault::{Answer, Vault},
};

use super::{browser::tab_browser, conduct::Journey, execution::run, *};

mod vault;

const TIMEOUT: Duration = Duration::from_secs(5);

struct Script(Mutex<std::array::IntoIter<&'static str, 4>>);

impl Model for Script {
    fn name(&self) -> &str {
        "activity-test"
    }

    fn complete(&self, _: ModelRequest) -> Result<ModelResponse, Error> {
        Ok(ModelResponse {
            content: self
                .0
                .lock()
                .unwrap()
                .next()
                .expect("one scripted reply per step")
                .into(),
            ..ModelResponse::default()
        })
    }
}

struct Calendar(Receiver<()>);

impl ToolPort for Calendar {
    fn call(&self, tool: &Tool, arguments: Value) -> Result<String, String> {
        assert_eq!(tool.id, "calendar");
        assert_eq!(arguments, json!({}));
        self.0
            .recv_timeout(TIMEOUT)
            .expect("the UI must get Started before the tool completes");
        Ok("Private calendar data".into())
    }
}

#[test]
fn full_agent_streams_resource_events_and_waits_for_tool_approval() {
    use ResourceKind::{App, Memory, Skill};
    use ResourceStatus::{Opened, Started, Succeeded};

    let (event_tx, events) = mpsc::channel();
    let (commands, command_rx) = mpsc::channel();
    let (finish_tool, tool_gate) = mpsc::channel();
    let worker = thread::spawn(move || {
        let done = r#"{"status":"done","answer":"Preference and calendar checked."}"#;
        let script = [
            r#"{"status":"working","actions":[{"kind":"recall","key":"seat"},{"kind":"skill","name":"google-search"}]}"#,
            r#"{"status":"working","tool":{"id":"calendar","argumentsJson":"{}"},"actions":[]}"#,
            done,
            // The source check makes one extra pass when the answer has no page citation.
            done,
        ];
        let agent = Agent::new(
            Config::default(),
            Box::new(Script(Mutex::new(script.into_iter()))),
        );
        let mut task = Task::new("Check my stored preference and calendar");
        task.mode = Mode::Dom;
        task.skills.push(built_in("google-search").unwrap());
        task.tools.push(Tool {
            id: "calendar".into(),
            title: "Calendar".into(),
            description: "Read upcoming events".into(),
            kind: App,
            reaches: Vec::new(),
        });
        let profile = Profile::default().with_vault(Vault {
            answers: vec![Answer {
                id: "seat".into(),
                title: "Seat preference".into(),
                text: "Private preference".into(),
            }],
            ..Vault::default()
        });
        let id = agent.start(task, profile);
        let finished = event_tx.clone();
        let mut browser = tab_browser(event_tx, Arc::new(AtomicBool::new(false)), None, None);
        let result = run(
            &agent,
            &id,
            &mut browser,
            &command_rx,
            &Calendar(tool_gate),
            &mut Journey::default(),
        );
        let _ = finished.send(Event::Finished(result));
    });

    let mut approval = None;
    let mut activity = Vec::new();
    loop {
        match events.recv_timeout(TIMEOUT).expect("agent event") {
            Event::Page(PageRequest::Frame, reply) => {
                assert!(approval.is_none(), "the browser must wait for approval");
                reply.send(Ok(json!({"startPage": true}))).unwrap();
            }
            Event::Told(Told::Question(question)) => {
                assert!(question.tool);
                assert_eq!(activity, [(Memory, Opened, 0), (Skill, Opened, 1)]);
                assert!(approval.replace(question.id).is_none());
            }
            Event::Told(Told::Paused(_)) => {
                commands
                    .send(RunCommand::Answer {
                        id: approval.take().expect("tool approval question"),
                        text: String::new(),
                        allow: Some(true),
                    })
                    .unwrap();
            }
            Event::Told(Told::Resources(events)) => {
                for event in events {
                    assert!(!event.title.contains("Private"));
                    activity.push((event.kind, event.status, event.sequence));
                    if event.status == Started {
                        finish_tool.send(()).unwrap();
                    }
                }
            }
            Event::Finished(result) => {
                assert_eq!(result.unwrap(), "Preference and calendar checked.");
                break;
            }
            Event::Observed
            | Event::Told(Told::Progress(_))
            | Event::Told(Told::Plan(_))
            | Event::Told(Told::Status(_)) => {}
            Event::Told(Told::Note { .. }) | Event::Told(Told::Draft(_)) => {}
            Event::Told(Told::Action(action))
                if action == "Waiting for the page" && approval.is_none() => {}
            Event::Told(Told::Action(action)) => panic!("unexpected browser action: {action}"),
            Event::Navigate(_, _) => panic!("unexpected navigation"),
            Event::Page(_, _) => panic!("unexpected page request"),
            Event::Told(Told::Awaiting(_))
            | Event::Told(Told::Proposals(_))
            | Event::Told(Told::Fact(_)) => {
                panic!("this mission asks nothing of the vault")
            }
            Event::Told(Told::Resumed) => {}
            Event::CursorWorld(_)
            | Event::TabChanged
            | Event::Shown(_)
            | Event::Preview(_)
            | Event::Cursor(_)
            | Event::Told(Told::Picture(_))
            | Event::Told(Told::File(_))
            | Event::Told(Told::Crew(_))
            | Event::Told(Told::Piece(..))
            | Event::Tabs(_)
            | Event::BrowserData(_, _)
            | Event::TabState(_)
            | Event::TabAction(_, _)
            | Event::Beside(_)
            | Event::Over(_)
            | Event::Downloads(_, _)
            | Event::TabPreload(_, _)
            | Event::OpenResearch(_, _)
            | Event::SitePage(_, _, _)
            | Event::LeavePage(_)
            | Event::ResearchPage(_, _, _)
            | Event::SessionFetch(_, _)
            | Event::SessionLogin(_, _)
            | Event::CloseResearch
            | Event::ResearchPreload(_) => {
                panic!("unexpected browser event for a start-page mission")
            }
        }
    }
    worker.join().unwrap();
    assert_eq!(
        activity,
        [
            (Memory, Opened, 0),
            (Skill, Opened, 1),
            (App, Started, 2),
            (App, Succeeded, 3)
        ]
    );
}
