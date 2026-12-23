use std::{io, rc::Rc};

use browser_core::{NEW_TAB, Profile, Session, Tabs};
use engine_cef::Storage;
use gpui::{App, AppContext as _, TitlebarOptions, WindowOptions, px, size};

use crate::window::{BrowserWindow, demo_data, initial_profile, initial_tabs, local_now};

use super::{Profiles, directory, profile_state::ProfileStore, update_profiles};

mod placement;
pub(crate) use placement::{Opening, under_menu_bar, window_place};

#[derive(Clone, Copy)]
pub(crate) enum WindowProfile {
    Regular(u64),
    Guest,
    /// A private window of a profile.
    Incognito(u64),
    /// A private window whose pages go out through Tor and nowhere else (`app::tor`).
    Tor,
}

impl WindowProfile {
    pub(crate) fn id(self) -> Option<u64> {
        match self {
            Self::Regular(id) => Some(id),
            Self::Guest | Self::Incognito(_) | Self::Tor => None,
        }
    }

    pub(crate) fn is_private(self) -> bool {
        self.id().is_none()
    }

    pub(crate) fn source_id(self) -> Option<u64> {
        match self {
            Self::Regular(id) | Self::Incognito(id) => Some(id),
            Self::Guest | Self::Tor => None,
        }
    }

    pub(crate) fn regular(self) -> Self {
        Self::Regular(self.source_id().unwrap_or_default())
    }

    pub(crate) fn incognito(self) -> Self {
        Self::Incognito(self.source_id().unwrap_or_default())
    }

    /// The profile whose network the window uses, its proxy and its blocking; a guest
    /// window uses the Default profile's.
    pub(crate) fn network(self) -> u64 {
        self.source_id().unwrap_or_default()
    }

    fn private_to(self, id: u64) -> bool {
        matches!(self, Self::Incognito(parent) if parent == id)
    }
}

pub(crate) fn other_profile_tabs(
    id: u64,
    excluding: gpui::WindowId,
    cx: &App,
) -> Vec<super::account::sync::TabWindow> {
    cx.global::<Profiles>()
        .windows
        .get(&id)
        .into_iter()
        .flatten()
        .filter(|window| window.window_id() != excluding)
        .filter_map(|window| window.read(cx).ok())
        .filter(|browser| !browser.kind.is_private())
        .map(|browser| super::account::sync::capture_window(&browser.tabs))
        .collect()
}

/// How many browser windows of the profile `id` are open, as the Sid Profiles window's cards say it.
pub(crate) fn open_window_count(id: u64, cx: &App) -> usize {
    cx.global::<Profiles>()
        .windows
        .get(&id)
        .map_or(0, |windows| {
            let open = cx.windows();
            windows
                .iter()
                .filter(|window| open.contains(&(**window).into()))
                .count()
        })
}

pub(crate) fn profile_is_open(id: u64, cx: &App) -> bool {
    cx.global::<Profiles>()
        .windows
        .get(&id)
        .is_some_and(|windows| {
            let open = cx.windows();
            windows
                .iter()
                .any(|window| open.contains(&(*window).into()))
        })
        // A web app's window is the profile's too, though it is none of its browser windows.
        || cx
            .windows()
            .into_iter()
            .filter_map(|window| window.downcast::<BrowserWindow>())
            .any(|window| {
                window.read(cx).is_ok_and(|browser| {
                    browser.web_app_id().is_some() && browser.kind.id() == Some(id)
                })
            })
        || cx
            .windows()
            .into_iter()
            .filter_map(|window| window.downcast::<BrowserWindow>())
            .any(|window| {
                window
                    .read(cx)
                    .is_ok_and(|browser| browser.kind.private_to(id))
            })
}

