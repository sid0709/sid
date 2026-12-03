use std::{collections::HashMap, env, io, path::PathBuf, rc::Rc, sync::mpsc, time::Duration};

use browser_core::{NEW_TAB, Profile, ProfileDirectory, Session, Tabs, resolve_address};
use engine_cef::{Runtime, Startup, Storage};
use gpui::{
    App, AppContext as _, Application, Bounds, Global, SharedString, Timer, TitlebarOptions,
    WindowBounds, WindowHandle, WindowOptions, point, px, size,
};

use crate::{
    icons::Icons,
    keymap,
    profile_picker::{PickerMode, ProfilePicker},
    window::{BrowserWindow, initial_profile, initial_tabs, local_now},
};

struct Profiles {
    root: PathBuf,
    directory: ProfileDirectory,
    runtime: Runtime,
    windows: HashMap<u64, WindowHandle<BrowserWindow>>,
    picker: Option<WindowHandle<ProfilePicker>>,
}

impl Global for Profiles {}

pub(crate) fn directory(cx: &App) -> &ProfileDirectory {
    &cx.global::<Profiles>().directory
}

pub(crate) fn agent_config_path(cx: &App) -> PathBuf {
    if let Ok(directory) = env::current_dir() {
        let local = directory.join("agent.toml");
        if local.is_file() || directory.join("copy.agent.toml").is_file() {
            return local;
        }
    }
    // A Finder-launched app may have a working directory outside its checkout.
    // Look for the workspace around the built executable, without bundling the keys.
    if let Ok(executable) = env::current_exe()
        && let Some(workspace) = executable.ancestors().skip(1).find(|directory| {
            directory.join("copy.agent.toml").is_file() && directory.join("Cargo.toml").is_file()
        })
    {
        return workspace.join("agent.toml");
    }
    cx.global::<Profiles>().root.join("agent.toml")
}

pub(crate) fn update_profiles<T>(
    cx: &mut App,
    update: impl FnOnce(&mut ProfileDirectory) -> io::Result<T>,
) -> io::Result<T> {
    let state = cx.global_mut::<Profiles>();
    let mut directory = state.directory.clone();
    let value = update(&mut directory)?;
    directory.save(&state.root.join("profiles.json"))?;
    state.directory = directory;
    cx.refresh_windows();
    Ok(value)
}

pub(crate) fn run(startup: Startup) -> io::Result<u8> {
    let startup = match startup {
        Startup::Browser(startup) => startup,
        Startup::Subprocess(code) => return Ok(u8::try_from(code).unwrap_or(1)),
    };
    let root = data_dir()?;
    let directory = ProfileDirectory::load(&root.join("profiles.json"), default_profile_name())?;
    let addresses: Vec<_> = env::args()
        .skip(1)
        .filter(|arg| !arg.starts_with('-'))
        .map(|arg| resolve_address(&arg))
        .collect();
    let app = Application::new().with_assets(Icons);
    #[cfg(target_os = "macos")]
    app.on_reopen(|cx| {
        if cx.windows().is_empty()
            && let Some(state) = cx.try_global::<Profiles>()
        {
            let id = state.directory.last_used;
            if let Err(error) = open_browser(Some(id), Vec::new(), cx) {
                eprintln!("SID: could not reopen the browser: {error}");
            }
        }
    });
    let (send, receive) = mpsc::channel();
    app.run(move |cx: &mut App| {
        let runtime = match Runtime::start(startup, &root.join("chromium")) {
            Ok(runtime) => runtime,
            Err(error) => {
                let _ = send.send(error);
                cx.quit();
                return;
            }
        };
        keymap::install(cx);
        agent_home::install_keymap(cx);
        let show_picker = directory.show_on_startup && addresses.is_empty();
        let selected = if directory.get(directory.last_used).is_some() {
            directory.last_used
        } else {
            0
        };
        let pump = runtime.message_pump();
        cx.set_global(Profiles {
            root,
            directory,
            runtime,
            windows: HashMap::new(),
            picker: None,
        });
        cx.spawn(async move |_| {
            loop {
                Timer::after(Duration::from_millis(10)).await;
                // CEF can dispatch native window events while it pumps its queue.
                if !pump.run() {
                    break;
                }
            }
        })
        .detach();
        cx.on_window_closed(|cx| {
            let open = cx.windows();
            let profiles = cx.global_mut::<Profiles>();
            profiles
                .windows
                .retain(|_, window| open.contains(&(*window).into()));
            if profiles
                .picker
                .is_some_and(|window| !open.contains(&window.into()))
            {
                profiles.picker = None;
            }
            #[cfg(not(target_os = "macos"))]
            if open.is_empty() {
                cx.quit();
            }
        })
        .detach();
        let result = if show_picker {
            open_picker(PickerMode::List, false, cx)
        } else {
            open_browser(Some(selected), addresses, cx)
        };
        if let Err(error) = result {
            let _ = send.send(error);
            cx.quit();
            return;
        }
        cx.activate(true);
    });
    receive.try_recv().map_or(Ok(0), Err)
}

