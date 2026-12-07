//! The proxied profiles' relays, Chromium pointed at them, and the checks of what sites see
//! through them. A profile without a proxy has nothing here: no relay, no check, no setting.

mod route;

pub(crate) use route::{AppRoute, route};

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use browser_core::{ProxyKind, ProxySettings};
use engine_cef::ProxyRoute;
use gpui::{App, AppContext as _, Global};
use proxy_relay::{Exit, Kind, Upstream};
use serde::{Deserialize, Serialize};

use super::{Profiles, directory, update_profiles};
use crate::private_data::{proxy_password, set_proxy_password};

/// How long a check waits for the proxy's answer.
const CHECK_LIMIT: Duration = Duration::from_secs(20);
const EXITS: &str = "proxy-exits.json";
/// Nothing listens on this port: pages pointed at it fail rather than go out from here.
const NOWHERE: u16 = 1;

/// What sites see through a profile's proxy, from the last check.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ProxyExit {
    #[serde(flatten)]
    pub(crate) seen: Exit,
    /// When it was checked, in seconds since 1970.
    pub(crate) checked: u64,
}

impl ProxyExit {
    /// The country's flag, from its two letters.
    pub(crate) fn flag(&self) -> String {
        let flag: String = self
            .seen
            .country
            .to_uppercase()
            .chars()
            .filter(char::is_ascii_uppercase)
            .filter_map(|letter| char::from_u32(127_397 + u32::from(letter)))
            .collect();
        if flag.chars().count() == 2 {
            flag
        } else {
            "\u{1F310}".into()
        }
    }

    pub(crate) fn place(&self) -> String {
        [&self.seen.city, &self.seen.region, &self.seen.country]
            .into_iter()
            .filter(|part| !part.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Default)]
pub(crate) struct ProxyStore {
    root: PathBuf,
    /// The last check's answer by profile, kept between launches.
    exits: BTreeMap<u64, ProxyExit>,
    /// What went wrong at the last check or start, in words, by profile.
    problems: HashMap<u64, String>,
    checking: HashSet<u64>,
    /// The profiles whose proxy answered a check this run, as it is set now. Not kept
    /// between launches: an answer from an earlier run never vouches for the proxy.
    verified: HashSet<u64>,
    /// The profiles with a relay at work, and the loopback port it listens on.
    relayed: HashMap<u64, u16>,
    /// The profiles whose proxy has been checked this run.
    opened: HashSet<u64>,
    /// How often each profile's proxy was changed this run.
    changes: HashMap<u64, u64>,
}

impl Global for ProxyStore {}

impl ProxyStore {
    pub(crate) fn exit(&self, profile: u64) -> Option<&ProxyExit> {
        self.exits.get(&profile)
    }

    pub(crate) fn problem(&self, profile: u64) -> Option<&str> {
        self.problems.get(&profile).map(String::as_str)
    }

    pub(crate) fn checking(&self, profile: u64) -> bool {
        self.checking.contains(&profile)
    }

    pub(crate) fn verified(&self, profile: u64) -> bool {
        self.verified.contains(&profile)
    }

    fn change(&self, profile: u64) -> u64 {
        self.changes.get(&profile).copied().unwrap_or_default()
    }

