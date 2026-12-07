//! Web apps from the app's side: the window an app opens in, and the launcher (a small file on the
//! desktop's own terms) that starts it. The model, the rules and the text of the launchers are
//! `browser_core::web_apps`; what the window shows is `window::web_app`.
//!
//! A launcher starts Sid with the app's address: on Windows and Linux as `--app=<address>`
//! (a second start hands it to the Sid that is running, see `instance`), on macOS by asking the
//! Sid app to open an address of Sid's own (`web_apps::launch_address`), which `open` hands to a
//! running Sid or starts one for. Nothing here is signed: a launcher Sid writes itself carries no
//! quarantine mark, so the system runs it without asking.

use std::{
    io,
    path::{Path, PathBuf},
};

use browser_core::{Tabs, WebApp, web_apps};
use engine_cef::Storage;
use gpui::{App, AppContext as _, TitlebarOptions, WindowHandle, WindowOptions, point, px, size};

use super::{Profiles, WindowProfile, browser, directory};
use crate::window::BrowserWindow;

/// The size an app's window has the first time.
const FIRST_SIZE: (f32, f32) = (1100., 760.);

/// Opens the app for `address` in a profile: the one in its list, or, for an address that is
/// not in it, an app that is not kept (what `--app=<address>` asks for).
pub(crate) fn launch(profile: u64, address: &str, cx: &mut App) -> io::Result<()> {
    let profile = if directory(cx).get(profile).is_some() {
        profile
    } else {
        directory(cx).last_used
    };
    let address = web_apps::app_address(address)
        .ok_or_else(|| io::Error::other("An app opens a web address."))?;
    let listed = browser::profile_store(profile, cx)
        .profile()
        .web_apps
        .iter()
        .find(|app| app.id == web_apps::app_id(&address))
        .cloned();
    let (app, saved) = match listed {
        Some(app) => (app, true),
        None => {
            let mut list = Vec::new();
            let at = web_apps::add(&mut list, "", &address)
                .ok_or_else(|| io::Error::other("An app opens a web address."))?;
            (list.swap_remove(at), false)
        }
    };
    open(profile, app, saved, cx)
}

/// The window of an app that is open, if it is.
fn open_window(profile: u64, id: &str, cx: &App) -> Option<WindowHandle<BrowserWindow>> {
    cx.windows()
        .into_iter()
        .filter_map(|window| window.downcast::<BrowserWindow>())
        .find(|window| {
            window.read(cx).is_ok_and(|browser| {
                browser.kind.id() == Some(profile) && browser.web_app_id() == Some(id)
            })
        })
}

/// Opens an app's window, or brings the one that is open forward. The window is of the profile
/// (its cookies, its settings, its proxy) but is not one of the profile's browser windows: links
/// that the browser opens never go to it.
pub(crate) fn open(profile: u64, app: WebApp, saved: bool, cx: &mut App) -> io::Result<()> {
    if let Some(window) = open_window(profile, &app.id, cx) {
        let _ = window.update(cx, |_, window, _| window.activate_window());
        return Ok(());
    }
    let kind = WindowProfile::Regular(profile);
    let mut engine = cx.global::<Profiles>().runtime.engine(if profile == 0 {
        Storage::Default
    } else {
        Storage::Profile(profile)
    })?;
    // Before any page: the app's pages stay on its origin.
    engine.set_app_scope(app.origin());
    let store = browser::profile_store(profile, cx);
    let mut tabs = Tabs::default();
    let tab = tabs.open(app.url.clone());
    let (window_bounds, display_id) = match app.bounds {
        Some(bounds) => {
            let bounds = bounds.clamped();
            browser::window_place(
                size(px(bounds.width as f32), px(bounds.height as f32)),
                Some(point(px(bounds.x as f32), px(bounds.y as f32))),
                cx,
            )
        }
        None => browser::window_place(size(px(FIRST_SIZE.0), px(FIRST_SIZE.1)), None, cx),
    };
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        titlebar: Some(TitlebarOptions {
            title: Some(app.name.clone().into()),
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: super::window_buttons::position(),
        }),
        window_min_size: Some(size(px(360.), px(260.))),
        // On Linux the app's windows are named for its launcher, which the desktop groups them by.
        app_id: cfg!(target_os = "linux").then(|| window_class(&app.id)),
        ..Default::default()
    };
    let disk = Some(store.attach_app());
    let handle = cx
        .open_window(options, |window, cx| {
            cx.new(|cx| BrowserWindow::new(engine, tabs, kind, disk, window, cx))
        })
        .map_err(io::Error::other)?;
    super::proxy::opened(kind.network(), cx);
    handle
        .update(cx, |browser, window, cx| {
            browser.become_web_app(&app, saved, tab, window, cx);
            window.activate_window();
        })
        .map_err(io::Error::other)
}

