//! The menu of Sid's icon in the Dock (macOS), as Chrome's is: Sid's open windows with a check on
//! the one worked in last, then the profiles under their heading, then New Window and New
//! Incognito Window. The system adds Options, Show All Windows, Hide and Quit below.
//!
//! The Dock asks for the menu at the moment of the click, from AppKit, where GPUI cannot be
//! reached: the engine loop keeps the menu's lines up to date a few times a second (`poll`), the
//! AppKit side makes the menu from the latest lines when asked, and what the person chooses waits
//! there until the next poll carries it out.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "macos")]
mod macos;

use std::time::{Duration, Instant};

use gpui::{App, Global, WindowHandle};

use super::{RuntimeSettings, WindowProfile, directory, front, new_browser_window};
use crate::{locale::t, window::BrowserWindow};

/// How often the lines are made again: the menu shows what was open at most this long before
/// the click, which is shorter than the move to the Dock.
const REFRESH: Duration = Duration::from_millis(250);

/// The longest window title the menu shows, in characters; a longer one ends in an ellipsis.
const LONGEST_TITLE: usize = 60;

/// What choosing a line does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    /// Brings this window forward, by GPUI's id of it.
    Window(u64),
    /// Goes to this profile: its window worked in last, else a new one, with its session.
    Profile(u64),
    NewWindow,
    NewIncognitoWindow,
}

/// One line of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// A line to choose; `checked` marks the window worked in last.
    Item {
        label: String,
        command: Command,
        checked: bool,
    },
    /// The name of the section below it, which is not chosen.
    Header(String),
    Separator,
}

/// An open window, as the menu lists it.
#[derive(Clone)]
struct OpenWindow {
    id: u64,
    kind: WindowProfile,
    title: String,
    web_app: bool,
}

/// The menu's lines: the windows, in the order they opened, with `front` checked; the profiles
/// by name when there is more than one; a new window, and a private one where allowed.
fn lines(
    windows: &[OpenWindow],
    front: Option<u64>,
    profiles: &[(u64, String)],
    incognito: bool,
) -> Vec<Line> {
    let mut lines = Vec::new();
    // A profile's name tells windows apart only when windows of more than one are open.
    let mut regular: Vec<u64> = windows
        .iter()
        .filter(|window| !window.web_app)
        .filter_map(|window| match window.kind {
            WindowProfile::Regular(id) => Some(id),
            _ => None,
        })
        .collect();
    regular.sort_unstable();
    regular.dedup();
    for window in windows {
        let title = shortened(&window.title);
        let beside = match window.kind {
            _ if window.web_app => None,
            WindowProfile::Regular(id) if regular.len() > 1 => profiles
                .iter()
                .find(|(profile, _)| *profile == id)
                .map(|(_, name)| name.as_str()),
            WindowProfile::Regular(_) => None,
            WindowProfile::Incognito(_) => Some(t("Incognito")),
            WindowProfile::Guest => Some(t("Guest")),
            WindowProfile::Tor => Some("Tor"),
        };
        lines.push(Line::Item {
            label: beside.map_or(title.clone(), |beside| format!("{title} — {beside}")),
            command: Command::Window(window.id),
            checked: front == Some(window.id),
        });
    }
    if !lines.is_empty() {
        lines.push(Line::Separator);
    }
    if profiles.len() > 1 {
        let mut profiles = profiles.to_vec();
        profiles.sort_by(|(a_id, a), (b_id, b)| {
            a.to_lowercase().cmp(&b.to_lowercase()).then(a_id.cmp(b_id))
        });
        lines.push(Line::Header(t("Profiles").to_owned()));
        for (id, name) in profiles {
            lines.push(Line::Item {
                label: name,
                command: Command::Profile(id),
                checked: false,
            });
        }
        lines.push(Line::Separator);
    }
    lines.push(Line::Item {
        label: t("New Window").to_owned(),
        command: Command::NewWindow,
        checked: false,
    });
    if incognito {
        lines.push(Line::Item {
            label: t("New Incognito Window").to_owned(),
            command: Command::NewIncognitoWindow,
            checked: false,
        });
    }
    lines
}

/// `title`, cut at [`LONGEST_TITLE`] characters with an ellipsis.
fn shortened(title: &str) -> String {
    let title = title.trim();
    if title.chars().count() <= LONGEST_TITLE {
        return title.to_owned();
    }
    let kept: String = title.chars().take(LONGEST_TITLE - 1).collect();
    format!("{}…", kept.trim_end())
}

struct DockMenu {
    refreshed: Instant,
    lines: Vec<Line>,
}

impl Global for DockMenu {}

