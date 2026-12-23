//! The phones' agent on the Mac, with a web view made of scripts: a mission as the app drives and
//! hears it, the web view asked as the harness asks a page, and a mission as the screens draw it.

use std::{
    io::Cursor,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use serde_json::json;
use sid_harness::{
    action::{Action, Kind},
    image,
    mission::{Change, MadeFile, MissionHost, Source},
    page::SCRIPT,
    run::{Choice, Question},
};

use super::*;
use crate::agent::{
    page::{MobileFrame, MobileHistory, MobileNavigation, MobilePageId, PageFailure, script_body},
    view::{
        MobileAskId, MobileAskKind, MobileChoice, MobileEnding, MobileHow, MobileLine,
        MobileRunState,
    },
};

pub(super) const URL: &str = "https://example.org/hours";

/// A web view that answers as WebKit would, and keeps what it was asked.
#[derive(Default)]
pub(super) struct Scripted {
    asked: Mutex<Vec<String>>,
}

impl Scripted {
    pub(super) fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn operation(body: &str) -> &'static str {
    ["snapshot", "measure", "cursor", "target", "scroll", "input"]
        .into_iter()
        .find(|operation| body.contains(&format!("(\"{operation}\",")))
        .unwrap_or("other")
}

impl MobilePage for Scripted {
    fn frame(&self, page: MobilePageId) -> Result<MobileFrame, PageFailure> {
        self.asked.lock().unwrap().push(format!("frame {page:?}"));
        Ok(MobileFrame {
            url: URL.into(),
            document: "1".into(),
            load_failure: None,
            start_page: false,
        })
    }

    fn run_script(&self, page: MobilePageId, body: String) -> Result<String, PageFailure> {
        assert!(body.contains(SCRIPT), "the harness's own page script runs");
        let operation = operation(&body);
        self.asked
            .lock()
            .unwrap()
            .push(format!("script {page:?} {operation}"));
        let viewport = json!({"width": 390, "height": 700, "scrollX": 0, "scrollY": 0, "pageWidth": 390, "pageHeight": 700});
        Ok(match operation {
            "snapshot" => {
                json!({"screenshot": "", "url": URL, "title": "Hours", "viewport": viewport,
                "load": {"drawn": true, "idle": true}, "page": {"nodes": [{"id": 1, "role": "text", "depth": 0,
                "name": "Open 9 to 5", "x": 10, "y": 10, "w": 200, "h": 20}]}})
                .to_string()
            }
            "measure" => json!({"url": URL, "viewport": viewport, "revision": 0, "editable": true})
                .to_string(),
            // The page script's events in place of real input.
            "input" => "true".into(),
            // What returns nothing comes back empty.
            _ => String::new(),
        })
    }

    fn picture(&self, page: MobilePageId) -> Result<Vec<u8>, PageFailure> {
        self.asked.lock().unwrap().push(format!("picture {page:?}"));
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image::RgbImage::new(390, 700))
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        Ok(bytes.into_inner())
    }

    fn navigate(&self, to: MobileNavigation) -> Result<(), PageFailure> {
        self.asked.lock().unwrap().push(format!("navigate {to:?}"));
        Ok(())
    }

    fn history(&self) -> Result<MobileHistory, PageFailure> {
        Ok(MobileHistory {
            can_go_back: true,
            can_go_forward: false,
        })
    }

    fn open_research(&self, _urls: Vec<String>) -> Result<(), PageFailure> {
        Ok(())
    }

    fn close_research(&self) {}

    fn cookie_names(&self, _address: String) -> Result<Vec<String>, PageFailure> {
        Ok(vec!["session".into()])
    }

    fn site_page(&self, origin: String, path: String, body: String, _timeout_ms: u64) -> Result<String, PageFailure> {
        self.asked.lock().unwrap().push(format!("site {origin}{path}"));
        // A request of a session script is made from a page of its own site; a skill's function is run as it is.
        if body.contains("credentials: 'include'") && body.contains("\"url\":\"https://www.example.com/api/items\"") {
            return Ok(json!({"status": 200, "text": "{\"items\":[1]}", "cut": false}).to_string());
        }
        assert!(body.starts_with("const value = await (async (a) => a.n + 1)({\"n\":1});"), "{body}");
        Ok("2".into())
    }

    fn looked(&self) {}
}

