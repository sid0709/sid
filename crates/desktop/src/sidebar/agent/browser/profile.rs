//! The browser's own buttons, and the profile's login, for one look. Cookie values stay here
//! until a session script sends them, and are not put on the look the model reads.

use engine_cef::PageRequest;
use sid_harness::observe::{Observation, Shell};
use sid_harness::repl::{self, SessionCookie};

use super::super::Event;
use super::TabBrowser;

impl TabBrowser {
    pub(super) fn fill_browser(&self, observation: &mut Observation) {
        let mut shell = Shell::default();
        if let Ok(history) = self.page(PageRequest::NavigationHistory) {
            let index = history["currentIndex"].as_i64().unwrap_or(0);
            let count = history["entries"].as_array().map_or(0, Vec::len) as i64;
            shell.can_go_back = index > 0;
            shell.can_go_forward = index + 1 < count;
        }
        shell.loading = observation
            .load
            .as_ref()
            .is_some_and(|load| !load.idle && load.open > 0);
        observation.shell = Some(shell);
        if let Ok(cookies) = self.profile_cookies() {
            observation.sessions = repl::origins(&cookies);
        }
    }

    pub(super) fn profile_cookies(&self) -> Result<Vec<SessionCookie>, String> {
        // The profile's store, not the page in front: a start page has no document.
        let listed = self.call(|reply| Event::SessionCookies(reply))?;
        let Some(cookies) = listed["cookies"].as_array() else {
            return Err("Chromium did not list the profile's login.".into());
        };
        Ok(cookies
            .iter()
            .filter_map(|cookie| {
                Some(SessionCookie {
                    name: cookie["name"].as_str()?.to_owned(),
                    value: cookie["value"].as_str()?.to_owned(),
                    domain: cookie["domain"].as_str().unwrap_or_default().to_owned(),
                    path: cookie["path"].as_str().unwrap_or("/").to_owned(),
                })
            })
            .collect())
    }
}