    fn save(&self) {
        let saved = serde_json::to_vec(&self.exits)
            .map_err(io::Error::other)
            .and_then(|bytes| fs::write(self.root.join(EXITS), bytes));
        if let Err(error) = saved {
            eprintln!("Sid: could not keep the proxy checks: {error}");
        }
    }
}

/// At launch: the relays of the profiles that have a proxy, so that no page of theirs is
/// made without it.
pub(super) fn start(cx: &mut App) {
    let root = cx.global::<Profiles>().root.clone();
    let exits = fs::read(root.join(EXITS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let proxied: Vec<u64> = directory(cx)
        .profiles()
        .iter()
        .filter(|profile| {
            profile
                .proxy
                .as_ref()
                .is_some_and(ProxySettings::is_complete)
        })
        .map(|profile| profile.id)
        .collect();
    let runtime = &cx.global::<Profiles>().runtime;
    for &profile in &proxied {
        runtime.set_proxy(profile, ProxyRoute::Pending);
    }
    cx.set_global(ProxyStore {
        root: root.clone(),
        exits,
        ..Default::default()
    });
    if proxied.is_empty() {
        return;
    }
    // The system's credential store can hold the thread that asks it for seconds.
    let read = cx.background_spawn(async move {
        proxied
            .into_iter()
            .map(|profile| (profile, read_password(&root, profile)))
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |cx| {
        let read = read.await;
        let _ = cx.update(|cx| {
            for (profile, password) in read {
                // A proxy changed meanwhile has been put to work already.
                if cx.global::<ProxyStore>().change(profile) == 0 {
                    prepare(profile, &password, cx);
                }
            }
        });
    })
    .detach();
}

/// A window of the profile opened: its proxy is checked, once a run of the app.
pub(crate) fn opened(profile: u64, cx: &mut App) {
    if proxy_of(profile, cx).is_some() && cx.global_mut::<ProxyStore>().opened.insert(profile) {
        check(profile, cx);
    }
}

/// Checks what sites see through the profile's proxy now.
pub(crate) fn check(profile: u64, cx: &mut App) {
    let Some(proxy) = proxy_of(profile, cx) else {
        return;
    };
    let store = cx.global_mut::<ProxyStore>();
    if !store.checking.insert(profile) {
        return;
    }
    let (root, change) = (store.root.clone(), store.change(profile));
    cx.refresh_windows();
    let answer = cx.background_spawn(async move {
        let password = read_password(&root, profile);
        try_out(&proxy, &password)
    });
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let _ = cx.update(|cx| checked(profile, change, answer, cx));
    })
    .detach();
}

fn checked(profile: u64, change: u64, answer: Result<ProxyExit, String>, cx: &mut App) {
    let store = cx.global_mut::<ProxyStore>();
    store.checking.remove(&profile);
    // The proxy was changed while it was asked: what is set now is asked instead.
    if store.change(profile) != change {
        cx.refresh_windows();
        check(profile, cx);
        return;
    }
    match answer {
        Ok(exit) => {
            store.exits.insert(profile, exit);
            // The check goes to the provider by itself: with no relay, pages still fail.
            if store.relayed.contains_key(&profile) {
                store.problems.remove(&profile);
                store.verified.insert(profile);
            }
            store.save();
        }
        Err(problem) => {
            store.problems.insert(profile, problem);
            store.verified.remove(&profile);
        }
    }
    cx.refresh_windows();
}

/// Checks a proxy, saved or not (the profile editor's Check). Blocks while it waits for
/// the answer: never on the UI thread.
pub(crate) fn try_out(proxy: &ProxySettings, password: &str) -> Result<ProxyExit, String> {
    if !proxy.is_complete() {
        return Err("The proxy needs a host and a port.".into());
    }
    proxy_relay::check(upstream(proxy, password), CHECK_LIMIT)
        .map(|seen| ProxyExit {
            seen,
            checked: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_secs()),
        })
        .map_err(|error| sentence(&error))
}

/// The password saved for a profile's proxy, for the profile editor.
pub(crate) fn password(profile: u64, cx: &App) -> String {
    read_password(&cx.global::<ProxyStore>().root, profile)
}

/// Gives a profile a proxy, or takes it away, and its password: the profile's pages, open
/// ones included, go out through it from now on, and what the sites see is checked.
pub(crate) fn set(
    profile: u64,
    proxy: Option<ProxySettings>,
    password: &str,
    cx: &mut App,
) -> io::Result<()> {
    if proxy.is_some()
        && directory(cx)
            .get(profile)
            .and_then(|profile| profile.ip_protection.as_ref())
            .is_some_and(|protection| protection.mode != browser_core::IpProtectionMode::Off)
    {
        return Err(io::Error::other(crate::locale::t(
            "Turn off IP protection before using a profile proxy.",
        )));
    }
    let root = cx.global::<ProxyStore>().root.clone();
    let before = proxy_of(profile, cx);
    let changed = before != proxy || (proxy.is_some() && read_password(&root, profile) != password);
    if !changed {
        return Ok(());
    }
    // The password first: a profile is never saved with a proxy whose password was lost.
    let kept = if proxy.is_some() { password } else { "" };
    set_proxy_password(&root, profile, kept).map_err(io::Error::other)?;
    update_profiles(cx, |directory| directory.set_proxy(profile, proxy.clone()))?;
    *cx.global_mut::<ProxyStore>()
        .changes
        .entry(profile)
        .or_default() += 1;
    prepare(profile, kept, cx);
    if proxy.is_some() {
        check(profile, cx);
    }
    Ok(())
}

/// A profile was removed: its relay stops and its password goes.
pub(crate) fn forget(profile: u64, cx: &mut App) {
    super::ip_protection::forget(profile, cx);
    let store = cx.global_mut::<ProxyStore>();
    *store.changes.entry(profile).or_default() += 1;
    if store.relayed.remove(&profile).is_some() {
        proxy_relay::stop(&relay_name(profile));
    }
    store.exits.remove(&profile);
    store.problems.remove(&profile);
    store.verified.remove(&profile);
    store.save();
    if let Err(error) = set_proxy_password(&store.root, profile, "") {
        eprintln!("Sid: {error}");
    }
    cx.refresh_windows();
}

/// Starts (or points again) the relay of a profile with a proxy and sends its pages there;
/// for a profile with none, stops the relay it had and lets its pages connect as before.
fn prepare(profile: u64, password: &str, cx: &mut App) {
    let proxy = proxy_of(profile, cx).filter(ProxySettings::is_complete);
    let store = cx.global_mut::<ProxyStore>();
    // A proxy set again has not answered yet.
    store.verified.remove(&profile);
    let route = match proxy {
        None => {
            if store.relayed.remove(&profile).is_some() {
                proxy_relay::stop(&relay_name(profile));
            }
            store.problems.remove(&profile);
            ProxyRoute::Direct
        }
        Some(proxy) => match proxy_relay::start(&relay_name(profile), upstream(&proxy, password)) {
            Ok(port) => {
                store.relayed.insert(profile, port);
                ProxyRoute::Relay(port)
            }
            Err(error) => {
                // The old relay, if any, still leads to the earlier proxy: not used again.
                if store.relayed.remove(&profile).is_some() {
                    proxy_relay::stop(&relay_name(profile));
                }
                eprintln!("Sid: could not start a proxy relay: {error}");
                store
                    .problems
                    .insert(profile, "The proxy relay could not start.".into());
                ProxyRoute::Relay(NOWHERE)
            }
        },
    };
    cx.global::<Profiles>().runtime.set_proxy(profile, route);
    cx.refresh_windows();
}

fn proxy_of(profile: u64, cx: &App) -> Option<ProxySettings> {
    directory(cx)
        .get(profile)
        .and_then(|profile| profile.proxy.clone())
}

/// Empty when it cannot be read: the provider then refuses, and pages fail with it.
fn read_password(root: &Path, profile: u64) -> String {
    proxy_password(root, profile).unwrap_or_else(|error| {
        eprintln!("Sid: {error}");
        String::new()
    })
}

fn relay_name(profile: u64) -> String {
    profile.to_string()
}

fn upstream(proxy: &ProxySettings, password: &str) -> Upstream {
    let kind = match proxy.kind {
        ProxyKind::Http => Kind::Http,
        ProxyKind::Https => Kind::Https,
        ProxyKind::Socks5 => Kind::Socks5,
    };
    Upstream::new(kind, &proxy.host, proxy.port, &proxy.username, password)
}

/// A reason as a sentence: with a capital and a period.
fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::{ProxyExit, sentence};

    #[test]
    fn an_exit_shows_its_flag_and_place() {
        let mut exit = ProxyExit::default();
        assert_eq!(exit.flag(), "\u{1F310}");
        exit.seen.country = "us".into();
        exit.seen.city = "Austin".into();
        assert_eq!(exit.flag(), "\u{1F1FA}\u{1F1F8}");
        assert_eq!(exit.place(), "Austin, us");
        assert_eq!(sentence("the check failed"), "The check failed.");
    }

    #[test]
    fn an_exit_is_kept_flat() {
        let mut exit = ProxyExit::default();
        exit.seen.ip = "203.0.113.7".into();
        exit.checked = 5;
        let text = serde_json::to_string(&exit).unwrap();
        assert!(text.contains(r#""ip":"203.0.113.7""#), "{text}");
        assert_eq!(serde_json::from_str::<ProxyExit>(&text).unwrap(), exit);
    }
}
