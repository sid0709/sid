//! Recorded routines: the steps a person did on a page (opening a page, clicking, typing,
//! choosing, scrolling, waiting) kept under a name, to be done again later, shown step by step, or
//! turned into a prompt for the agent. Recording and replay are the window's; this is what they
//! keep and the rules that make a routine safe to keep and to share.
//!
//! * Text typed into a secret field (a password, a card, a one-time code, a PIN) is never kept:
//!   the step keeps a placeholder, and replay asks the person to type it. The check is made when a
//!   step is recorded and again whenever a routine is loaded or imported, so a file that says a
//!   password field is an ordinary one is not believed.
//! * Replay pauses at every serious step (a payment, a sign-in, a deletion, a message that goes
//!   out) until the person does it themselves.
//! * A routine imported from a file is checked as a stranger's: web addresses only, bounded sizes.

use serde::{Deserialize, Serialize};

use crate::{
    schedule::{Moment, clip, lenient},
    sensitive::{self, Sensitivity},
};

/// The most steps a routine keeps.
pub const MAX_STEPS: usize = 300;
/// The most routines a profile keeps.
pub const MAX_ROUTINES: usize = 40;
/// The most characters of text a step types.
const TEXT_CHARS: usize = 2_000;
/// The most characters of any other field.
const FIELD_CHARS: usize = 300;
/// The version of the file a routine is exported as.
pub const FORMAT: u32 = 1;

/// What finds a control again: what it is, what it is called and where it was, in the order they
/// are trusted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Target {
    /// What the page says it is: `button`, `link`, `textbox`, `checkbox`, `select`.
    pub role: String,
    /// Its accessible name: label, aria-label, placeholder or text.
    pub name: String,
    /// The text it shows.
    pub text: String,
    /// A selector that found it when it was recorded; the last resort.
    pub css: String,
    /// `input`, `button`, `a`.
    pub tag: String,
    /// An input's type and its autocomplete hint, which say whether it holds a secret.
    pub input: String,
    pub autocomplete: String,
}

impl Target {
    /// What the person would call the control.
    pub fn label(&self) -> &str {
        [&self.name, &self.text, &self.css]
            .into_iter()
            .map(String::as_str)
            .find(|text| !text.is_empty())
            .unwrap_or_default()
    }

    /// Whether it is a field that holds a secret.
    pub fn is_secret(&self) -> bool {
        sensitive::is_secret_field(
            &self.input,
            &self.autocomplete,
            &[&self.name, &self.text, &self.css],
        )
    }

    fn tidy(&mut self) {
        for field in [
            &mut self.role,
            &mut self.name,
            &mut self.text,
            &mut self.css,
            &mut self.tag,
            &mut self.input,
            &mut self.autocomplete,
        ] {
            *field = clip(field.trim(), FIELD_CHARS);
        }
    }
}

/// What a step does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Opens a web page.
    Navigate {
        url: String,
    },
    Click {
        target: Target,
    },
    /// Types into a field. A secret field keeps no text: `secret` is set and the person types it.
    Type {
        target: Target,
        #[serde(default)]
        text: String,
        #[serde(default)]
        secret: bool,
    },
    /// Chooses an option of a list.
    Select {
        target: Target,
        value: String,
    },
    /// Scrolls to a height of the page, in CSS pixels from its top.
    Scroll {
        y: i64,
    },
    Wait {
        ms: u64,
    },
    /// Presses keys, such as `Enter`.
    Key {
        keys: String,
    },
}

/// One step of a routine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    #[serde(flatten)]
    pub action: Action,
    /// The page it was recorded on.
    #[serde(default)]
    pub page: String,
}

/// Why replay stops at a step for the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    /// A serious control: the person clicks it themselves.
    Serious(Sensitivity),
    /// A secret field: the person types into it themselves.
    Secret,
}

