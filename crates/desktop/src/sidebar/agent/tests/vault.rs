//! What a run does with the person's vault, against a page that answers as Chromium would.

mod private_details;

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use engine_cef::FileTarget;
use memory_vault::agent::{RunVault, Secrets};
use sid_harness::{
    action::{Action, Kind, Target},
    browse::Tab,
    observe::{Observation, Opened},
    ports::Browser,
    task::Resource,
};

use super::super::{browser::tab_browser, *};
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
    /// Whether what a click lands on is a native dropdown (`input` of the page script).
    dropdown: bool,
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
            PageRequest::Script { operation, .. } if operation == "input" => {
                json!({"result": {"value": {"dropdown": self.page.dropdown}}})
            }
            // The page says that it has the file once it was handed one.
            PageRequest::Script { operation, .. } if operation == "fill" => {
                let holds = self.done.iter().any(|line| line.starts_with("set "));
                json!({"result": {"value": [{"holds": holds, "said": 0}]}})
            }
            _ => json!({}),
        })
    }
}

/// A browser holding `kit` that has looked at a page answering as `page` says.
fn looking(page: Page, kit: Kit) -> (Tab, thread::JoinHandle<Vec<String>>, Observation) {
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
    let mut browser = tab_browser(events, Arc::new(AtomicBool::new(false)), None, None)
        .with_vault(kit.run, kit.secrets);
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

/// The page script's own operations reach the page: a click on a native dropdown gives it the keyboard with no press,
/// so no native menu opens (2.8.0 refused `input` and every such click opened one).
#[test]
fn a_click_on_a_dropdown_presses_nothing() {
    let page = Page {
        dropdown: true,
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
    drop(browser);
    assert!(!chromium.join().unwrap().iter().any(|done| done == "press"));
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
