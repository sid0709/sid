//! What a run does with the person's vault, against a page that answers as Chromium would.

use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    sync::Mutex,
};

use engine_cef::FileTarget;
use memory_vault::agent::{RunVault, Secrets};
use sid_harness::{
    action::{Action, Kind, Target},
    observe::Opened,
    ports::{Error, Model, ModelRequest, ModelResponse},
    profile::Profile,
    run::Config,
    task::{Mode, Resource, Task},
};

use super::super::*;
use crate::vault::Kit;

const PAGE: &str = "https://example.com/apply";
const SECRET: &str = "123-45-6789";
const KEY: &str = "national-id";
const FILE: &str = "/vault/Resumes/Resume.pdf";
const WAIT: Duration = Duration::from_secs(20);

/// How the page the tests act on answers.
#[derive(Clone, Copy, Default)]
struct Page {
    /// Whether a password box has the focus.
    password_box: bool,
    /// What the node of an upload resolves to when it is or holds a file control.
    control: Option<&'static str>,
    disabled: bool,
    /// The node whose click is answered with a held file picker.
    picker: Option<i64>,
    /// Whether the field shows the person's number before anything is typed.
    filled: bool,
}

struct Chromium {
    page: Page,
    pressed: bool,
    /// What was done to the page.
    done: Vec<String>,
}

impl Chromium {
    fn new(page: Page) -> Self {
        Self {
            page,
            pressed: false,
            done: Vec::new(),
        }
    }

    fn field(&self) -> &str {
        match self
            .done
            .iter()
            .rev()
            .find_map(|line| line.strip_prefix("type "))
        {
            Some(typed) => typed,
            None if self.page.filled => SECRET,
            None => "",
        }
    }

    fn answer(&mut self, request: PageRequest) -> PageReply {
        let viewport = json!({"width": 800, "height": 600, "scrollX": 0, "scrollY": 0,
            "pageWidth": 800, "pageHeight": 600});
        Ok(match request {
            PageRequest::Frame => {
                json!({"frameTree": {"frame": {"id": "main", "loaderId": "one", "url": PAGE}}})
            }
            PageRequest::World(_) => json!({"executionContextId": 7}),
            // The field echoes what was typed in it, as forms do.
            PageRequest::Snapshot(_) => json!({"result": {"value": {
                "screenshot": "", "url": PAGE, "title": "Apply", "viewport": viewport,
                "page": {"nodes": [{"id": 1, "role": "textbox", "name": "ID number", "depth": 0,
                    "x": 10, "y": 10, "w": 100, "h": 20, "value": self.field()}]},
            }}}),
            PageRequest::Screenshot => return Err("No picture.".into()),
            PageRequest::Measure(_) => json!({"result": {"value": {
                "url": PAGE, "viewport": viewport, "revision": 0,
                "editable": false, "secretField": self.page.password_box,
            }}}),
            PageRequest::Read(..) => {
                json!({"result": {"value": format!("Your ID: {SECRET}")}})
            }
            PageRequest::Type(text) => {
                self.done.push(format!("type {text}"));
                json!({})
            }
            PageRequest::InterceptFiles(held) => {
                self.done.push(format!("hold pickers {held}"));
                json!({})
            }
            PageRequest::Mouse(mouse) => {
                if mouse["type"] == "mousePressed" {
                    self.pressed = true;
                    self.done.push("press".into());
                }
                json!({})
            }
            PageRequest::TakeFileChooser => {
                let pressed = std::mem::take(&mut self.pressed);
                match self.page.picker.filter(|_| pressed) {
                    Some(node) => json!({"backendNodeId": node}),
                    None => Value::Null,
                }
            }
            PageRequest::FileControl { id, .. } => {
                self.done.push(format!("file control of {id}"));
                match self.page.control {
                    Some(object) => json!({"result": {"objectId": object}}),
                    None => json!({"result": {"value": null}}),
                }
            }
            PageRequest::FileDisabled(_) => json!({"result": {"value": self.page.disabled}}),
            PageRequest::Target(..) => {
                json!({"result": {"value": {"x": 100, "y": 100, "role": "button", "name": "Upload"}}})
            }
            PageRequest::SetFiles { control, path } => {
                let control = match control {
                    FileTarget::Object(object) => object,
                    FileTarget::Node(node) => format!("node {node}"),
                };
                self.done.push(format!("set {control} {path}"));
                json!({})
            }
            _ => json!({}),
        })
    }
}

/// A browser holding `kit` that has looked at a page answering as `page` says.
fn looking(page: Page, kit: Kit) -> (TabBrowser, thread::JoinHandle<Vec<String>>, Observation) {
    let (events, received) = mpsc::channel();
    let chromium = thread::spawn(move || {
        let mut chromium = Chromium::new(page);
        for event in received {
            if let Event::Page(request, reply) = event {
                let _ = reply.send(chromium.answer(request));
            }
        }
        chromium.done
    });
    let mut browser = TabBrowser::new(events, Arc::new(AtomicBool::new(false))).with_vault(kit);
    let look = browser.observe(false).expect("the page is looked at");
    (browser, chromium, look)
}