pub(crate) fn open_browser(
    id: Option<u64>,
    addresses: Vec<String>,
    cx: &mut App,
) -> io::Result<()> {
    let Some(id) = id else {
        return new_browser_window(WindowProfile::Guest, cx);
    };
    select_profile(id, cx)?;
    let open = cx.windows();
    let existing = cx
        .global::<Profiles>()
        .windows
        .get(&id)
        .and_then(|windows| {
            windows
                .iter()
                .rev()
                .copied()
                .find(|window| open.contains(&(*window).into()))
        });
    if let Some(existing) = existing
        && existing
            .update(cx, |browser, window, cx| {
                window.activate_window();
                for address in &addresses {
                    browser.open_url(address.clone(), true, window, cx);
                }
            })
            .is_ok()
    {
        return Ok(());
    }

    let store = profile_store(id, cx);
    let profile = store.profile();
    let path = store.session_path();
    // After a crash the windows of the last session are offered rather than restored, and the
    // first window opens with its start tabs until the answer comes.
    let crash = if store.crashed() && path.exists() {
        Session::load_windows(path)
            .ok()
            .filter(|sessions| !sessions.is_empty())
    } else {
        None
    };
    let mut restored = if profile.restore_session && crash.is_none() && path.exists() {
        Session::load_windows(path).unwrap_or_else(|error| {
            eprintln!("Sid: could not read the session: {error}");
            vec![Session::default()]
        })
    } else {
        Vec::new()
    }
    .into_iter();
    let mut tabs = restored.next().map(Tabs::restore).unwrap_or_else(|| {
        if id == 0 && profile.restore_session && crash.is_none() && demo_data() {
            initial_tabs(local_now().date().to_julian_day())
        } else {
            startup_tabs(&profile)
        }
    });
    for address in addresses {
        tabs.open(address);
    }
    let kind = WindowProfile::Regular(id);
    let first = open_window(kind, tabs, Some(&store), cx)?;
    if let Some(sessions) = crash {
        let _ = first.update(cx, |browser, window, cx| {
            browser.offer_restore(sessions, window, cx)
        });
    }
    for session in restored {
        if let Err(error) = open_window(kind, Tabs::restore(session), Some(&store), cx) {
            eprintln!("Sid: could not restore a browser window: {error}");
        }
    }
    let _ = first.update(cx, |_, window, _| window.activate_window());
    Ok(())
}

/// A profile just made: its window opens and asks, as Chrome's does, whether to sign in.
pub(crate) fn open_new_profile(id: u64, cx: &mut App) -> io::Result<()> {
    open_browser(Some(id), Vec::new(), cx)?;
    let first = cx
        .global::<Profiles>()
        .windows
        .get(&id)
        .and_then(|windows| windows.last().copied());
    if let Some(first) = first {
        let _ = first.update(cx, |browser, window, cx| browser.offer_sign_in(window, cx));
    }
    Ok(())
}

pub(crate) fn new_browser_window(kind: WindowProfile, cx: &mut App) -> io::Result<()> {
    if let Some(id) = kind.id() {
        select_profile(id, cx)?;
    }
    let handle = open_window_with_tabs(kind, Tabs::default(), cx)?;
    let _ = handle.update(cx, |_, window, _| window.activate_window());
    Ok(())
}

pub(crate) fn open_window_with_tabs(
    kind: WindowProfile,
    tabs: Tabs,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    if matches!(kind, WindowProfile::Incognito(_) | WindowProfile::Tor)
        && !cx
            .global::<super::RuntimeSettings>()
            .policy()
            .policy
            .allows_incognito()
    {
        return Err(io::Error::other(
            "Private windows are turned off by your organization.",
        ));
    }
    let kind = available_profile(kind, cx);
    let store = kind.source_id().map(|id| profile_store(id, cx));
    open_window(kind, tabs, store.as_ref(), cx)
}

/// A window for tabs moved out of another, where `opening` says.
pub(crate) fn open_transfer_window(
    kind: WindowProfile,
    tabs: Tabs,
    engine: engine_cef::Engine,
    opening: Opening,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    let store = kind.source_id().map(|id| profile_store(id, cx));
    show_window_at(kind, tabs, store.as_ref(), engine, opening, cx)
}

fn available_profile(kind: WindowProfile, cx: &App) -> WindowProfile {
    match kind {
        WindowProfile::Incognito(id) if directory(cx).get(id).is_none() => {
            WindowProfile::Incognito(0)
        }
        _ => kind,
    }
}

fn select_profile(id: u64, cx: &mut App) -> io::Result<()> {
    if directory(cx).get(id).is_none() {
        return Err(io::Error::other("This profile is no longer available"));
    }
    if directory(cx).last_used != id {
        update_profiles(cx, |directory| {
            directory.last_used = id;
            Ok(())
        })?;
    }
    Ok(())
}

pub(super) fn profile_store(id: u64, cx: &mut App) -> Rc<ProfileStore> {
    let data = super::profile_folder(id, cx);
    let state = cx.global_mut::<Profiles>();
    if let Some(store) = state.stores.get(&id).and_then(std::rc::Weak::upgrade) {
        return store;
    }
    let profile = Profile::load(&data.join("browser.json"))
        .unwrap_or_else(|error| {
            eprintln!("Sid: could not read browser profile: {error}");
            Some(Profile::default())
        })
        .unwrap_or_else(|| {
            if id == 0 && demo_data() {
                initial_profile()
            } else {
                Profile::default()
            }
        });
    let store = Rc::new(ProfileStore::new(profile, data.join("session.json")));
    state.stores.insert(id, Rc::downgrade(&store));
    store
}

