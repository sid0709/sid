use std::{io, rc::Rc};

use browser_core::{NEW_TAB, Profile, Session, Tabs};
use engine_cef::Storage;
use gpui::{
    App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};

use crate::window::{BrowserWindow, initial_profile, initial_tabs, local_now};

use super::{Profiles, directory, profile_state::ProfileStore, update_profiles};

#[derive(Clone, Copy)]
pub(crate) enum WindowProfile {
    Regular(u64),
    Guest,
    Incognito,
}

impl WindowProfile {
    pub(crate) fn id(self) -> Option<u64> {
        match self {
            Self::Regular(id) => Some(id),
            Self::Guest | Self::Incognito => None,
        }
    }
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
    let mut restored = if profile.restore_session && path.exists() {
        Session::load_windows(path).unwrap_or_else(|error| {
            eprintln!("Sid: could not read the session: {error}");
            vec![Session::default()]
        })
    } else {
        Vec::new()
    }
    .into_iter();
    let mut tabs = restored.next().map(Tabs::restore).unwrap_or_else(|| {
        if id == 0 && profile.restore_session {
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
    for session in restored {
        if let Err(error) = open_window(kind, Tabs::restore(session), Some(&store), cx) {
            eprintln!("Sid: could not restore a browser window: {error}");
        }
    }
    let _ = first.update(cx, |_, window, _| window.activate_window());
    Ok(())
}

pub(crate) fn new_browser_window(kind: WindowProfile, cx: &mut App) -> io::Result<()> {
    let store = if let Some(id) = kind.id() {
        select_profile(id, cx)?;
        Some(profile_store(id, cx))
    } else {
        None
    };
    open_window(kind, Tabs::default(), store.as_ref(), cx)?;
    Ok(())
}

pub(crate) fn open_window_with_tabs(
    kind: WindowProfile,
    tabs: Tabs,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    let store = kind.id().map(|id| profile_store(id, cx));
    open_window(kind, tabs, store.as_ref(), cx)
}

pub(crate) fn open_transfer_window(
    kind: WindowProfile,
    tabs: Tabs,
    engine: engine_cef::Engine,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    let store = kind.id().map(|id| profile_store(id, cx));
    show_window(kind, tabs, store.as_ref(), engine, cx)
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

fn profile_store(id: u64, cx: &mut App) -> Rc<ProfileStore> {
    let state = cx.global_mut::<Profiles>();
    if let Some(store) = state.stores.get(&id).and_then(std::rc::Weak::upgrade) {
        return store;
    }
    let data = if id == 0 {
        state.root.clone()
    } else {
        state.root.join("profiles").join(id.to_string())
    };
    let profile = Profile::load(&data.join("browser.json"))
        .unwrap_or_else(|error| {
            eprintln!("Sid: could not read browser profile: {error}");
            Some(Profile::default())
        })
        .unwrap_or_else(|| {
            if id == 0 {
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
        WindowProfile::Guest | WindowProfile::Incognito => Storage::Guest,
    })?;
    show_window(kind, tabs, store, engine, cx)
}

fn show_window(
    kind: WindowProfile,
    mut tabs: Tabs,
    store: Option<&Rc<ProfileStore>>,
    engine: engine_cef::Engine,
    cx: &mut App,
) -> io::Result<gpui::WindowHandle<BrowserWindow>> {
    if tabs.active().is_none() {
        tabs.open(store.map_or_else(
            || NEW_TAB.into(),
            |profile| profile.profile().new_tab_address(),
        ));
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1280.), px(880.)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("Sid".into()),
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(point(px(16.), px(22.))),
        }),
        window_min_size: Some(size(px(620.), px(420.))),
        ..Default::default()
    };
    let disk = store.map(ProfileStore::attach);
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
    Ok(window)
}

pub(crate) fn import_profile_data(
    id: u64,
    source: String,
    bookmarks: Vec<browser_core::Link>,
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