/// Answers the Dock's asking for the menu with Sid's own, and makes its first lines.
#[cfg(target_os = "macos")]
pub(super) fn install(cx: &mut App) {
    if let Err(error) = macos::install() {
        eprintln!("Sid: could not set up the Dock menu: {error}");
        return;
    }
    cx.set_global(DockMenu {
        refreshed: Instant::now(),
        lines: Vec::new(),
    });
    refresh(cx);
}

/// Carries out what the person chose in the menu, and makes the lines again when they are due.
/// Called from the engine loop.
#[cfg(target_os = "macos")]
pub(super) fn poll(cx: &mut App) {
    let Some(state) = cx.try_global::<DockMenu>() else {
        return;
    };
    let due = state.refreshed.elapsed() >= REFRESH;
    let chosen = macos::take_chosen();
    let acted = !chosen.is_empty();
    for command in chosen {
        run(command, cx);
    }
    if due || acted {
        refresh(cx);
    }
}

#[cfg(target_os = "macos")]
fn refresh(cx: &mut App) {
    let stack = front_to_back(cx);
    let front = stack.first().map(|window| window.window_id().as_u64());
    let windows: Vec<OpenWindow> = cx
        .windows()
        .into_iter()
        .filter_map(|handle| handle.downcast::<BrowserWindow>())
        .filter_map(|handle| {
            let browser = handle.read(cx).ok()?;
            Some(OpenWindow {
                id: handle.window_id().as_u64(),
                kind: browser.kind,
                title: browser.list_title(),
                web_app: browser.web_app.is_some(),
            })
        })
        .collect();
    let profiles: Vec<(u64, String)> = directory(cx)
        .profiles()
        .iter()
        .map(|profile| (profile.id, profile.name.clone()))
        .collect();
    let incognito = cx
        .global::<RuntimeSettings>()
        .policy()
        .policy
        .allows_incognito();
    let lines = lines(&windows, front, &profiles, incognito);
    let state = cx.global_mut::<DockMenu>();
    state.refreshed = Instant::now();
    if state.lines != lines {
        state.lines = lines.clone();
        macos::set_lines(lines);
    }
}

/// Brings the browser window worked in last to the front, out of the Dock when it was minimized,
/// as a click on Chrome's icon in the Dock does; nothing when Sid has no browser window open.
pub(super) fn bring_worked_in_last_to_front(cx: &mut App) {
    if let Some(window) = front_to_back(cx).into_iter().next() {
        let _ = window.update(cx, |_, window, _| front::bring_to_front(window));
    }
}

/// Sid's browser windows, the one worked in last first. The system's order leaves out none that
/// GPUI knows; those it does not order (none, or minimized ones) come after it.
fn front_to_back(cx: &App) -> Vec<WindowHandle<BrowserWindow>> {
    let mut windows: Vec<_> = cx
        .window_stack()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|handle| handle.downcast::<BrowserWindow>())
        .collect();
    for handle in cx.windows() {
        if let Some(handle) = handle.downcast::<BrowserWindow>()
            && !windows.contains(&handle)
        {
            windows.push(handle);
        }
    }
    windows
}

fn run(command: Command, cx: &mut App) {
    cx.activate(true);
    let result = match command {
        Command::Window(id) => {
            let window = front_to_back(cx)
                .into_iter()
                .find(|window| window.window_id().as_u64() == id);
            if let Some(window) = window {
                let _ = window.update(cx, |_, window, _| front::bring_to_front(window));
            }
            Ok(())
        }
        Command::Profile(id) => go_to_profile(id, cx),
        Command::NewWindow => new_browser_window(WindowProfile::Regular(working_profile(cx)), cx),
        Command::NewIncognitoWindow => {
            new_browser_window(WindowProfile::Incognito(working_profile(cx)), cx)
        }
    };
    if let Err(error) = result {
        eprintln!("Sid: could not do what the Dock menu asked: {error}");
    }
}

/// The profile of the window worked in last, as Chrome's Dock menu opens its windows in: its own
/// for a private window of a profile, else the profile used last.
fn working_profile(cx: &App) -> u64 {
    front_to_back(cx)
        .into_iter()
        .find_map(|window| window.read(cx).ok()?.kind.source_id())
        .unwrap_or_else(|| directory(cx).last_used)
}

/// Brings forward the profile's browser window worked in last, or opens the profile (its last
/// session, when it keeps one) when it has none open, as Chrome does.
fn go_to_profile(id: u64, cx: &mut App) -> std::io::Result<()> {
    let window = front_to_back(cx).into_iter().find(|window| {
        window
            .read(cx)
            .is_ok_and(|browser| browser.web_app.is_none() && browser.kind.id() == Some(id))
    });
    if let Some(window) = window
        && window
            .update(cx, |_, window, _| front::bring_to_front(window))
            .is_ok()
    {
        return Ok(());
    }
    super::open_browser(Some(id), Vec::new(), cx)
}

#[cfg(test)]
mod tests;