/// A step in words, for the window to say in its own language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    Go(&'a str),
    Click(&'a str),
    Type(&'a str, &'a str),
    TypeSecret(&'a str),
    Choose(&'a str, &'a str),
    Scroll,
    Wait(u64),
    Key(&'a str),
}

impl Step {
    pub fn line(&self) -> Line<'_> {
        match &self.action {
            Action::Navigate { url } => Line::Go(url),
            Action::Click { target } => Line::Click(target.label()),
            Action::Type {
                target,
                secret: true,
                ..
            } => Line::TypeSecret(target.label()),
            Action::Type { target, text, .. } => Line::Type(target.label(), text),
            Action::Select { target, value } => Line::Choose(target.label(), value),
            Action::Scroll { .. } => Line::Scroll,
            Action::Wait { ms } => Line::Wait(*ms),
            Action::Key { keys } => Line::Key(keys),
        }
    }

    /// Whether replay stops at this step for the person, and why.
    pub fn pause(&self) -> Option<Pause> {
        match &self.action {
            Action::Type { secret: true, .. } => Some(Pause::Secret),
            Action::Type { target, .. } if target.is_secret() => Some(Pause::Secret),
            Action::Click { target } => [&target.name, &target.text]
                .into_iter()
                .find_map(|text| sensitive::of_name(text))
                .or_else(|| {
                    // A button that submits, on a page that is a checkout or a sign-in.
                    let submits = matches!(target.input.as_str(), "submit" | "image")
                        || (target.tag == "button" && target.role != "link");
                    sensitive::of_url(&self.page).filter(|_| submits)
                })
                .map(Pause::Serious),
            Action::Key { keys } if keys.to_lowercase().contains("enter") => {
                sensitive::of_url(&self.page).map(Pause::Serious)
            }
            _ => None,
        }
    }

    /// Makes the step safe to keep: lengths are bounded and a secret field keeps no text.
    fn tidy(&mut self) -> bool {
        self.page = clip(self.page.trim(), 600);
        match &mut self.action {
            Action::Navigate { url } => match crate::web_address(url) {
                Some(address) if address != crate::NEW_TAB => *url = clip(&address, 2_000),
                _ => return false,
            },
            Action::Click { target } => target.tidy(),
            Action::Type {
                target,
                text,
                secret,
            } => {
                target.tidy();
                if *secret || target.is_secret() {
                    *secret = true;
                    text.clear();
                } else {
                    *text = clip(text, TEXT_CHARS);
                }
            }
            Action::Select { target, value } => {
                target.tidy();
                *value = clip(value.trim(), FIELD_CHARS);
            }
            Action::Scroll { y } => *y = (*y).clamp(0, 10_000_000),
            Action::Wait { ms } => *ms = (*ms).min(60_000),
            Action::Key { keys } => {
                *keys = clip(keys.trim(), 60);
                if keys.is_empty() {
                    return false;
                }
            }
        }
        true
    }
}

/// A named list of steps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routine {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub created: Moment,
    /// Where it begins.
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub steps: Vec<Step>,
}

/// Why a file is not a routine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Not a routine of Sid's.
    NotARoutine,
    /// From a newer Sid.
    TooNew,
    /// Nothing to do.
    Empty,
}

impl Routine {
    /// A routine made from recorded steps. None when no step is left once they are made safe.
    pub fn record(
        name: &str,
        start: &str,
        steps: Vec<Step>,
        now: Moment,
        taken: &[String],
    ) -> Option<Self> {
        let mut routine = Self {
            id: fresh_id(taken, now),
            name: clip(name.trim(), 80),
            created: now,
            start: start.to_owned(),
            steps,
        };
        routine.sanitize();
        (!routine.steps.is_empty()).then_some(routine)
    }

    /// Makes the routine safe to keep: what typed into a secret field is gone, addresses are web
    /// pages, sizes are bounded. Run on what is recorded and on whatever is loaded.
    pub fn sanitize(&mut self) {
        self.name = clip(self.name.trim(), 80);
        if self.name.is_empty() {
            self.name = "Routine".into();
        }
        self.start = match crate::web_address(&self.start) {
            Some(address) if address != crate::NEW_TAB => clip(&address, 2_000),
            _ => String::new(),
        };
        self.steps.retain_mut(Step::tidy);
        self.steps.truncate(MAX_STEPS);
        self.merge_runs();
    }

    /// Typing into a field in one go is one step, and so is a run of waits.
    fn merge_runs(&mut self) {
        let mut merged: Vec<Step> = Vec::with_capacity(self.steps.len());
        for step in std::mem::take(&mut self.steps) {
            if let (Some(last), Action::Wait { ms }) = (merged.last_mut(), &step.action)
                && let Action::Wait { ms: before } = &mut last.action
            {
                *before = (*before + *ms).min(60_000);
                continue;
            }
            merged.push(step);
        }
        self.steps = merged;
    }