pub(crate) fn open_picker(mode: PickerMode, light: bool, cx: &mut App) -> io::Result<()> {
    let picker = cx.global::<Profiles>().picker;
    if let Some(picker) = picker
        && picker
            .update(cx, |picker, window, cx| {
                picker.show(mode, window, cx);
                window.activate_window();
            })
            .is_ok()
    {
        return Ok(());
    }
    let picker = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(920.), px(710.)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Sid Profiles".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(480.), px(430.))),
                ..Default::default()
            },
            |window, cx| {
                install_close_handler(window, cx, |_| {});
                cx.new(|cx| ProfilePicker::new(mode, light, window, cx))
            },
        )
        .map_err(io::Error::other)?;
    cx.global_mut::<Profiles>().picker = Some(picker);
    Ok(())
}

pub(crate) fn profile_is_open(id: u64, cx: &App) -> bool {
    cx.global::<Profiles>()
        .windows
        .get(&id)
        .is_some_and(|window| cx.windows().contains(&(*window).into()))
}

pub(crate) fn open_browser(
    id: Option<u64>,
    addresses: Vec<String>,
    cx: &mut App,
) -> io::Result<()> {
    if let Some(id) = id {
        if directory(cx).get(id).is_none() {
            return Err(io::Error::other("This profile is no longer available"));
        }
        if directory(cx).last_used != id {
            update_profiles(cx, |directory| {
                directory.last_used = id;
                Ok(())
            })?;
        }
        let existing = cx.global::<Profiles>().windows.get(&id).copied();
        if let Some(existing) = existing
            && existing
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return Ok(());
        }
    }

    let state = cx.global::<Profiles>();
    let data = id.map(|id| {
        if id == 0 {
            state.root.clone()
        } else {
            state.root.join("profiles").join(id.to_string())
        }
    });
    let session_file = data.as_ref().map(|path| path.join("session.json"));
    let profile = if let Some(path) = data {
        Profile::load(&path.join("browser.json"))
            .unwrap_or_else(|error| {
                eprintln!("Sid: could not read browser profile: {error}");
                Some(Profile::default())
            })
            .unwrap_or_else(|| {
                if id == Some(0) {
                    initial_profile()
                } else {
                    Profile::default()
                }
            })
    } else {
        Profile::default()
    };
    let mut tabs = if let Some(session) = session_file
        .as_ref()
        .filter(|path| profile.restore_session && path.exists())
    {
        Tabs::restore(Session::load(session).unwrap_or_else(|error| {
            eprintln!("Sid: could not read the session: {error}");
            Session::default()
        }))
    } else if id == Some(0) && profile.restore_session {
        initial_tabs(local_now().date().to_julian_day())
    } else {
        Tabs::default()
    };
    for address in addresses {
        tabs.open(address);
    }
    if tabs.active().is_none() {
        tabs.open(NEW_TAB.into());
    }
    let engine = state.runtime.engine(match id {
        Some(0) => Storage::Default,
        Some(id) => Storage::Profile(id),
        None => Storage::Guest,
    })?;
    let bounds = Bounds::centered(None, size(px(1280.), px(880.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::from("Sid")),
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(point(px(16.), px(22.))),
        }),
        window_min_size: Some(size(px(620.), px(420.))),
        ..Default::default()
    };
    let window = cx
        .open_window(options, |window, cx| {
            cx.new(|cx| BrowserWindow::new(engine, tabs, session_file, profile, id, window, cx))
        })
        .map_err(io::Error::other)?;
    if let Some(id) = id {
        cx.global_mut::<Profiles>().windows.insert(id, window);
    }
    Ok(())
}

fn data_dir() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("SID_DATA_DIR") {
        return Ok(path.into());
    }
    #[cfg(target_os = "macos")]
    let data =
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support/SID"));
    #[cfg(target_os = "windows")]
    let data = env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("SID"));
    #[cfg(target_os = "linux")]
    let data = env::var_os("XDG_DATA_HOME")
        .map(|base| PathBuf::from(base).join("sid"))
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share/sid")));
    data.ok_or_else(|| io::Error::other("SID could not locate the platform app data directory"))
}

fn default_profile_name() -> String {
    let name = env::var("USER")
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_default();
    let mut letters = name.chars();
    let Some(first) = letters.next() else {
        return "Default".into();
    };
    format!("{}{}", first.to_uppercase(), letters.as_str())
}

pub(crate) fn install_window_lifecycle(
    window: &gpui::Window,
    cx: &mut gpui::Context<BrowserWindow>,
) {
    let weak = cx.weak_entity();
    install_close_handler(window, cx, move |cx| {
        let _ = weak.update(cx, |browser, _| browser.prepare_to_close());
    });
    cx.on_app_quit(|browser, _| {
        browser.prepare_to_close();
        std::future::ready(())
    })
    .detach();
}

fn install_close_handler(window: &gpui::Window, cx: &App, prepare: impl Fn(&mut App) + 'static) {
    let prepare = Rc::new(prepare);
    window.on_window_should_close(cx, move |window, cx| {
        let prepare = prepare.clone();
        // Complete the native close callback before GPUI removes the window or CEF closes its views.
        window
            .spawn(cx, async move |cx| {
                let _ = cx.update(|window, cx| {
                    prepare(cx);
                    window.remove_window();
                });
            })
            .detach();
        false
    });
}
