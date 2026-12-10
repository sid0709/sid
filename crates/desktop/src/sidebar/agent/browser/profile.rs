//! The browser's own buttons for one look, and the profile's login for a session script
//! (`sid_harness::repl`). Each request of a script goes out through Chromium with the storage of
//! the run's tab, so no cookie value ever reaches the agent: it is told only whether a login
//! exists, by the names of the cookies.

use std::time::Duration;

use engine_cef::SessionRequest;
use sid_harness::observe::{Observation, Shell};
use sid_harness::repl::{FetchCall, FetchReply};

use super::super::Event;
use super::TabBrowser;

/// How long a request of a script is waited for: Chromium gives it up after 30 seconds
/// (`engine_cef::session_fetch`), and the answer has the way back to make.
const FETCH_WAIT: Duration = Duration::from_secs(45);

impl TabBrowser {
    pub(super) fn fill_browser(&self, observation: &mut Observation) {
        let mut shell = Shell::default();
        // Sid's tab strip knows whether the tab can go back or forward (`Event::TabState`): nothing is asked of the page.
        if let Ok(tab) = self.call(Event::TabState) {
            shell.can_go_back = tab["canGoBack"].as_bool().unwrap_or_default();
            shell.can_go_forward = tab["canGoForward"].as_bool().unwrap_or_default();
        }
        shell.loading = observation
            .load
            .as_ref()
            .is_some_and(|load| !load.idle && load.open > 0);
        observation.shell = Some(shell);
    }

    /// Whether the run's tab holds a login for `origin`, by the names of the cookies its storage
    /// would send there.
    pub(super) fn signed_in(&self, origin: &str) -> Result<(), String> {
        let listed = self.call(|reply| Event::SessionLogin(format!("{origin}/"), reply))?;
        if listed["cookies"]
            .as_array()
            .is_some_and(|cookies| !cookies.is_empty())
        {
            Ok(())
        } else {
            Err(format!(
                "The profile has no login for {origin}: it keeps no cookie of that site. A site may keep its login on another of its addresses: try one a skill names, the address of a page of the site the person has open, or one the site's own pages call, before you tell the person to sign in to it in Sid."
            ))
        }
    }

    /// Sends one request of a script through Chromium, and waits for the answer.
    pub(super) fn session_fetch(&self, call: &FetchCall) -> Result<FetchReply, String> {
        let request = SessionRequest {
            url: call.url.clone(),
            method: call.method.clone(),
            body: call.body.clone(),
            headers: call.headers.clone(),
        };
        let answer = self.call_for(|reply| Event::SessionFetch(request, reply), FETCH_WAIT)?;
        let status = answer["status"]
            .as_u64()
            .and_then(|status| u16::try_from(status).ok())
            .ok_or("Chromium gave no status for the request.")?;
        Ok(FetchReply {
            status,
            text: answer["text"].as_str().unwrap_or_default().to_owned(),
            cut: answer["cut"].as_bool().unwrap_or(false),
        })
    }
}
