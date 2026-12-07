//! The administrator's policy, as far as the engine enforces it: the sites no page may open,
//! the web settings it forces, and DevTools.

use std::sync::OnceLock;

use browser_core::{EngineEvent, ManagedPolicy, UrlFilter, WebPreferences};

struct Enforced {
    policy: ManagedPolicy,
    filter: UrlFilter,
}

static ENFORCED: OnceLock<Enforced> = OnceLock::new();

/// Sets the policy in force until Sid quits. The desktop reads it once, before pages open.
pub fn set_managed_policy(policy: &ManagedPolicy) {
    let _ = ENFORCED.set(Enforced {
        policy: policy.clone(),
        filter: policy.url_filter(),
    });
}

pub(crate) fn apply_web(web: &mut WebPreferences) {
    if let Some(enforced) = ENFORCED.get() {
        enforced.policy.apply_web(web);
    }
}

pub fn allows_sync() -> bool {
    ENFORCED
        .get()
        .is_none_or(|enforced| enforced.policy.allows_sync())
}

pub(crate) fn allows_devtools() -> bool {
    ENFORCED
        .get()
        .is_none_or(|enforced| enforced.policy.allows_devtools())
}

/// Whether a navigation to `address` stops because the policy blocks the site. A page's own
/// navigation is reported, so that the tab can say why; a frame's is only stopped.
pub(crate) fn stops_navigation(events: &crate::client::Events, main: bool, address: &str) -> bool {
    let blocked = ENFORCED
        .get()
        .is_some_and(|enforced| enforced.filter.blocks(address));
    if blocked && main {
        events.send(EngineEvent::Blocked {
            tab: events.id(),
            address: address.to_owned(),
        });
    }
    blocked
}
