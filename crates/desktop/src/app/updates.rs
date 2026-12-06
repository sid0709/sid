//! Looking for a newer release in the background, for the profiles that ask for it (Settings >
//! About > Check for updates automatically). It looks at most once a day, goes out the way the
//! profile's pages do (through its proxy's relay, and not at all while that relay is down), and
//! only records what it found: Settings > About says that a newer release exists. It never
//! downloads or installs one. A check the person starts in About is recorded the same way.

use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gpui::{App, AppContext as _, Global, Timer};
use semver::Version;

use super::proxy::AppRoute;
use crate::{
    update::{self, Notice, Record},
    window::BrowserWindow,
};

/// How long after launch the first look is made, so it never competes with opening windows.
const FIRST_LOOK: Duration = Duration::from_secs(90);
/// How often, while Sid runs, it is seen whether a day has passed since the last check.
const TICK: Duration = Duration::from_secs(30 * 60);
/// How long a background check waits for the release server.
const LIMIT: Duration = Duration::from_secs(12);

/// What the app knows about updates, one for all its windows.
struct UpdateStore {
    /// `updates/` in the data folder; none when Sid could not find it.
    folder: Option<PathBuf>,
    record: Record,
    /// The earlier version an update kept beside this copy.
    previous: Option<Version>,
    /// A background check is on its way.
    looking: bool,
}

impl Global for UpdateStore {}

impl UpdateStore {
    fn keep(&self) {
        if let Some(folder) = &self.folder
            && let Err(error) = self.record.save(folder)
        {
            eprintln!("Sid: could not keep what the update check found: {error}");
        }
    }
}

/// At launch: reads what the last check found, and begins looking for profiles that ask for it.
pub(super) fn start(cx: &mut App) {
    let folder = update::updates_dir().ok();
    let record = folder.as_deref().map(Record::load).unwrap_or_default();
    cx.set_global(UpdateStore {
        folder,
        record,
        previous: None,
        looking: false,
    });
    cx.spawn(async move |cx| {
        let previous = cx
            .background_spawn(async { update::previous_copy().map(|copy| copy.version().clone()) })
            .await;
        let shown = cx.update(|cx| {
            cx.global_mut::<UpdateStore>().previous = previous;
            publish(cx);
        });
        if shown.is_err() {
            return;
        }
        Timer::after(FIRST_LOOK).await;
        while cx.update(look).is_ok() {
            Timer::after(TICK).await;
        }
    })
    .detach();
}

/// What Settings > About says of updates.
pub(crate) fn notice(cx: &App) -> Notice {
    match (cx.try_global::<UpdateStore>(), update::current_version()) {
        (Some(store), Some(current)) => {
            Notice::new(&store.record, &current, store.previous.clone())
        }
        _ => Notice::default(),
    }
}

/// The release server answered a check, one a person started or a profile's background check:
/// `newest` is its latest release when that is newer than this build.
pub(crate) fn answered(newest: Option<&Version>, cx: &mut App) {
    let store = cx.global_mut::<UpdateStore>();
    store.record.answered(newest, now());
    store.keep();
    cx.defer(publish);
}

/// Looks for a newer release now, when a profile asks for it and a day has passed since the last
/// answered check.
fn look(cx: &mut App) {
    let store = cx.global::<UpdateStore>();
    if store.looking || !store.record.due(now()) {
        return;
    }
    // No window to look for, or the way out is closed: nothing is sent, and it is tried again
    // at the next tick.
    let Some(agent) = route(cx).and_then(|route| route.agent(LIMIT).ok()) else {
        return;
    };
    cx.global_mut::<UpdateStore>().looking = true;
    let check = cx.background_spawn(async move {
        update::check_with(&agent).map(|found| found.map(|available| available.version))
    });
    cx.spawn(async move |cx| {
        let result = check.await;
        let _ = cx.update(|cx| finished(result, cx));
    })
    .detach();
}

fn finished(result: Result<Option<Version>, String>, cx: &mut App) {
    cx.global_mut::<UpdateStore>().looking = false;
    match result {
        Ok(newest) => answered(newest.as_ref(), cx),
        Err(_) => {
            let store = cx.global_mut::<UpdateStore>();
            store.record.failed(now());
            store.keep();
        }
    }
}

/// Shows every window what the app knows now, the next time its settings page is drawn.
fn publish(cx: &mut App) {
    for window in cx.windows() {
        if let Some(window) = window.downcast::<BrowserWindow>() {
            let _ = window.update(cx, |browser, _, cx| browser.publish_internal_pages(cx));
        }
    }
}

/// A window that may be asked to make the check.
struct Candidate {
    /// A window of a profile, not a private or guest window.
    regular: bool,
    /// Its profile asks for background checks.
    asks: bool,
    /// How the window's pages go out.
    route: AppRoute,
}

/// The way out for the check: that of the first window whose profile asks for it, as that
/// profile's pages go. A profile whose proxy is not connected is passed over, so nothing is
/// sent from this computer for it.
fn choose(candidates: impl IntoIterator<Item = Candidate>) -> Option<AppRoute> {
    candidates
        .into_iter()
        .filter(|candidate| candidate.regular && candidate.asks)
        .map(|candidate| candidate.route)
        .find(|route| *route != AppRoute::Closed)
}

/// The windows, the one in front first.
fn route(cx: &App) -> Option<AppRoute> {
    let front = cx.active_window();
    let mut windows = cx.windows();
    windows.sort_by_key(|window| Some(*window) != front);
    choose(
        windows
            .into_iter()
            .filter_map(|window| window.downcast::<BrowserWindow>())
            .filter_map(|window| window.read(cx).ok())
            .map(|browser| Candidate {
                regular: !browser.kind.is_private(),
                asks: browser.profile.preferences.auto_check_updates,
                route: browser.network_route(cx),
            }),
    )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(regular: bool, asks: bool, route: AppRoute) -> Candidate {
        Candidate {
            regular,
            asks,
            route,
        }
    }

    #[test]
    fn nothing_is_asked_without_a_window_whose_profile_wants_it() {
        assert_eq!(choose([]), None);
        assert_eq!(choose([window(true, false, AppRoute::Direct)]), None);
    }

    #[test]
    fn private_and_guest_windows_never_ask() {
        assert_eq!(choose([window(false, true, AppRoute::Direct)]), None);
    }

    #[test]
    fn the_check_takes_the_way_out_of_the_profile_that_asked() {
        assert_eq!(
            choose([window(true, true, AppRoute::Relay(4000))]),
            Some(AppRoute::Relay(4000))
        );
        assert_eq!(
            choose([
                window(true, false, AppRoute::Relay(4000)),
                window(true, true, AppRoute::Direct),
            ]),
            Some(AppRoute::Direct),
            "a profile that did not ask does not lend its proxy"
        );
    }

    #[test]
    fn a_profile_whose_proxy_is_down_sends_nothing() {
        assert_eq!(choose([window(true, true, AppRoute::Closed)]), None);
        // Another profile that asked, with a way out of its own, may still make the check.
        assert_eq!(
            choose([
                window(true, true, AppRoute::Closed),
                window(true, true, AppRoute::Relay(4100)),
            ]),
            Some(AppRoute::Relay(4100))
        );
    }

    #[test]
    fn the_window_in_front_is_asked_first() {
        assert_eq!(
            choose([
                window(true, true, AppRoute::Relay(4200)),
                window(true, true, AppRoute::Direct),
            ]),
            Some(AppRoute::Relay(4200))
        );
    }
}
