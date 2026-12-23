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
        Kind::Navigate { url } | Kind::Download { url } => match web_address(url) {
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
        // A file at an address is held to the task's sites as a page there is.
        Kind::Navigate { url } | Kind::Download { url } => Step::Navigate {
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
mod tests;