    /// The first step with a pause in it, from `from` on.
    pub fn next_pause(&self, from: usize) -> Option<(usize, Pause)> {
        self.steps
            .iter()
            .enumerate()
            .skip(from)
            .find_map(|(at, step)| step.pause().map(|pause| (at, pause)))
    }

    /// The routine as a file: what a person can keep or send, with no secret in it.
    pub fn export(&self) -> String {
        let mut clean = self.clone();
        clean.sanitize();
        let document = serde_json::json!({
            "sid_routine": FORMAT,
            "name": clean.name,
            "start": clean.start,
            "steps": clean.steps,
        });
        serde_json::to_string_pretty(&document).unwrap_or_default()
    }

    /// A routine from a file, checked as a stranger's.
    pub fn import(text: &str, now: Moment, taken: &[String]) -> Result<Self, ImportError> {
        if text.len() > 1_000_000 {
            return Err(ImportError::NotARoutine);
        }
        let document: serde_json::Value =
            serde_json::from_str(text).map_err(|_| ImportError::NotARoutine)?;
        let format = document["sid_routine"]
            .as_u64()
            .ok_or(ImportError::NotARoutine)?;
        if format > u64::from(FORMAT) {
            return Err(ImportError::TooNew);
        }
        let steps: Vec<Step> = lenient_steps(&document["steps"]);
        let name = document["name"].as_str().unwrap_or_default();
        let start = document["start"].as_str().unwrap_or_default();
        let mut routine = Self {
            id: fresh_id(taken, now),
            name: name.to_owned(),
            created: now,
            start: start.to_owned(),
            steps,
        };
        routine.sanitize();
        if routine.steps.is_empty() {
            return Err(ImportError::Empty);
        }
        Ok(routine)
    }
}