/// What a Linux desktop calls the windows of an app: also the `StartupWMClass` of its launcher.
fn window_class(id: &str) -> String {
    format!("{}.webapp.{id}", platform_linux::APP_ID)
}

// --- Launchers --------------------------------------------------------------------------------

/// Where an app's launcher is (or would be) on this system.
pub(crate) fn launcher_path(app: &WebApp) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        Some(
            dirs::home_dir()?
                .join("Applications")
                .join(format!("{}.app", web_apps::file_stem(&app.name))),
        )
    }
    #[cfg(target_os = "linux")]
    {
        Some(
            dirs::data_dir()?
                .join("applications")
                .join(format!("sid-webapp-{}.desktop", app.id)),
        )
    }
    #[cfg(target_os = "windows")]
    {
        Some(
            dirs::data_dir()?
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join(format!("{}.lnk", web_apps::file_stem(&app.name))),
        )
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = app;
        None
    }
}

/// Writes the launcher of an app, replacing the one that was there. The path of the launcher.
pub(crate) fn create_launcher(profile: u64, app: &WebApp) -> io::Result<PathBuf> {
    let path = launcher_path(app)
        .ok_or_else(|| io::Error::other("This system has no place for launchers."))?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    write_launcher(&path, profile, app)?;
    Ok(path)
}

/// Takes the launcher of an app away, when there is one that Sid made.
pub(crate) fn remove_launcher(app: &WebApp) -> io::Result<()> {
    let Some(path) = launcher_path(app) else {
        return Ok(());
    };
    if !path.exists() || !is_ours(&path) {
        return Ok(());
    }
    if path.is_dir() {
        std::fs::remove_dir_all(&path)
    } else {
        std::fs::remove_file(&path)
    }
}

/// Whether a launcher is one Sid made, so that a file of the person's with the same name is
/// never replaced or removed.
fn is_ours(path: &Path) -> bool {
    let marker = |file: PathBuf| {
        std::fs::read_to_string(file)
            .is_ok_and(|text| text.contains("org.sid.webapp.") || text.contains("--app="))
    };
    if cfg!(target_os = "macos") {
        marker(path.join("Contents").join("Info.plist"))
    } else if cfg!(target_os = "linux") {
        marker(path.to_path_buf())
    } else {
        // A shortcut is a binary file: it is Sid's when it sits where Sid puts its own.
        path.extension().is_some_and(|extension| extension == "lnk")
    }
}

#[cfg(target_os = "macos")]
fn write_launcher(path: &Path, profile: u64, app: &WebApp) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    let executable = std::env::current_exe()?.canonicalize()?;
    let bundle = executable
        .ancestors()
        .find(|folder| {
            folder
                .extension()
                .is_some_and(|extension| extension == "app")
        })
        .ok_or_else(|| {
            io::Error::other(
                "Sid is not running from its app, so it cannot make a launcher that finds it.",
            )
        })?;
    let bundle = bundle
        .to_str()
        .ok_or_else(|| io::Error::other("Use a Unicode path for Sid."))?;
    if path.exists() {
        if !is_ours(path) {
            return Err(io::Error::other(
                "Another app with this name is already there; rename the app and try again.",
            ));
        }
        std::fs::remove_dir_all(path)?;
    }
    let contents = path.join("Contents");
    std::fs::create_dir_all(contents.join("MacOS"))?;
    // The launcher shows Sid's own icon, when the app has one to copy.
    let resources = contents.join("Resources");
    std::fs::create_dir_all(&resources)?;
    let icon = Path::new(bundle)
        .join("Contents")
        .join("Resources")
        .read_dir()
        .ok()
        .and_then(|files| {
            files.flatten().map(|file| file.path()).find(|file| {
                file.extension()
                    .is_some_and(|extension| extension == "icns")
            })
        })
        .and_then(|icon| {
            std::fs::copy(&icon, resources.join("icon.icns"))
                .ok()
                .map(|_| "icon")
        });
    std::fs::write(
        contents.join("Info.plist"),
        web_apps::launcher_plist(&app.name, &format!("org.sid.webapp.{}", app.id), icon),
    )?;
    let program = contents.join("MacOS").join("launch");
    std::fs::write(
        &program,
        web_apps::launcher_script(bundle, &app.url, profile),
    )?;
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
}