pub(super) struct NoPage;

impl MobileAgentApp for NoPage {
    fn page_in_view(&self) -> Option<MobilePageInView> {
        None
    }

    fn preview(&self, _mission: String, _picture: Vec<u8>) {}
}

/// An app that keeps the previews it was told, by mission.
#[derive(Default)]
struct Previewed(std::sync::Mutex<Vec<(String, Vec<u8>)>>);

impl MobileAgentApp for Previewed {
    fn page_in_view(&self) -> Option<MobilePageInView> {
        None
    }

    fn preview(&self, mission: String, picture: Vec<u8>) {
        self.0.lock().unwrap().push((mission, picture));
    }
}

/// What the app was told, in order.
#[derive(Default)]
struct Heard(Mutex<Vec<(String, u64)>>);

impl MobileAgentListener for Heard {
    fn changed(&self, mission: String, seq: u64) {
        self.0.lock().unwrap().push((mission, seq));
    }
}

fn settings(key: &str) -> MobileAgentSettings {
    MobileAgentSettings {
        provider: MobileKeyProvider::OpenRouter,
        key: key.into(),
        server: None,
        driving_model: "driving".into(),
        decision_model: "decider".into(),
        language: String::new(),
    }
}

#[test]
fn a_mission_with_no_key_ends_saying_so_the_app_hears_each_change_and_it_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_string_lossy().into_owned();
    let agent = MobileAgent::new(
        path.clone(),
        settings(" "),
        Arc::new(Scripted::default()),
        Arc::new(NoPage),
    );
    let heard = Arc::new(Heard::default());
    agent.listen(heard.clone());
    let id = agent.open();
    let sent = agent
        .send(
            id.clone(),
            MobileIntent::Type {
                text: "When is the library open?".into(),
            },
        )
        .unwrap();
    assert_eq!(
        sent,
        MobileSent {
            began: true,
            stopped: false,
            refused: None
        }
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    let mission = loop {
        let mission = agent.mission(id.clone()).unwrap();
        if mission.ended.is_some() && !agent.running(id.clone()) {
            break mission;
        }
        assert!(
            Instant::now() < deadline,
            "the run did not end: {mission:#?}"
        );
        thread::sleep(Duration::from_millis(20));
    };
    let ended = mission.ended.clone().unwrap();
    assert_eq!(ended.how, MobileHow::Failed);
    assert!(ended.text.contains("model key"), "{}", ended.text);
    assert!(
        mission.lines.contains(&MobileLine::Person {
            text: "When is the library open?".into()
        }),
        "{:#?}",
        mission.lines
    );
    let heard = heard.0.lock().unwrap().clone();
    assert!(heard.iter().all(|(told, _)| *told == id));
    assert_eq!(
        heard.iter().map(|(_, seq)| *seq).collect::<Vec<_>>(),
        (1..=mission.seq).collect::<Vec<_>>()
    );
    assert_eq!(
        agent.send("m-none".into(), MobileIntent::Stop),
        Err(AgentError::NoMission)
    );
    // The mission is kept in the app's folder, and taken up again by a new agent.
    let again = MobileAgent::new(
        path,
        settings(" "),
        Arc::new(Scripted::default()),
        Arc::new(NoPage),
    );
    assert_eq!(again.kept(10), std::slice::from_ref(&id));
    assert_eq!(again.restore(id.clone()), Ok(true));
    assert_eq!(again.mission(id).unwrap().title, mission.title);
}