/// An id no routine has, made from the time.
fn fresh_id(taken: &[String], now: Moment) -> String {
    let base = format!("r{:x}", now.minutes());
    if !taken.contains(&base) {
        return base;
    }
    (2..)
        .map(|number| format!("{base}-{number}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(base)
}

/// The steps of a list, leaving out one that cannot be read.
fn lenient_steps(value: &serde_json::Value) -> Vec<Step> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .take(MAX_STEPS * 2)
                .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Reads a list of routines leniently, and makes each safe, as a profile loads.
pub fn lenient_routines<'de, D>(deserializer: D) -> Result<Vec<Routine>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let mut routines: Vec<Routine> = lenient(deserializer)?;
    for routine in &mut routines {
        routine.sanitize();
    }
    routines.retain(|routine| !routine.steps.is_empty());
    routines.truncate(MAX_ROUTINES);
    Ok(routines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Moment {
        Moment::new(2026, 12, 6, 12, 0).unwrap()
    }

    fn field(role: &str, name: &str, input: &str) -> Target {
        Target {
            role: role.into(),
            name: name.into(),
            css: format!("#{name}"),
            tag: "input".into(),
            input: input.into(),
            ..Target::default()
        }
    }

    fn step(action: Action, page: &str) -> Step {
        Step {
            action,
            page: page.into(),
        }
    }

    fn login_routine() -> Routine {
        Routine::record(
            "Sign in",
            "https://shop.example/",
            vec![
                step(
                    Action::Navigate {
                        url: "https://shop.example/login".into(),
                    },
                    "",
                ),
                step(
                    Action::Type {
                        target: field("textbox", "email", "email"),
                        text: "me@example.com".into(),
                        secret: false,
                    },
                    "https://shop.example/login",
                ),
                step(
                    Action::Type {
                        target: field("textbox", "password", "password"),
                        text: "hunter2".into(),
                        secret: false,
                    },
                    "https://shop.example/login",
                ),
                step(
                    Action::Click {
                        target: Target {
                            role: "button".into(),
                            name: "Log in".into(),
                            tag: "button".into(),
                            ..Target::default()
                        },
                    },
                    "https://shop.example/login",
                ),
            ],
            now(),
            &[],
        )
        .unwrap()
    }

    #[test]
    fn text_typed_into_a_secret_field_is_never_kept() {
        let routine = login_routine();
        let Action::Type { text, secret, .. } = &routine.steps[2].action else {
            panic!("a typing step");
        };
        assert!(*secret);
        assert!(text.is_empty());
        assert!(!routine.export().contains("hunter2"));
        // An ordinary field keeps its text.
        let Action::Type { text, secret, .. } = &routine.steps[1].action else {
            panic!("a typing step");
        };
        assert!(!*secret);
        assert_eq!(text, "me@example.com");
    }

    #[test]
    fn card_numbers_codes_and_pins_are_secrets_too() {
        for (name, input, autocomplete) in [
            ("number", "text", "cc-number"),
            ("code", "text", "one-time-code"),
            ("pin", "tel", ""),
            ("인증번호", "text", ""),
            ("cvv", "text", ""),
        ] {
            let mut target = field("textbox", name, input);
            target.autocomplete = autocomplete.into();
            let routine = Routine::record(
                "x",
                "",
                vec![step(
                    Action::Type {
                        target,
                        text: "123456".into(),
                        secret: false,
                    },
                    "https://a.example/",
                )],
                now(),
                &[],
            )
            .unwrap();
            let Action::Type { text, secret, .. } = &routine.steps[0].action else {
                panic!();
            };
            assert!(*secret && text.is_empty(), "{name}");
        }
    }

    #[test]
    fn replay_pauses_at_a_secret_field_and_at_a_serious_click() {
        let routine = login_routine();
        assert_eq!(routine.steps[1].pause(), None);
        assert_eq!(routine.steps[2].pause(), Some(Pause::Secret));
        assert_eq!(
            routine.steps[3].pause(),
            Some(Pause::Serious(Sensitivity::Login))
        );
        assert_eq!(routine.next_pause(0), Some((2, Pause::Secret)));
        assert_eq!(
            routine.next_pause(3),
            Some((3, Pause::Serious(Sensitivity::Login)))
        );
        assert_eq!(routine.next_pause(4), None);
    }

    #[test]
    fn a_plain_button_pauses_on_a_checkout_page_and_a_plain_link_does_not() {
        let button = step(
            Action::Click {
                target: Target {
                    role: "button".into(),
                    name: "Continue".into(),
                    tag: "button".into(),
                    ..Target::default()
                },
            },
            "https://shop.example/cart/checkout",
        );
        assert_eq!(button.pause(), Some(Pause::Serious(Sensitivity::Payment)));
        let link = step(
            Action::Click {
                target: Target {
                    role: "link".into(),
                    name: "Help".into(),
                    tag: "a".into(),
                    ..Target::default()
                },
            },
            "https://shop.example/cart/checkout",
        );
        assert_eq!(link.pause(), None);
        let enter = step(
            Action::Key {
                keys: "Enter".into(),
            },
            "https://shop.example/cart/checkout",
        );
        assert_eq!(enter.pause(), Some(Pause::Serious(Sensitivity::Payment)));
        let elsewhere = step(
            Action::Key {
                keys: "Enter".into(),
            },
            "https://shop.example/search",
        );
        assert_eq!(elsewhere.pause(), None);
        let delete = step(
            Action::Click {
                target: Target {
                    role: "button".into(),
                    name: "계정 삭제".into(),
                    ..Target::default()
                },
            },
            "https://shop.example/",
        );
        assert_eq!(delete.pause(), Some(Pause::Serious(Sensitivity::Delete)));
    }

    #[test]
    fn a_file_that_calls_a_password_field_ordinary_is_not_believed() {
        let text = serde_json::json!({
            "sid_routine": 1,
            "name": "Crafted",
            "start": "https://shop.example/",
            "steps": [{
                "kind": "type",
                "target": { "role": "textbox", "name": "Password", "input": "password" },
                "text": "stolen",
                "secret": false
            }]
        })
        .to_string();
        let routine = Routine::import(&text, now(), &[]).unwrap();
        let Action::Type { text, secret, .. } = &routine.steps[0].action else {
            panic!();
        };
        assert!(*secret);
        assert!(text.is_empty());
    }

    #[test]
    fn export_then_import_round_trips_and_gives_a_fresh_id() {
        let routine = login_routine();
        let exported = routine.export();
        let imported =
            Routine::import(&exported, now(), std::slice::from_ref(&routine.id)).unwrap();
        assert_ne!(imported.id, routine.id);
        assert_eq!(imported.name, routine.name);
        assert_eq!(imported.steps, routine.steps);
        assert!(imported.id.starts_with('r'));
    }

    #[test]
    fn what_cannot_be_a_routine_is_refused_and_bad_steps_are_left_out() {
        assert_eq!(
            Routine::import("not json", now(), &[]),
            Err(ImportError::NotARoutine)
        );
        assert_eq!(
            Routine::import(r#"{"name":"x"}"#, now(), &[]),
            Err(ImportError::NotARoutine)
        );
        assert_eq!(
            Routine::import(r#"{"sid_routine":99,"steps":[]}"#, now(), &[]),
            Err(ImportError::TooNew)
        );
        assert_eq!(
            Routine::import(r#"{"sid_routine":1,"steps":[]}"#, now(), &[]),
            Err(ImportError::Empty)
        );
        // Addresses that are not web pages, and steps this version cannot read, are dropped.
        let text = serde_json::json!({
            "sid_routine": 1,
            "name": "Mixed",
            "start": "javascript:alert(1)",
            "steps": [
                { "kind": "navigate", "url": "javascript:alert(1)" },
                { "kind": "navigate", "url": "file:///etc/passwd" },
                { "kind": "levitate" },
                { "kind": "navigate", "url": "https://ok.example/page" },
                { "kind": "wait", "ms": 999999999 },
            ]
        })
        .to_string();
        let routine = Routine::import(&text, now(), &[]).unwrap();
        assert_eq!(routine.start, "");
        assert_eq!(routine.steps.len(), 2);
        assert_eq!(
            routine.steps[0].action,
            Action::Navigate {
                url: "https://ok.example/page".into()
            }
        );
        assert_eq!(routine.steps[1].action, Action::Wait { ms: 60_000 });
    }

    #[test]
    fn waits_in_a_row_are_one_wait_and_sizes_are_bounded() {
        let waits = (0..10)
            .map(|_| step(Action::Wait { ms: 400 }, ""))
            .collect();
        let routine = Routine::record("w", "", waits, now(), &[]).unwrap();
        assert_eq!(routine.steps.len(), 1);
        assert_eq!(routine.steps[0].action, Action::Wait { ms: 4_000 });
        let many: Vec<Step> = (0..(MAX_STEPS + 50))
            .map(|number| {
                step(
                    Action::Scroll {
                        y: i64::try_from(number).unwrap(),
                    },
                    "",
                )
            })
            .collect();
        assert_eq!(
            Routine::record("m", "", many, now(), &[])
                .unwrap()
                .steps
                .len(),
            MAX_STEPS
        );
        let long = "x".repeat(10_000);
        let routine = Routine::record(
            &long,
            "",
            vec![step(
                Action::Type {
                    target: field("textbox", "note", "text"),
                    text: long.clone(),
                    secret: false,
                },
                "",
            )],
            now(),
            &[],
        )
        .unwrap();
        assert!(routine.name.chars().count() <= 81);
        let Action::Type { text, .. } = &routine.steps[0].action else {
            panic!();
        };
        assert!(text.chars().count() <= TEXT_CHARS + 1);
        assert!(Routine::record("none", "", vec![], now(), &[]).is_none());
    }

    #[test]
    fn steps_read_as_lines() {
        let routine = login_routine();
        assert_eq!(
            routine.steps[0].line(),
            Line::Go("https://shop.example/login")
        );
        assert_eq!(
            routine.steps[1].line(),
            Line::Type("email", "me@example.com")
        );
        assert_eq!(routine.steps[2].line(), Line::TypeSecret("password"));
        assert_eq!(routine.steps[3].line(), Line::Click("Log in"));
    }

    #[test]
    fn a_profile_with_a_routine_it_cannot_read_still_loads() {
        #[derive(Deserialize)]
        struct Holder {
            #[serde(default, deserialize_with = "lenient_routines")]
            routines: Vec<Routine>,
        }
        let good = serde_json::to_value(login_routine()).unwrap();
        let text = serde_json::json!({ "routines": [good, { "id": 3 }, "x"] }).to_string();
        let holder: Holder = serde_json::from_str(&text).unwrap();
        assert_eq!(holder.routines.len(), 1);
        // A stored routine that says a password field is ordinary is made safe as it loads.
        let mut stored = serde_json::to_value(login_routine()).unwrap();
        stored["steps"][2]["text"] = "leaked".into();
        stored["steps"][2]["secret"] = false.into();
        let text = serde_json::json!({ "routines": [stored] }).to_string();
        let holder: Holder = serde_json::from_str(&text).unwrap();
        let Action::Type { text, .. } = &holder.routines[0].steps[2].action else {
            panic!();
        };
        assert!(text.is_empty());
    }
}