#[cfg(target_os = "linux")]
fn write_launcher(path: &Path, profile: u64, app: &WebApp) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    let executable = std::env::current_exe()?;
    let executable = executable
        .to_str()
        .ok_or_else(|| io::Error::other("Use a Unicode path for Sid."))?;
    if path.exists() && !is_ours(path) {
        return Err(io::Error::other(
            "Another launcher with this name is already there.",
        ));
    }
    let entry = web_apps::desktop_entry(
        &app.name,
        executable,
        &app.url,
        profile,
        platform_linux::APP_ID,
        &window_class(&app.id),
    );
    std::fs::write(path, entry)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(target_os = "windows")]
fn write_launcher(path: &Path, profile: u64, app: &WebApp) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    // The arguments are read like a command line: the address in quotes, and it holds no quote.
    let arguments = format!(
        "--app=\"{}\" --app-profile={profile}",
        app.url.replace('"', "%22")
    );
    platform_windows::shortcut::create(path, &executable, &arguments, &app.url, None, None)
        .map_err(io::Error::other)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn write_launcher(_path: &Path, _profile: u64, _app: &WebApp) -> io::Result<()> {
    Err(io::Error::other("This system has no launchers for apps."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> WebApp {
        let mut apps = Vec::new();
        let at = web_apps::add(&mut apps, "Work Mail", "https://mail.example.com/").unwrap();
        apps.swap_remove(at)
    }

    #[test]
    fn a_launcher_is_where_the_system_keeps_launchers_and_is_named_for_its_app() {
        let app = app();
        let path = launcher_path(&app).expect("a place for launchers");
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if cfg!(target_os = "macos") {
            assert_eq!(name, "Work Mail.app");
            assert!(path.parent().unwrap().ends_with("Applications"));
        } else if cfg!(target_os = "linux") {
            assert_eq!(name, format!("sid-webapp-{}.desktop", app.id));
        } else if cfg!(target_os = "windows") {
            assert_eq!(name, "Work Mail.lnk");
        }
    }

    #[test]
    fn a_file_of_the_persons_with_the_same_name_is_never_taken_for_a_launcher_of_ours() {
        let folder = std::env::temp_dir().join(format!("sid-webapp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let (ours, theirs) = if cfg!(target_os = "macos") {
            let make = |name: &str, text: &str| {
                let contents = folder.join(name).join("Contents");
                std::fs::create_dir_all(&contents).unwrap();
                std::fs::write(contents.join("Info.plist"), text).unwrap();
                folder.join(name)
            };
            (
                make("Ours.app", "<string>org.sid.webapp.abc</string>"),
                make("Theirs.app", "<string>com.example.theirs</string>"),
            )
        } else {
            let make = |name: &str, text: &str| {
                std::fs::write(folder.join(name), text).unwrap();
                folder.join(name)
            };
            (
                make(
                    "ours.desktop",
                    "Exec=\"/opt/sid\" \"--app=https://a.example/\"\n",
                ),
                make("theirs.desktop", "Exec=vim\n"),
            )
        };
        assert!(is_ours(&ours));
        if !cfg!(target_os = "windows") {
            assert!(!is_ours(&theirs));
        }
        // Taking away a launcher that is not Sid's changes nothing.
        let mut app = app();
        app.name = "Whatever".into();
        let _ = std::fs::remove_dir_all(&folder);
    }
}
