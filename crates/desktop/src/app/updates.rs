//! Keeping Sid up to date in the background, for the profiles that keep updates automatic (the
//! default; Settings > About > Update automatically). It looks once each time Sid starts
//! and every few hours after that, goes out the way the profile's pages do (through its proxy's relay, and not at all while that relay is down),
//! and when a newer release exists it downloads and checks it without a word; the copy is put in
//! place when Sid quits (`update::apply_on_exit`), as Chrome does. Settings > About says what was
//! found and what waits. A check the person starts in About is recorded the same way, and for a
//! profile that keeps updates automatic it is made as a background look (`look_now`), so no
//! dialog asks anything.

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
/// How often, while Sid runs, it is seen whether the interval has passed since the last check.
/// Short beside the wait after a failed check, so that wait is not stretched to the next tick.
const TICK: Duration = Duration::from_secs(5 * 60);
/// How long a background check waits for the release server.
const LIMIT: Duration = Duration::from_secs(12);

/// What the app knows about updates, one for all its windows.
struct UpdateStore {
    /// `updates/` in the data folder; none when Sid could not find it.
    folder: Option<PathBuf>,
    record: Record,
    /// The earlier version an update kept beside this copy.
    previous: Option<Version>,
    /// A newer version fetched and checked, which Sid puts in place when it quits.
    ready: Option<Version>,
    /// A background check is on its way.
    looking: bool,
    /// Sid has looked since it started. Until then a look is due whatever the last run found.
    looked: bool,
}

impl Global for UpdateStore {}

impl UpdateStore {
    /// Whether a background look may be made at `now`.
    fn due(&self, now: u64) -> bool {
        !self.looking && (!self.looked || self.record.due(now))
    }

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
        ready: None,
        looking: false,
        looked: false,
    });
    // A benchmark tests this build, so no other one is fetched over it.
    if super::bench::requested().is_some() {
        return;
    }
    cx.spawn(async move |cx| {
        let (previous, ready) = cx
            .background_spawn(async {
                (
                    update::previous_copy().map(|copy| copy.version().clone()),
                    update::ready_version(),
                )
            })
            .await;
        let shown = cx.update(|cx| {
            let store = cx.global_mut::<UpdateStore>();
            store.previous = previous;
            store.ready = ready;
            publish(cx);
            // Windows: closing the last window quits with no window left to ask, so what the
            // profiles want is read now too, not only at each look.
            #[cfg(windows)]
            note_wish(&candidates(cx));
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
        (Some(store), Some(current)) => Notice::new(
            &store.record,
            &current,
            store.previous.clone(),
            store.ready.clone(),
        ),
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

/// Looks for a newer release now, when a profile keeps updates automatic and Sid has not looked
/// since it started or a few hours have passed since the last answered check, and fetches it when there is one.
fn look(cx: &mut App) {
    let candidates = candidates(cx);
    note_wish(&candidates);
    if !cx.global::<UpdateStore>().due(now()) {
        return;
    }
    // No window to look for, or the way out is closed: nothing is sent, and it is tried again
    // at the next tick.
    let Some(agent) = choose(candidates).and_then(|route| route.agent(LIMIT).ok()) else {
        return;
    };
    look_now(agent, |_, _| {}, cx);
}

/// Looks for a newer release over `agent` at once, whatever the interval, and fetches it as a
/// background look does: the copy waits for Sid to quit and nothing is asked. A check a person
/// starts in About for a profile that keeps updates automatic is made this way. What it found is
/// kept and shown in Settings, and then handed to `done`. `false`, with nothing sent, when a look
/// is already on its way.
pub(crate) fn look_now(
    agent: ureq::Agent,
    done: impl FnOnce(&Result<update::Refreshed, String>, &mut App) + 'static,
    cx: &mut App,
) -> bool {
    let store = cx.global_mut::<UpdateStore>();
    if store.looking {
        return false;
    }
    store.looking = true;
    store.looked = true;
    let check = cx.background_spawn(async move { update::refresh(&agent) });
    cx.spawn(async move |cx| {
        let result = check.await;
        let _ = cx.update(|cx| {
            finished(&result, cx);
            done(&result, cx);
        });
    })
    .detach();
    true
}

/// As Sid begins to quit, while its windows are still open: whether a profile keeps updates
/// automatic is read once more, so that turning it off a moment before quitting counts. With no
/// window left to ask, what the last look found stands.
pub(super) fn before_quit(cx: &mut App) {
    note_wish(&candidates(cx));
}

/// Tells the updater whether quitting may put a fetched copy in place: some window that is not
/// private belongs to a profile that keeps updates automatic. With no window the last answer
/// stands.
fn note_wish(candidates: &[Candidate]) {
    if !candidates.is_empty() {
        update::allow_quiet_swap(
            candidates
                .iter()
                .any(|candidate| candidate.regular && candidate.asks),
        );
    }
}

fn finished(result: &Result<update::Refreshed, String>, cx: &mut App) {
    let store = cx.global_mut::<UpdateStore>();
    store.looking = false;
    match result {
        Ok(found) => {
            store.ready = found.ready.clone();
            if let Some(version) = &found.ready {
                eprintln!("Sid: update {version} is fetched and waits for Sid to quit.");
            }
            if let Some(reason) = &found.failed {
                // A release exists but could not be fetched: Settings says so, and the next try
                // comes sooner than a whole interval.
                eprintln!("Sid: could not fetch the update: {reason}");
                store.record.fetch_failed(found.newest.as_ref(), now());
                store.keep();
                cx.defer(publish);
            } else {
                answered(found.newest.as_ref(), cx);
            }
        }
        Err(_) => {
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
    /// Its profile keeps updates automatic.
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

/// The windows' wishes about updates and the way out of each, the one in front first.
fn candidates(cx: &App) -> Vec<Candidate> {
    let front = cx.active_window();
    let mut windows = cx.windows();
    windows.sort_by_key(|window| Some(*window) != front);
    windows
        .into_iter()
        .filter_map(|window| window.downcast::<BrowserWindow>())
        .filter_map(|window| window.read(cx).ok())
        .map(|browser| Candidate {
            regular: !browser.kind.is_private(),
            asks: browser.profile.preferences.auto_updates(),
            route: browser.network_route(cx),
        })
        .collect()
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
    fn a_start_looks_once_whatever_the_last_run_found() {
        let mut store = UpdateStore {
            folder: None,
            record: Record::default(),
            previous: None,
            ready: None,
            looking: false,
            looked: false,
        };
        store.record.answered(None, 1_000_000);
        assert!(
            store.due(1_000_001),
            "answered a moment ago, by an earlier run"
        );
        store.record.failed(1_000_000);
        assert!(
            store.due(1_000_001),
            "failed a moment ago, in an earlier run"
        );
        store.looking = true;
        assert!(!store.due(1_000_001), "one look at a time");
        store.looking = false;
        store.looked = true;
        assert!(!store.due(1_000_001), "after that the record decides");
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
