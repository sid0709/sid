use std::{
    sync::{Arc, Mutex, mpsc::Sender},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use browser_core::{EngineEvent, TabId, ThreatSource, canonical_host};
use cef::*;

use super::{Check, ThreatProvider as _, Visited, Warns, WebRisk, web_risk};

#[derive(Clone)]
pub(crate) struct NavigationReporter(Arc<Mutex<Target>>);

struct Target {
    tab: TabId,
    sender: Sender<EngineEvent>,
    serial: u64,
    address: String,
}

impl NavigationReporter {
    pub(crate) fn new(tab: TabId, sender: Sender<EngineEvent>) -> Self {
        Self(Arc::new(Mutex::new(Target {
            tab,
            sender,
            serial: 0,
            address: String::new(),
        })))
    }

    pub(crate) fn navigate(&self, address: &str) {
        let mut target = self.0.lock().unwrap_or_else(|err| err.into_inner());
        target.serial = target.serial.wrapping_add(1);
        target.address.clear();
        target.address.push_str(address);
    }

    pub(crate) fn retarget(&self, tab: TabId, sender: Sender<EngineEvent>) {
        let mut target = self.0.lock().unwrap_or_else(|err| err.into_inner());
        target.tab = tab;
        target.sender = sender;
        target.serial = target.serial.wrapping_add(1);
        target.address.clear();
    }

    fn ticket(&self, address: &str) -> Option<u64> {
        let target = self.0.lock().ok()?;
        (target.address == address).then_some(target.serial)
    }

    fn is_current(&self, ticket: u64) -> bool {
        self.0.lock().is_ok_and(|target| target.serial == ticket)
    }

    fn warn(
        &self,
        ticket: u64,
        address: &str,
        matched: web_risk::Match,
        visited: &Visited,
    ) -> bool {
        let Ok(target) = self.0.lock() else {
            return false;
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        if target.serial != ticket || matched.expires <= now {
            return false;
        }
        visited.remember_web_risk(address, matched.threat, matched.expires, now);
        target
            .sender
            .send(EngineEvent::Dangerous {
                tab: target.tab,
                address: address.to_owned(),
                threat: matched.threat,
                source: ThreatSource::WebRisk {
                    expires_at: matched.expires,
                },
            })
            .is_ok()
    }
}

impl NavigationReporter {
    pub(crate) fn check(
        &self,
        provider: &WebRisk,
        warns: &Warns,
        visited: &Visited,
        callback: &Callback,
        address: String,
    ) -> ReturnValue {
        if !warns.is_on() {
            return ReturnValue::CONTINUE;
        }
        let Some(ticket) = self.ticket(&address) else {
            return ReturnValue::CONTINUE;
        };
        if canonical_host(&address).is_none_or(|host| visited.allows(&host)) {
            return ReturnValue::CONTINUE;
        }
        let Some(Check::Pending(pending)) = provider.check(&address) else {
            return ReturnValue::CONTINUE;
        };
        let wait = Arc::new(Wait {
            reporter: self.clone(),
            visited: visited.clone(),
            pending,
            ticket,
            address,
            deadline: Instant::now() + web_risk::NAVIGATION_TIMEOUT,
        });
        if schedule(wait, callback) {
            ReturnValue::CONTINUE_ASYNC
        } else {
            ReturnValue::CONTINUE
        }
    }
}

struct Wait {
    reporter: NavigationReporter,
    visited: Visited,
    pending: web_risk::Pending,
    ticket: u64,
    address: String,
    deadline: Instant,
}

fn schedule(wait: Arc<Wait>, callback: &Callback) -> bool {
    let mut task = CompleteCheck::new(wait, callback.clone());
    post_delayed_task(ThreadId::IO, Some(&mut task), 20) != 0
}

wrap_task! {
    struct CompleteCheck { wait: Arc<Wait>, callback: Callback }

    impl Task {
        fn execute(&self) {
            let wait = &self.wait;
            if Instant::now() >= wait.deadline || !wait.reporter.is_current(wait.ticket) {
                self.callback.cont();
                return;
            }
            match wait.pending.poll() {
                Ok(Some(matched)) if wait.pending.deliver(|| {
                    wait.reporter.warn(wait.ticket, &wait.address, matched, &wait.visited)
                }) => {
                    self.callback.cancel();
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) if schedule(wait.clone(), &self.callback) => {
                    return;
                }
                _ => {}
            }
            self.callback.cont();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use browser_core::{Tabs, Threat};

    #[test]
    fn web_risk_navigation_cannot_warn_for_a_replaced_address_or_tab() {
        let mut tabs = Tabs::default();
        let address = "https://warning-test.example/path";
        let tab = tabs.open(address.into());
        let (sender, receiver) = std::sync::mpsc::channel();
        let reporter = NavigationReporter::new(tab, sender);
        let visited = Visited::default();
        let matched = web_risk::Match {
            threat: Threat::Malware,
            expires: UNIX_EPOCH.elapsed().unwrap().as_secs() + 60,
        };
        reporter.navigate(address);
        let stale = reporter.ticket(address).unwrap();
        reporter.navigate("https://ordinary-test.example/");
        assert!(!reporter.warn(stale, address, matched, &visited));
        assert!(receiver.try_recv().is_err());

        reporter.navigate(address);
        let current = reporter.ticket(address).unwrap();
        let next = tabs.open(address.into());
        let (sender, next_receiver) = std::sync::mpsc::channel();
        reporter.retarget(next, sender);
        assert!(!reporter.warn(current, address, matched, &visited));
        assert!(next_receiver.try_recv().is_err());

        reporter.navigate(address);
        let current = reporter.ticket(address).unwrap();
        assert!(reporter.warn(current, address, matched, &visited));
        assert!(
            matches!(next_receiver.try_recv(), Ok(EngineEvent::Dangerous { tab, .. }) if tab == next)
        );
    }
}
