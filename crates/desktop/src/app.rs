use std::{cell::Cell, env, io, path::PathBuf, rc::Rc, sync::mpsc};

use browser_core::{Profile, Session, Tabs, resolve_address};
use engine_cef::{Engine, Startup};
use gpui::{
    App, AppContext as _, Application, Bounds, SharedString, TitlebarOptions, WindowBounds,
    WindowOptions, point, px, size,
};

use crate::{
    icons::Icons,
    keymap,
    window::{BrowserWindow, initial_profile, initial_tabs, local_now},
};

pub(crate) fn run(startup: Startup) -> io::Result<u8> {
    let startup = match startup {
        Startup::Browser(startup) => startup,
        Startup::Subprocess(code) => return Ok(u8::try_from(code).unwrap_or(1)),
    };
    let data = data_dir()?;
    let session_file = data.join("session.json");
    let mut tabs = if session_file.exists() {
        Tabs::restore(Session::load(&session_file).unwrap_or_else(|error| {
            eprintln!("Sid: could not read the session: {error}");
            Session::default()
        }))
    } else {
        initial_tabs(local_now().date().to_julian_day())
    };
    let profile = Profile::load(&data.join("browser.json"))
        .unwrap_or_else(|error| {
            eprintln!("Sid: could not read browser profile: {error}");
            Some(Profile::default())
        })
        .unwrap_or_else(initial_profile);
    for address in env::args().skip(1).filter(|arg| !arg.starts_with('-')) {
        tabs.open(resolve_address(&address));
    }

    let app = Application::new().with_assets(Icons);
    let (send, receive) = mpsc::channel();
    app.run(move |cx: &mut App| {
        let engine = match Engine::start(startup, &data.join("chromium")) {
            Ok(engine) => engine,
            Err(error) => {
                let _ = send.send(error);
                cx.quit();
                return;
            }
        };
        keymap::install(cx);
        agent_home::install_keymap(cx);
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
        let window = cx.open_window(options, |window, cx| {
            cx.new(|cx| BrowserWindow::new(engine, tabs, session_file, profile, window, cx))
        });
        if let Err(error) = window {
            let _ = send.send(io::Error::other(error));
            cx.quit();
            return;
        }
        cx.activate(true);
    });
    receive.try_recv().map_or(Ok(0), Err)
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

pub(crate) fn install_window_lifecycle(
    window: &gpui::Window,
    cx: &mut gpui::Context<BrowserWindow>,
) {
    let closing = Rc::new(Cell::new(false));
    let weak = cx.weak_entity();
    window.on_window_should_close(cx, move |window, cx| {
        if !closing.replace(true) {
            let _ = weak.update(cx, |browser, _| browser.prepare_to_close());
            window.remove_window();
            cx.quit();
        }
        false
    });
    cx.on_app_quit(|browser, _| {
        browser.prepare_to_close();
        std::future::ready(())
    })
    .detach();
}
