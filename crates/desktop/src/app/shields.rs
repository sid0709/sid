//! The ad and tracker blocker's choices, one set for the whole app, kept in
//! `Shields/settings.json` beside its lists, which are checked once a day.

use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use browser_core::{ShieldPreferences, ShieldReport};
use engine_cef::shields::Status;
use gpui::{App, AppContext as _, Global, Timer};

use super::{Profiles, directory, update_profiles};
use crate::window::BrowserWindow;

const SETTINGS: &str = "settings.json";
/// How often the lists are checked for being a day old while the app runs.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3_600);
/// How often what the blocker stopped is added to the profiles' reports.
const REPORT_EVERY: Duration = Duration::from_secs(30);

/// One reader or writer of the report files at a time: a report is read, added to and written
/// back whole.
static REPORTS: Mutex<()> = Mutex::new(());

pub(crate) struct ShieldStore {
    folder: PathBuf,
    rules: ShieldPreferences,
}

impl Global for ShieldStore {}

/// What the blocker is set to, and how its lists are.
#[derive(Clone, Default)]
pub(crate) struct View {
    pub(crate) rules: ShieldPreferences,
    pub(crate) status: Status,
}

/// At launch, before any window saves its profile: the choices go to the blocker, the
/// engine is loaded off the main thread, and the lists are checked when a day has passed.
pub(super) fn start(cx: &mut App) {
    let root = cx.global::<Profiles>().root.clone();
    let folder = root.join("Shields");
    let rules = saved(&folder).unwrap_or_else(|| {
        let rules = migrate(&root, cx);
        keep(&folder, &rules);
        rules
    });
    engine_cef::shields::set_rules(&rules);
    let runtime = &cx.global::<Profiles>().runtime;
    for profile in cx.global::<Profiles>().directory.profiles() {
        runtime.set_blocks_ads(profile.id, profile.blocks());
    }
    cx.set_global(ShieldStore {
        folder: folder.clone(),
        rules,
    });
    cx.spawn(async move |cx| {
        let loading = folder.clone();
        cx.background_spawn(async move { engine_cef::shields::load(&loading) })
            .await;
        loop {
            if cx.update(publish).is_err() {
                break;
            }
            let updating = folder.clone();
            cx.background_spawn(async move { engine_cef::shields::update_if_due(&updating) })
                .await;
            if cx.update(publish).is_err() {
                break;
            }
            Timer::after(CHECK_EVERY).await;
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        loop {
            Timer::after(REPORT_EVERY).await;
            if cx.update(drain_reports).is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Adds what each profile's blocker stopped since the last look to that profile's report.
fn drain_reports(cx: &mut App) {
    let profiles = cx.global::<Profiles>();
    let deltas: Vec<_> = profiles
        .directory
        .profiles()
        .iter()
        .map(|profile| (profile.id, profiles.runtime.take_shield_tally(profile.id)))
        .filter(|(_, delta)| !delta.is_empty())
        .collect();
    if deltas.is_empty() {
        return;
    }
    let folder = cx.global::<ShieldStore>().folder.clone();
    let today = crate::window::local_now().date().to_string();
    cx.background_spawn(async move {
        let _writing = REPORTS.lock().unwrap_or_else(|error| error.into_inner());
        for (profile, delta) in deltas {
            let path = report_path(&folder, profile);
            let mut report = ShieldReport::read(&path);
            report.add(&today, delta.requests, delta.blocked, delta.hosts);
            if let Err(error) = report.write(&path) {
                eprintln!("Sid: could not keep the blocker's report: {error}");
            }
        }
    })
    .detach();
}

fn report_path(folder: &Path, profile: u64) -> PathBuf {
    folder.join(format!("report-{profile}.json"))
}

/// A profile's report of what the blocker stopped, by day.
pub(crate) fn report(cx: &App, profile: u64) -> ShieldReport {
    let _reading = REPORTS.lock().unwrap_or_else(|error| error.into_inner());
    ShieldReport::read(&report_path(&cx.global::<ShieldStore>().folder, profile))
}

/// Forgets a profile's report.
pub(crate) fn clear_report(cx: &App, profile: u64) {
    let path = report_path(&cx.global::<ShieldStore>().folder, profile);
    let _writing = REPORTS.lock().unwrap_or_else(|error| error.into_inner());
    if let Err(error) = fs::remove_file(&path)
        && error.kind() != io::ErrorKind::NotFound
    {
        eprintln!("Sid: could not clear the blocker's report: {error}");
    }
}

pub(crate) fn rules(cx: &App) -> &ShieldPreferences {
    &cx.global::<ShieldStore>().rules
}

pub(crate) fn view(cx: &App) -> View {
    View {
        rules: rules(cx).clone(),
        status: engine_cef::shields::status(),
    }
}

/// Changes the choices, keeps them and puts them to work.
pub(crate) fn change(cx: &mut App, edit: impl FnOnce(&mut ShieldPreferences)) {
    let store = cx.global_mut::<ShieldStore>();
    edit(&mut store.rules);
    engine_cef::shields::set_rules(&store.rules);
    keep(&store.folder, &store.rules);
    cx.defer(publish);
}

/// Turns the blocker on or off in a profile's tabs, the open ones included.
pub(crate) fn set_profile_blocks(profile: u64, blocks: bool, cx: &mut App) -> io::Result<()> {
    update_profiles(cx, |directory| directory.set_blocks_ads(profile, blocks))?;
    cx.global::<Profiles>()
        .runtime
        .set_blocks_ads(profile, blocks);
    cx.refresh_windows();
    Ok(())
}

/// Downloads every list again ("Update Now").
pub(crate) fn update_now(cx: &mut App) {
    let folder = cx.global::<ShieldStore>().folder.clone();
    let update = cx.background_spawn(async move { engine_cef::shields::update(&folder, true) });
    cx.spawn(async move |cx| {
        update.await;
        let _ = cx.update(publish);
    })
    .detach();
}

/// Shows every window the blocker as it now is.
fn publish(cx: &mut App) {
    cx.refresh_windows();
    for window in cx.windows() {
        if let Some(window) = window.downcast::<BrowserWindow>() {
            let _ = window.update(cx, |browser, _, cx| browser.show_shields(cx));
        }
    }
}

fn saved(folder: &Path) -> Option<ShieldPreferences> {
    serde_json::from_slice(&fs::read(folder.join(SETTINGS)).ok()?).ok()
}

fn keep(folder: &Path, rules: &ShieldPreferences) {
    let written = serde_json::to_vec(rules)
        .map_err(io::Error::other)
        .and_then(|bytes| {
            fs::create_dir_all(folder)?;
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            file.write_all(&bytes)?;
            file.persist(folder.join(SETTINGS))?;
            Ok(())
        });
    if let Err(error) = written {
        eprintln!("Sid: could not keep the blocker's settings: {error}");
    }
}

/// Each profile used to keep its own choices, in its `browser.json`: they become the
/// app's.
fn migrate(root: &Path, cx: &mut App) -> ShieldPreferences {
    let choices: Vec<(u64, ShieldPreferences)> = directory(cx)
        .profiles()
        .iter()
        .filter_map(|profile| {
            let folder = if profile.id == 0 {
                root.to_path_buf()
            } else {
                root.join("profiles").join(profile.id.to_string())
            };
            Some((
                profile.id,
                former(&fs::read(folder.join("browser.json")).ok()?)?,
            ))
        })
        .collect();
    let (rules, off) = combine(&choices);
    for profile in off {
        if let Err(error) =
            update_profiles(cx, |directory| directory.set_blocks_ads(profile, false))
        {
            eprintln!("Sid: could not keep a profile's blocking choice: {error}");
        }
    }
    rules
}

fn former(profile: &[u8]) -> Option<ShieldPreferences> {
    let profile: serde_json::Value = serde_json::from_slice(profile).ok()?;
    serde_json::from_value(profile.pointer("/preferences/web/shields")?.clone()).ok()
}

/// One choice for the app out of each profile's, and the profiles that stop blocking on
/// their own: blocking is off for the app only when every profile had it off. A site
/// allowed in any profile stays allowed.
fn combine(choices: &[(u64, ShieldPreferences)]) -> (ShieldPreferences, Vec<u64>) {
    if choices.is_empty() {
        return (ShieldPreferences::default(), Vec::new());
    }
    let enabled = choices.iter().any(|(_, choice)| choice.enabled);
    let off = choices
        .iter()
        .filter(|(_, choice)| enabled && !choice.enabled)
        .map(|(profile, _)| *profile)
        .collect();
    let allowed_sites = choices
        .iter()
        .flat_map(|(_, choice)| choice.allowed_sites.iter().cloned())
        .collect();
    (
        ShieldPreferences {
            enabled,
            allowed_sites,
        },
        off,
    )
}

#[cfg(test)]
mod tests {
    use browser_core::ShieldPreferences;

    use super::{combine, former};

    fn choice(enabled: bool, sites: &[&str]) -> ShieldPreferences {
        ShieldPreferences {
            enabled,
            allowed_sites: sites.iter().map(|site| (*site).to_owned()).collect(),
        }
    }

    #[test]
    fn each_profiles_former_choices_become_the_apps() {
        let saved =
            br#"{"preferences":{"web":{"shields":{"enabled":false,"allowed_sites":["b.org"]}}}}"#;
        assert_eq!(former(saved), Some(choice(false, &["b.org"])));
        assert_eq!(former(b"{}"), None);
        assert_eq!(combine(&[]), (ShieldPreferences::default(), vec![]));
        assert_eq!(
            combine(&[
                (0, choice(true, &["a.org"])),
                (3, choice(false, &["b.org"]))
            ]),
            (choice(true, &["a.org", "b.org"]), vec![3])
        );
        assert_eq!(
            combine(&[(0, choice(false, &[])), (3, choice(false, &[]))]),
            (choice(false, &[]), vec![])
        );
    }
}