fn with_a_file() -> Kit {
    Kit {
        run: RunVault {
            resources: vec![Resource {
                id: "f1".into(),
                name: "Resume.pdf".into(),
                description: "Resumes/Resume.pdf".into(),
                ..Resource::default()
            }],
            files: vec![("f1".into(), PathBuf::from(FILE))],
            ..RunVault::default()
        },
        ..Kit::default()
    }
}

fn with_a_secret() -> Kit {
    let secrets = Secrets::default();
    secrets.set(BTreeMap::from([(KEY.to_owned(), SECRET.to_owned())]));
    Kit {
        secrets,
        ..Kit::default()
    }
}

fn node(id: u32, role: &str, name: &str) -> Target {
    Target {
        id,
        role: role.into(),
        name: name.into(),
        ..Target::default()
    }
}

fn upload(target: Option<Target>) -> Action {
    let mut action = Action::new(
        "s1a1",
        Kind::Upload {
            x: 100.,
            y: 100.,
            resource: "f1".into(),
            file_name: "Resume.pdf".into(),
        },
    );
    action.target = target;
    action
}

fn typing(id: &str, key: &str) -> Action {
    Action::new(
        id,
        Kind::Type {
            text: String::new(),
            secret: true,
            vault: Some(key.into()),
        },
    )
}

#[test]
fn an_upload_goes_straight_to_the_file_control_of_its_target() {
    let page = Page {
        control: Some("control"),
        ..Page::default()
    };
    let (mut browser, chromium, _) = looking(page, with_a_file());
    let results = browser
        .act(&[upload(Some(node(3, "button", "Upload your résumé")))])
        .unwrap();
    assert_eq!(
        (results[0].ok, results[0].detail.as_str()),
        (true, "attached Resumes/Resume.pdf"),
        "{}",
        results[0].error
    );
    drop(browser);
    assert_eq!(
        chromium.join().unwrap(),
        [
            "hold pickers true",
            "file control of 3",
            &format!("set control {FILE}")
        ]
    );
}

#[test]
fn an_upload_with_no_file_control_clicks_and_answers_the_picker_it_opens() {
    let page = Page {
        picker: Some(12),
        ..Page::default()
    };
    let (mut browser, chromium, _) = looking(page, with_a_file());
    let results = browser.act(&[upload(None)]).unwrap();
    assert!(results[0].ok, "{}", results[0].error);
    assert_eq!(results[0].opened, None);
    drop(browser);
    assert_eq!(
        chromium.join().unwrap(),
        [
            "hold pickers true",
            "hold pickers true",
            "press",
            &format!("set node 12 {FILE}")
        ]
    );
}

#[test]
fn an_upload_that_cannot_be_made_says_why_and_hands_the_page_nothing() {
    let disabled = Page {
        control: Some("control"),
        disabled: true,
        ..Page::default()
    };
    for (page, kit, why) in [
        (
            disabled,
            with_a_file(),
            "the file control is disabled: the page does not take a file there yet",
        ),
        (disabled, Kit::default(), "the task has no file to upload"),
        (
            Page::default(),
            with_a_file(),
            "the click did not open a file picker",
        ),
    ] {
        let (mut browser, chromium, _) = looking(page, kit);
        let results = browser
            .act(&[upload(Some(node(3, "button", "Upload")))])
            .unwrap();
        // The third page has no control for the node and opens no picker for the click.
        assert_eq!(
            (results[0].ok, results[0].error.as_str()),
            (false, why),
            "{why}"
        );
        drop(browser);
        assert!(
            chromium
                .join()
                .unwrap()
                .iter()
                .all(|line| !line.starts_with("set ")),
            "{why}"
        );
    }
}

#[test]
fn a_click_that_opens_a_file_picker_is_told_to_the_run() {
    let page = Page {
        picker: Some(5),
        ..Page::default()
    };
    let (mut browser, chromium, _) = looking(page, Kit::default());
    let click = Action::new(
        "s1a1",
        Kind::Click {
            x: 100.,
            y: 100.,
            modifiers: String::new(),
        },
    );
    let results = browser.act(&[click]).unwrap();
    assert!(results[0].ok, "{}", results[0].error);
    assert_eq!(results[0].opened, Some(Opened::FilePicker));
    browser.release_pickers();
    drop(browser);
    assert_eq!(
        chromium.join().unwrap(),
        ["hold pickers true", "press", "hold pickers false"]
    );
}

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
struct Told {
    replies: Mutex<VecDeque<&'static str>>,
    heard: Arc<Mutex<Vec<String>>>,
}

impl Model for Told {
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
    let model = Told {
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
        let mut browser = TabBrowser::new(events, Arc::new(AtomicBool::new(false)));
        let result = run(
            &agent,
            &id,
            &mut browser,
            &command_rx,
            &NoTools,
            &mut Journey::default(),
        );
        browser.event(Event::Finished(result));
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
            Event::Question(question) => {
                assert!(question.private);
                assert_eq!(question.about, "National ID number");
                order.push("question");
            }
            Event::Awaiting(question) => {
                order.push("awaiting");
                assert!(chromium.done.is_empty(), "{:?}", chromium.done);
                commands
                    .send(Command::Private {
                        id: question,
                        key: KEY.into(),
                        label: "National ID number".into(),
                        value: SECRET.into(),
                    })
                    .unwrap();
            }
            Event::Resumed => order.push("resumed"),
            Event::Paused(why) => panic!("the run paused: {why}"),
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