fn startup_tabs(profile: &Profile) -> Tabs {
    let mut tabs = Tabs::default();
    if profile.preferences.open_startup_pages {
        let mut addresses = profile
            .preferences
            .startup_pages
            .iter()
            .filter_map(|address| browser_core::web_address(address));
        let first = addresses.next().map(|address| tabs.open(address));
        for address in addresses {
            tabs.open(address);
        }
        if let Some(first) = first {
            tabs.activate(first);
        }
    }
    tabs
}

fn open_window(
    kind: WindowProfile,
    tabs: Tabs,
    store: Option<&Rc<ProfileStore>>,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    let engine = cx.global::<Profiles>().runtime.engine(match kind {
        WindowProfile::Regular(0) => Storage::Default,
        WindowProfile::Regular(id) => Storage::Profile(id),
        WindowProfile::Incognito(id) => Storage::Incognito(id),
        WindowProfile::Guest => Storage::Guest,
        WindowProfile::Tor => Storage::Tor,
    })?;
    show_window(kind, tabs, store, engine, cx)
}

fn show_window(
    kind: WindowProfile,
    tabs: Tabs,
    store: Option<&Rc<ProfileStore>>,
    engine: engine_cef::Engine,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    show_window_at(kind, tabs, store, engine, Opening::At(None), cx)
}

fn show_window_at(
    kind: WindowProfile,
    mut tabs: Tabs,
    store: Option<&Rc<ProfileStore>>,
    engine: engine_cef::Engine,
    opening: Opening,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    if kind.is_private() {
        super::crash_reports::mark_private(cx);
    }
    if tabs.active().is_none() {
        let address = store
            .filter(|_| !kind.is_private())
            .map_or_else(|| NEW_TAB.into(), |store| store.profile().new_tab_address());
        tabs.open(address);
    }
    let (window_bounds, display_id) = opening.place(kind, cx);
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        focus: opening.takes_keyboard(),
        titlebar: Some(TitlebarOptions {
            title: Some(
                match kind {
                    WindowProfile::Regular(_) => "Sid",
                    WindowProfile::Incognito(_) => "Start Page — Sid Incognito",
                    WindowProfile::Guest => "Start Page — Sid Guest",
                    WindowProfile::Tor => "Start Page — Sid Tor",
                }
                .into(),
            ),
            // The chrome runs up into the title bar: the tabs stand beside the window's buttons,
            // which on Windows stay the system's own (`window/caption.rs`).
            appears_transparent: cfg!(any(target_os = "macos", target_os = "windows")),
            // In the middle of the strip's row across the top (and about that of the sidebar's top
            // row), where the canvas draws them, as far down as the title bar lets them go.
            traffic_light_position: super::window_buttons::position_in(
                crate::chrome::tabs::lights_row(),
            ),
        }),
        window_min_size: Some(size(px(620.), px(420.))),
        app_id: super::linux_app_id(),
        ..Default::default()
    };
    let disk = store.map(|store| store.attach(!kind.is_private()));
    let window = cx
        .open_window(options, |window, cx| {
            cx.new(|cx| BrowserWindow::new(engine, tabs, kind, disk, window, cx))
        })
        .map_err(io::Error::other)?;
    if let Some(id) = kind.id() {
        cx.global_mut::<Profiles>()
            .windows
            .entry(id)
            .or_default()
            .push(window);
    }
    // A Tor window has no profile, and no profile's proxy to start for it.
    if !matches!(kind, WindowProfile::Tor) {
        super::proxy::opened(kind.network(), cx);
    }
    Ok(window)
}

pub(crate) fn import_profile_data(
    id: u64,
    source: String,
    bookmarks: Vec<browser_core::Bookmark>,
    history: Vec<browser_core::Link>,
    cx: &mut App,
) -> io::Result<(usize, usize)> {
    if directory(cx).get(id).is_none() {
        return Err(io::Error::other("This profile is no longer available"));
    }
    let store = profile_store(id, cx);
    let previous = store.profile();
    let mut profile = previous.clone();
    let counts = profile.import_browser_data(source, bookmarks, history);
    store.commit(&previous, &profile);
    cx.refresh_windows();
    Ok(counts)
}