#[test]
fn a_blank_driving_model_is_the_default_that_the_persons_key_can_run() {
    let driving = |provider, server: Option<&str>, model: &str| {
        let phone = Phone {
            settings: Mutex::new(MobileAgentSettings {
                provider,
                server: server.map(str::to_owned),
                driving_model: model.into(),
                ..settings("key")
            }),
            page: Arc::new(Scripted::default()),
            app: Arc::new(NoPage),
            runs: PathBuf::new(),
        };
        phone.job("Read it.", Chat::default()).unwrap().options.models.driving
    };
    use MobileKeyProvider::{OpenAi, OpenRouter};
    assert_eq!(driving(OpenRouter, None, " "), browser_core::DEFAULT_AGENT_MODEL);
    assert_eq!(driving(OpenAi, None, ""), browser_core::OPENAI_AGENT_MODEL);
    assert_eq!(driving(OpenAi, None, "openai/gpt-x"), "openai/gpt-x");
    assert_eq!(driving(OpenAi, Some("http://127.0.0.1:8080/v1"), ""), browser_core::DEFAULT_AGENT_MODEL);
}

#[test]
fn the_web_view_is_asked_as_the_harness_asks_a_page() {
    let page = Arc::new(Scripted::default());
    let app = Arc::new(Previewed::default());
    let host = PhoneHost {
        page: page.clone(),
        app: app.clone(),
        mission: "m1".into(),
        pace: Pace::default(),
        teller: Teller::new(|_| {}),
    };
    let mut browser = host.browser(false, false);
    let look = browser.observe(false).unwrap();
    assert_eq!((look.url.as_str(), look.title.as_str()), (URL, "Hours"));
    assert!(look.screenshot.starts_with("data:image/jpeg;base64,"));
    // The look's picture is the mission's preview, as its JPEG bytes: the web view was asked nothing more for it.
    let previews = app.0.lock().unwrap().clone();
    assert_eq!(previews.len(), 1);
    assert_eq!(previews[0].0, "m1");
    assert!(previews[0].1.starts_with(&[0xFF, 0xD8]));
    assert!(look.shell.is_some_and(|shell| shell.can_go_back));
    assert_eq!(
        page.asked(),
        [
            "frame Run",
            // Whether the page is at rest.
            "script Run input",
            "script Run snapshot",
            "picture Run",
            "script Run measure",
            "script Run cursor"
        ]
    );
    // A web view has no real input: a key is pressed by the page script's events.
    let results = browser
        .act(&[Action::new(
            "k",
            Kind::Key {
                keys: "Enter".into(),
            },
        )])
        .unwrap();
    assert!(results[0].ok, "{}", results[0].error);
    assert!(page.asked().contains(&"script Run input".to_owned()));
    // Going to a page is the web view's.
    browser
        .act(&[Action::new(
            "n",
            Kind::Navigate {
                url: "https://example.org/next".into(),
            },
        )])
        .unwrap();
    assert!(
        page.asked()
            .contains(&"navigate Load { url: \"https://example.org/next\" }".to_owned())
    );
}

#[test]
fn a_script_call_returns_its_value_as_json_text_or_nothing() {
    let body = script_body("target", &json!([3, true]));
    assert!(body.contains("(\"target\", [3,true])"), "{body}");
    assert!(body.ends_with("return value === undefined ? undefined : JSON.stringify(value);"));
    assert!(body.starts_with("const value = await ("));
}

#[test]
fn the_files_of_a_mission_are_told_by_their_names() {
    let file = |name: &str, note: &str| MadeFile {
        name: name.into(),
        note: note.into(),
        ..MadeFile::default()
    };
    let mut host = MissionHost::new(None);
    let id = host.open();
    let given = vec![file("cv.pdf", ""), file("photo.png", "")];
    host.record(
        &id,
        Change::Given {
            files: given,
            alone: false,
        },
    );
    host.record(
        &id,
        Change::Begun {
            goal: "Write the letter".into(),
        },
    );
    let made = file("letter.docx", "The letter");
    host.record(&id, Change::File { file: made });
    let drawn = view::mission(&id, host.snapshot(&id).unwrap());
    let note = |text: &str, detail: &str| MobileLine::Note {
        text: text.into(),
        detail: detail.into(),
    };
    let asked = MobileLine::Person {
        text: "Write the letter".into(),
    };
    assert_eq!(
        drawn.lines,
        [
            note("cv.pdf, photo.png", ""),
            asked,
            note("letter.docx", "The letter")
        ]
    );
}

