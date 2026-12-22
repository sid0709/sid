//! The gate of a run that nobody is watching (a scheduled task). Before the browser carries out an
//! action it asks the policy in `browser-core` (`browser_core::judge`): reading and plain links run,
//! addresses outside the task's sites are refused, and anything that could change a page waits for
//! the owner. The wait is a request on a channel of its own that the window hosting the run
//! answers; the run's own events are left as they are.

use std::{
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use browser_core::{Ask, Step, Verdict, web_address};
use serde_json::Value;
use sid_harness::{
    action::{Action, Commit, Kind},
    browse::Judge,
};

use super::cef_page::CefPage;

/// How long an action waits for the owner before the run ends: a forgotten question does not keep a
/// page open for ever.
const APPROVAL_WAIT: Duration = Duration::from_secs(60 * 60);

/// What an unattended run's browser is held to.
#[derive(Clone)]
pub(crate) struct Gate {
    /// The sites the task may use.
    pub sites: Vec<String>,
    /// Where an action that needs the owner's yes is sent.
    pub asks: Sender<Request>,
    pub paused: Arc<AtomicBool>,
}

/// An action that waits for the owner.
pub(crate) struct Request {
    pub ask: Ask,
    /// What it would do, in a few words; never a secret.
    pub detail: String,
    /// The page it would do it on.
    pub page: String,
    /// The owner's answer: true to run this one action, false to refuse it.
    pub reply: Sender<bool>,
}

/// What the owner's answer was.
enum Decision {
    Allow,
    Skip,
}

/// A scheduled task's gate as the run's browser asks it (`sid_harness::browse::Judge`): the policy
/// in `browser-core`, and the owner's answer on the window's channel. It asks the run's tab for the
/// frame it approved itself (`window`).
pub(super) struct Gated {
    gate: Gate,
    /// The run's tab as the window answers for it, at the run's pace.
    window: CefPage,
}

impl Gated {
    pub(super) fn new(gate: Gate, window: CefPage) -> Self {
        Self { gate, window }
    }

    /// Sends the owner a request and waits for the answer, looking for a stop meanwhile.
    fn ask_owner(
        &self,
        gate: &Gate,
        ask: Ask,
        detail: String,
        page: String,
    ) -> Result<Decision, String> {
        let (reply, answer) = mpsc::channel();
        gate.asks
            .send(Request {
                ask,
                detail,
                page,
                reply,
            })
            .map_err(|_| "The browser window closed.".to_owned())?;
        let mut deadline = Instant::now() + APPROVAL_WAIT;
        loop {
            deadline += self.window.pace().wait_for_unpause()?;
            match answer.recv_timeout(Duration::from_millis(100)) {
                Ok(true) => return Ok(Decision::Allow),
                Ok(false) => return Ok(Decision::Skip),
                Err(RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                Err(RecvTimeoutError::Timeout) => {
                    return Err("Nobody answered the question in time, so the task ended.".into());
                }
                Err(RecvTimeoutError::Disconnected) => return Err("Stopped.".into()),
            }
        }
    }
}

impl Judge for Gated {
    /// Whether the run may carry out `action`. `Ok(None)`: it may. `Ok(Some(error))`: it may not,
    /// and the model is told `error`. `Err`: the run is over (stopped, or nobody answered).
    fn judge(
        &self,
        action: &Action,
        page: &str,
        document: Option<&(String, String)>,
    ) -> Result<Option<String>, String> {
        let gate = &self.gate;
        let Some(verdict) = judge_action(action, page, &gate.sites) else {
            return Ok(None);
        };
        match verdict {
            Verdict::Allow => Ok(None),
            Verdict::Refuse(why) => Ok(Some(why.message().to_owned())),
            Verdict::Ask(ask) => {
                match self.ask_owner(gate, ask, describe(action), page.to_owned())? {
                    Decision::Allow => {
                        // The URL can stay the same through a reload. Approve the observed
                        // document, and check its browser-owned loader before using its controls.
                        self.window.pace().check()?;
                        let current = self
                            .window
                            .frame_tree()
                            .is_ok_and(|frame| approved_document_is_current(&frame, document));
                        Ok((!current).then(|| {
                            crate::locale::t("The page changed while Sid was waiting for approval.")
                                .to_owned()
                        }))
                    }
                    Decision::Skip => Ok(Some(
                        "not run: the owner did not allow this action in the scheduled task".into(),
                    )),
                }
            }
        }
    }
}

fn approved_document_is_current(frame: &Value, observed: Option<&(String, String)>) -> bool {
    let main = &frame["frameTree"]["frame"];
    let fragment = main["urlFragment"].as_str().unwrap_or_default();
    observed.is_some_and(|(loader, address)| {
        !loader.is_empty()
            && main["loaderId"].as_str() == Some(loader)
            && main["url"]
                .as_str()
                .and_then(|url| address.strip_prefix(url))
                == Some(fragment)
    })
}

/// What the policy says of an action on the page at `page`. An address is read the way the browser
/// reads it (`web_address`: a scheme, a host, no user name), so that what is checked is what is
/// opened; one the browser would not open is no web page. None for the kinds the browser itself
/// refuses.
fn judge_action(action: &Action, page: &str, sites: &[String]) -> Option<Verdict> {
    // A script that calls skills' functions reaches each site its skills declare, as opening it
    // would: every one is held to the task's sites, and the first that is not allowed decides.
    if let Kind::Eval { origin, skills, .. } = &action.kind
        && !skills.is_empty()
    {
        let mut reached: Vec<String> = sid_harness::skillset::sites(skills)
            .into_iter()
            .map(|site| site.replace("https://*.", "https://"))
            .collect();
        if !origin.is_empty() {
            reached.push(origin.clone());
        }
        let mut verdict = Verdict::Allow;
        for url in &reached {
            match browser_core::judge(Step::Navigate { url }, page, sites) {
                Verdict::Allow => {}
                Verdict::Refuse(why) => return Some(Verdict::Refuse(why)),
                ask @ Verdict::Ask(_) if matches!(verdict, Verdict::Allow) => verdict = ask,
                Verdict::Ask(_) => {}
            }
        }
        return Some(verdict);
    }
    let address = match &action.kind {
        Kind::Navigate { url } => match web_address(url) {
            Some(address) => Some(address),
            None => return Some(Verdict::Refuse(browser_core::Refusal::NotWeb)),
        },
        _ => None,
    };
    let step = step_of(action, address.as_deref())?;
    Some(browser_core::judge(step, page, sites))
}

/// An action as the policy sees it. None for the kinds the browser itself refuses.
fn step_of<'a>(action: &'a Action, address: Option<&'a str>) -> Option<Step<'a>> {
    let (role, name) = action
        .target
        .as_ref()
        .map_or(("", action.label.as_str()), |target| {
            (target.role.as_str(), target.name.as_str())
        });
    let commits = action.commits || action.commit != Commit::None;
    Some(match &action.kind {
        Kind::Wait { .. } => Step::Wait,
        Kind::Scroll { .. } => Step::Scroll,
        Kind::Hover { .. } => Step::Hover,
        Kind::Read => Step::Read,
        Kind::Back | Kind::Forward | Kind::Reload { .. } | Kind::Stop | Kind::Find { .. } => {
            Step::Read
        }
        // A picture of what the task may read already, kept among the files of its chat.
        Kind::Capture { .. } => Step::Read,
        // A script reaches its origin as opening it would, so it is held to the task's sites; its
        // requests that could change something wait for the person's leave (`Kind::Eval::write`).
        Kind::Eval { origin, .. } => Step::Navigate { url: origin },
        Kind::Navigate { url } => Step::Navigate {
            url: address.unwrap_or(url),
        },
        Kind::Search { .. } => Step::Search {
            url: "https://www.google.com/search",
        },
        Kind::Click { .. } => Step::Click {
            role,
            name,
            commits,
        },
        // A double click, a triple click and a right click are never a plain link follow.
        Kind::DoubleClick { .. } | Kind::TripleClick { .. } | Kind::RightClick { .. } => {
            Step::Click {
                role: "",
                name,
                commits,
            }
        }
        Kind::Drag { .. } => Step::Drag,
        Kind::Type { .. } => Step::Type,
        Kind::Key { .. } => Step::Key,
        Kind::Choose { .. } => Step::Choose,
        Kind::Upload { .. } => Step::Upload,
        _ => return None,
    })
}

/// The start of a text typed, for the owner to see.
fn brief(text: &str) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(80).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// What an action would do, for the owner: never the text of a secret, nor of a vault detail.
fn describe(action: &Action) -> String {
    let target = action.target.as_ref().map_or_else(
        || action.label.clone(),
        |target| {
            if target.name.is_empty() {
                target.role.clone()
            } else {
                format!("{} “{}”", target.role, target.name)
            }
        },
    );
    let text = match &action.kind {
        Kind::Type {
            secret: false,
            vault: None,
            text,
        } => format!("“{}”", brief(text)),
        Kind::Type { .. } => "•••".to_owned(),
        Kind::Key { keys } => keys.clone(),
        Kind::Choose { option, .. } => format!("“{option}”"),
        Kind::Upload { resource, .. } => resource.clone(),
        _ => String::new(),
    };
    [target, text]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use browser_core::{Ask, Refusal, Sensitivity};
    use sid_harness::action::{Commit, Target};

    use super::*;

    #[test]
    fn approval_is_for_one_document_even_after_a_same_address_reload() {
        let address = "https://example.org/form";
        let observed = ("first-loader".into(), address.into());
        let frame = |loader: &str, url: &str| serde_json::json!({"frameTree": {"frame": {"loaderId": loader, "url": url}}});
        assert!(approved_document_is_current(
            &frame("first-loader", address),
            Some(&observed)
        ));
        assert!(!approved_document_is_current(
            &frame("second-loader", address),
            Some(&observed)
        ));
        assert!(!approved_document_is_current(
            &frame("first-loader", "https://example.org/other"),
            Some(&observed)
        ));
        assert!(!approved_document_is_current(
            &frame("first-loader", address),
            None
        ));
    }

    #[test]
    fn approval_checks_the_fragment_reported_separately_by_chromium() {
        let observed = ("loader".into(), "https://example.org/form#start".into());
        let mut frame = serde_json::json!({"frameTree": {"frame": {
            "loaderId": "loader", "url": "https://example.org/form", "urlFragment": "#start"
        }}});
        assert!(approved_document_is_current(&frame, Some(&observed)));
        frame["frameTree"]["frame"]["urlFragment"] = serde_json::json!("#confirm");
        assert!(!approved_document_is_current(&frame, Some(&observed)));
        frame["frameTree"]["frame"]["urlFragment"] = Value::Null;
        assert!(!approved_document_is_current(&frame, Some(&observed)));
    }

    fn click(role: &str, name: &str) -> Action {
        let mut action = Action::new(
            "s1a1",
            Kind::Click {
                x: 1.,
                y: 1.,
                modifiers: String::new(),
            },
        );
        action.target = Some(Target {
            id: 4,
            role: role.into(),
            name: name.into(),
            ..Target::default()
        });
        action
    }

    fn verdict(action: &Action, page: &str, sites: &[&str]) -> Verdict {
        let sites: Vec<String> = sites.iter().map(|site| (*site).to_owned()).collect();
        judge_action(action, page, &sites).unwrap()
    }

    #[test]
    fn a_link_the_model_did_not_flag_runs_and_a_button_waits() {
        assert_eq!(
            verdict(
                &click("link", "Seoul"),
                "https://w.example/",
                &["w.example"]
            ),
            Verdict::Allow
        );
        assert_eq!(
            verdict(
                &click("button", "More"),
                "https://w.example/",
                &["w.example"]
            ),
            Verdict::Ask(Ask::Click)
        );
        let mut flagged = click("link", "Continue");
        flagged.commits = true;
        assert_eq!(
            verdict(&flagged, "https://w.example/", &["w.example"]),
            Verdict::Ask(Ask::Committing)
        );
        let mut paying = click("link", "Next");
        paying.commit = Commit::Pay;
        assert_eq!(
            verdict(&paying, "https://w.example/", &["w.example"]),
            Verdict::Ask(Ask::Committing)
        );
        assert_eq!(
            verdict(
                &click("link", "회원 탈퇴"),
                "https://w.example/",
                &["w.example"]
            ),
            Verdict::Ask(Ask::Serious(Sensitivity::Delete))
        );
    }

    #[test]
    fn a_script_of_skills_is_held_to_every_site_its_skills_reach() {
        let eval = |skills: &[&str], origin: &str| {
            Action::new(
                "a",
                Kind::Eval {
                    origin: origin.into(),
                    source: "return 1;".into(),
                    write: false,
                    skills: skills.iter().map(|name| (*name).to_owned()).collect(),
                    allowed: Vec::new(),
                },
            )
        };
        assert_eq!(verdict(&eval(&["gmail"], ""), "", &["mail.google.com"]), Verdict::Allow);
        assert_eq!(
            verdict(&eval(&["gmail", "google-accounts"], ""), "", &["google.com"]),
            Verdict::Allow,
            "a site's subdomains are the site's"
        );
        assert!(matches!(
            verdict(&eval(&["gmail", "slack"], ""), "", &["mail.google.com"]),
            Verdict::Refuse(Refusal::OutsideSites)
        ));
        assert!(matches!(
            verdict(&eval(&["gmail"], "https://evil.example"), "", &["mail.google.com"]),
            Verdict::Refuse(Refusal::OutsideSites)
        ));
    }

    #[test]
    fn an_address_is_read_as_the_browser_reads_it_before_it_is_checked() {
        let go = |url: &str| Action::new("a", Kind::Navigate { url: url.into() });
        // The address is made the way the browser makes it (the host in lower case, a path of at
        // least a slash) before the sites are checked.
        assert_eq!(
            verdict(&go("HTTPS://W.Example/seoul"), "", &["w.example"]),
            Verdict::Allow
        );
        assert!(matches!(
            verdict(&go("https://evil.example/"), "", &["w.example"]),
            Verdict::Refuse(Refusal::OutsideSites)
        ));
        // The browser opens web addresses with a scheme only, so these are no address.
        for odd in [
            "w.example/seoul",
            "https://me:secret@w.example/",
            "javascript:alert(1)",
        ] {
            assert!(
                matches!(
                    verdict(&go(odd), "", &["w.example"]),
                    Verdict::Refuse(Refusal::NotWeb)
                ),
                "{odd}"
            );
        }
        let search = Action::new("a", Kind::Search { query: "x".into() });
        assert!(matches!(
            verdict(&search, "", &["w.example"]),
            Verdict::Refuse(_)
        ));
    }

    #[test]
    fn what_the_owner_is_shown_never_holds_a_secret() {
        let typed = |text: &str, secret: bool, vault: Option<&str>| {
            let mut action = Action::new(
                "a",
                Kind::Type {
                    text: text.into(),
                    secret,
                    vault: vault.map(str::to_owned),
                },
            );
            action.label = "Search".into();
            describe(&action)
        };
        assert_eq!(
            typed("seoul weather", false, None),
            "Search “seoul weather”"
        );
        assert_eq!(typed("hunter2", true, None), "Search •••");
        assert_eq!(typed("", false, Some("phone")), "Search •••");
        let long = "x".repeat(500);
        assert!(typed(&long, false, None).chars().count() < 160);
    }

    #[test]
    fn the_kinds_the_browser_refuses_itself_are_not_judged() {
        let action = Action::new(
            "a",
            Kind::NewTab {
                url: "https://a.example/".into(),
                background: false,
            },
        );
        assert!(step_of(&action, None).is_none());
    }

    #[test]
    fn a_picture_of_a_page_the_task_reads_is_kept() {
        let keep = Action::new("a", Kind::Capture { name: "seoul.png".into(), whole: true });
        assert_eq!(verdict(&keep, "", &["w.example"]), Verdict::Allow);
    }
}