#[test]
fn a_mission_is_drawn_with_its_lines_its_questions_and_its_end() {
    let mut host = MissionHost::new(None);
    let id = host.open();
    host.record(
        &id,
        Change::Begun {
            goal: "Book a table".into(),
        },
    );
    host.record(
        &id,
        Change::Step {
            text: "Opening the page".into(),
        },
    );
    host.record(
        &id,
        Change::Asked {
            question: Question {
                id: "q1".into(),
                text: "Which time?".into(),
                options: vec![
                    Choice {
                        label: "7 pm".into(),
                        detail: "The table by the window".into(),
                        recommended: true,
                    },
                    Choice::new("8 pm"),
                ],
                why: "7 pm has the window table.".into(),
                ..Question::default()
            },
        },
    );
    host.record(
        &id,
        Change::Finished {
            answered: true,
            text: "Booked for 7 pm.".into(),
            sources: vec![Source {
                label: "Restaurant".into(),
                url: "https://example.org/".into(),
            }],
        },
    );
    let drawn = view::mission(&id, host.snapshot(&id).unwrap());
    assert_eq!(drawn.title, "Book a table");
    assert_eq!(drawn.run, MobileRunState::Idle);
    assert!(drawn.lines.contains(&MobileLine::Step {
        text: "Opening the page".into()
    }));
    let ask = &drawn.asks[0];
    assert_eq!(
        (
            ask.id.clone(),
            ask.text.as_str(),
            ask.options.clone(),
            &ask.kind
        ),
        (
            MobileAskId {
                leg: 1,
                id: "q1".into()
            },
            "Which time?",
            vec![
                MobileChoice {
                    label: "7 pm".into(),
                    detail: "The table by the window".into(),
                    recommended: true
                },
                MobileChoice {
                    label: "8 pm".into(),
                    detail: String::new(),
                    recommended: false
                },
            ],
            &MobileAskKind::Reply
        )
    );
    assert_eq!(ask.why, "7 pm has the window table.");
    assert!(drawn.lines.contains(&MobileLine::Ask {
        ask: ask.id.clone()
    }));
    assert_eq!(
        drawn.ended,
        Some(MobileEnding {
            how: MobileHow::Done,
            text: "Booked for 7 pm.".into()
        })
    );
}

#[test]
fn a_skills_function_and_a_session_request_go_to_a_page_of_their_site() {
    use sid_harness::browse::{Page, SessionFetch, SitePage};
    let web_view = Arc::new(Scripted::default());
    let page = super::page::ForeignPage(web_view.clone());
    let call = SitePage { origin: "https://app.slack.com".into(), path: "/robots.txt".into(), function: "async (a) => a.n + 1".into(), argument: json!({"n": 1}), timeout_ms: 5_000 };
    assert_eq!(page.site_page(call).unwrap(), json!(2));
    let request = SessionFetch { url: "https://www.example.com/api/items".into(), method: "GET".into(), ..SessionFetch::default() };
    let answer = page.session_fetch(request).unwrap();
    assert_eq!((answer["status"].clone(), answer["text"].clone()), (json!(200), json!("{\"items\":[1]}")));
    assert_eq!(web_view.asked(), ["site https://app.slack.com/robots.txt", "site https://www.example.com/robots.txt"]);
    let refused = page.session_fetch(SessionFetch { url: "http://www.example.com/".into(), method: "GET".into(), ..SessionFetch::default() });
    assert!(refused.unwrap_err().message.contains("not an https address"));
}
