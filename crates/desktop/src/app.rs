pub(crate) mod account;
pub(crate) mod ask_anywhere;
pub(crate) mod bench;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) mod capture;
mod clear_on_exit;
pub(crate) mod command_line;
#[cfg(unix)]
pub(crate) mod control;
pub(crate) mod crash_reports;
pub(crate) mod default_browser;
// The Dock's menu of Sid's icon: macOS has one; its lines are tested on every host.
#[cfg(any(target_os = "macos", test))]
mod dock_menu;
pub(crate) mod hold_quit;
pub(crate) mod hutchpet;
pub(crate) mod media;
pub(crate) mod notifications;
pub(crate) mod passkeys;
pub(crate) mod permission_guide;
pub(crate) mod policy;
mod runtime_preferences;
pub(crate) mod share;
pub(crate) mod system_pane;
// The Windows handle of a window, the jump list and the taskbar's download bar: tested on every
// host, used on Windows.
#[cfg(any(target_os = "windows", test))]
pub(crate) mod hwnd;
#[cfg(any(target_os = "windows", test))]
mod jump_list;
#[cfg(any(target_os = "windows", test))]
pub(crate) mod taskbar;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux", test))]
mod tray;

pub(crate) use runtime_preferences::RuntimeSettings;

mod browser;
mod front;
mod instance;
pub(crate) mod ip_protection;
mod lifecycle;
mod onboarding;
mod profile_state;
pub(crate) mod proxy;
pub(crate) mod report;
pub(crate) mod schedules;
pub(crate) mod shields;
mod threats;
pub(crate) mod tor;
pub(crate) mod updates;
pub(crate) mod web_apps;
pub(crate) mod window_buttons;

pub(crate) use lifecycle::request_quit;
use lifecycle::{install_close_handler, poll_engine};

pub(crate) use browser::other_profile_tabs;
pub(crate) use browser::{
    Opening, WindowProfile, import_profile_data, new_browser_window, open_browser,
    open_new_profile, open_transfer_window, open_window_count, open_window_with_tabs, profile_is_open, under_menu_bar,
};
pub(crate) use profile_state::ProfileWindow;

/// The application id of a window on Linux: the desktop file's id, which Wayland calls the
/// `app_id` and X11 the window class. With it the desktop shows Sid's icon and groups the windows
/// under Sid's launcher. Other systems have no use for one.
pub(crate) fn linux_app_id() -> Option<String> {
    cfg!(target_os = "linux").then(|| platform_linux::APP_ID.to_owned())
}

use std::{collections::HashMap, env, io, path::PathBuf, rc::Weak, sync::mpsc};

use browser_core::ProfileDirectory;
use engine_cef::{Runtime, Startup};
use gpui::{
    App, AppContext as _, Application, Bounds, DisplayId, Global, TitlebarOptions, WindowBounds,
    WindowHandle, WindowOptions, px, size,
};

use crate::{
    agent_settings::AgentHub,
    icons::Icons,
    keymap,
    profile_picker::{PickerMode, ProfilePicker},
    window::BrowserWindow,
};

struct Profiles {
    root: PathBuf,
    directory: ProfileDirectory,
    runtime: Runtime,
    windows: HashMap<u64, Vec<WindowHandle<BrowserWindow>>>,
    stores: HashMap<u64, Weak<profile_state::ProfileStore>>,
    picker: Option<WindowHandle<ProfilePicker>>,
    onboarding: Option<WindowHandle<onboarding::Onboarding>>,
}

impl Global for Profiles {}

pub(crate) fn directory(cx: &App) -> &ProfileDirectory {
    &cx.global::<Profiles>().directory
}

/// Where a profile keeps its files.
pub(crate) fn profile_folder(id: u64, cx: &App) -> PathBuf {
    let root = &cx.global::<Profiles>().root;
    if id == 0 {
        root.clone()
    } else {
        root.join("profiles").join(id.to_string())
    }
}

pub(crate) fn engine_log_path(cx: &App) -> PathBuf {
    cx.global::<Profiles>().runtime.log_path()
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
    // The taskbar groups Sid's windows, and keeps its jump list, under this id; it has to be set
    // before the first window exists.
    #[cfg(target_os = "windows")]
    if let Err(error) = platform_windows::app_id::set_process_app_id() {
        eprintln!("Sid: could not set the Windows application id: {error}");
    }
    // Read before any thread starts: after that, the local offset cannot be read soundly.
    if let Ok(offset) = time::UtcOffset::current_local_offset() {
        sid_harness::prompt::set_utc_offset(i64::from(offset.whole_seconds()));
        crate::window::set_local_offset(offset);
    }
    let root = data_dir()?;
    // A panic leaves its message and its stack in the data folder; nobody reads the standard error
    // of an app started from the Finder.
    crate::panic_log::install(&root);
    // Before the data folder is read or CEF starts: a Sid already running here takes the launch.
    let Some((_instance, launches)) = instance::claim(&root) else {
        return Ok(0);
    };
    let crash_reports = crash_reports::CrashStore::begin(&root);
    let directory = ProfileDirectory::load(&root.join("profiles.json"), default_profile_name())?;
    let engine_settings = RuntimeSettings::load(root.join("engine.json"))?;
    let agent = AgentHub::open(&root, directory.last_used)?;
    // A benchmark's Sid has an empty data folder: it uses the model keys saved in the person's own Sid, so they are
    // entered once.
    if bench::requested().is_some()
        && let Ok(own) = own_data_dir()
    {
        agent.lend_keys(own.join(".env"));
    }
    let launch = command_line::Launch::parse(env::args().skip(1));
    // Windows cannot move a folder that is a process's working directory. Sid started from the
    // Start menu works in its install folder, and so would every program it opens, which would
    // hold an update back while one of them runs. All that reads the working folder has by now.
    #[cfg(target_os = "windows")]
    crate::update::leave_install_folder();
    // Windows: GPUI would end the message loop with the last window, before Sid has shut its
    // engine down, cleared what is cleared on exit and started a waiting update. Sid quits itself.
    #[cfg(target_os = "windows")]
    gpui::keep_running_without_windows();
    let app = Application::new().with_assets(Icons);
    let (opened, incoming_urls) = mpsc::channel();
    app.on_open_urls(move |addresses| {
        let _ = opened.send(addresses);
    });
    #[cfg(target_os = "macos")]
    app.on_reopen(|cx| {
        if cx
            .try_global::<Profiles>()
            .is_none_or(|state| state.runtime.is_quitting())
        {
            return;
        }
        if cx.windows().is_empty() {
            if let Err(error) = command_line::Launch::default().open(cx) {
                eprintln!("SID: could not reopen the browser: {error}");
            }
            return;
        }
        // Sid's windows show, as Chrome's do: one that macOS took out of every Space comes back
        // (on 2026-12-20 the click did nothing while Sid's windows were in none), and the browser
        // window worked in last comes to the front.
        engine_cef::bring_back_lost_windows();
        dock_menu::bring_worked_in_last_to_front(cx);
    });
    let (send, receive) = mpsc::channel();
    app.run(move |cx: &mut App| {
        // The system asking Sid to quit (the Dock's menu, a log out) is an exit that was asked for.
        cx.on_app_quit(|_| {
            crate::panic_log::quitting();
            std::future::ready(())
        })
        .detach();
        let runtime = match Runtime::start_with_preferences(
            startup,
            &root.join("chromium"),
            engine_settings.preferences(),
        ) {
            Ok(runtime) => runtime,
            Err(error) => {
                let _ = send.send(error);
                cx.quit();
                return;
            }
        };
        #[cfg(target_os = "macos")]
        if let Err(error) = engine_cef::set_window_capture_excluded(
            engine_settings.preferences().exclude_from_capture,
        ) {
            eprintln!("Sid: could not restore the window capture preference: {error}");
        }
        crate::locale::init(engine_settings.preferences().ui_language);
        // Settings is drawn in Figtree, which comes with Sid (`design_tokens::text`).
        if let Err(error) = design_tokens::text::install(cx) {
            eprintln!("Sid: could not load Figtree, so Settings uses the system's face: {error}");
        }
        // The agent's harness says its words in the person's language and logs where Sid logs.
        sid_harness::words::set(sid_harness::words::Words {
            sentence: crate::locale::t,
            phrase: crate::locale::phrase,
            diagnostic: engine_cef::diagnostic,
        });
        crate::chrome::motion::refresh(engine_settings.preferences().reduce_motion);
        crate::shortcuts::load(&root);
        engine_cef::set_custom_shortcuts(crate::shortcuts::engine_overrides());
        cx.set_global(engine_settings);
        cx.set_global(agent);
        keymap::install(cx);
        agent_home::install_keymap(cx);
        let show_picker = directory.show_on_startup && launch.is_empty();
        let pump = runtime.message_pump();
        cx.set_global(Profiles {
            root,
            directory,
            runtime,
            windows: HashMap::new(),
            stores: HashMap::new(),
            picker: None,
            onboarding: None,
        });
        proxy::start(cx);
        ip_protection::start(cx);
        shields::start(cx);
        threats::start(cx);
        updates::start(cx);
        crash_reports::start(crash_reports, cx);
        schedules::start(cx);
        tor::start(cx);
        hutchpet::start(cx);
        #[cfg(unix)]
        {
            let data = cx.global::<Profiles>().root.clone();
            control::ControlHub::install(&data, cx);
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        tray::install(cx);
        #[cfg(target_os = "macos")]
        dock_menu::install(cx);
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        instance::keeper::keep_running(cx);
        cx.spawn(async move |cx| poll_engine(pump, incoming_urls, launches, cx).await)
            .detach();
        cx.on_window_closed(|cx| {
            let open = cx.windows();
            let profiles = cx.global_mut::<Profiles>();
            profiles.windows.retain(|_, windows| {
                windows.retain(|window| open.contains(&(*window).into()));
                !windows.is_empty()
            });
            profiles.stores.retain(|_, store| store.strong_count() > 0);
            if profiles
                .picker
                .is_some_and(|window| !open.contains(&window.into()))
            {
                profiles.picker = None;
            }
            if profiles
                .onboarding
                .is_some_and(|window| !open.contains(&window.into()))
            {
                profiles.onboarding = None;
            }
            if open.is_empty() && !cx.global::<RuntimeSettings>().preferences().background_apps {
                request_quit(cx);
            }
        })
        .detach();
        let result = if show_picker {
            open_picker(PickerMode::List, browser_core::Theme::System, None, cx)
        } else {
            launch.open(cx)
        };
        if let Err(error) = result {
            let _ = send.send(error);
            request_quit(cx);
            return;
        }
        // A Sid started for a benchmark does its one task now that its window is asked for.
        bench::start(cx);
        cx.activate(true);
    });
    receive.try_recv().map_or(Ok(0), Err)
}

/// Shows the profile picker, in its window if it has one, or in a new one on `display` (the one
/// of the window that asked for it, so that it is not on another screen than the person's; the
/// main one when there is none).
pub(crate) fn open_picker(
    mode: PickerMode,
    theme: browser_core::Theme,
    display: Option<DisplayId>,
    cx: &mut App,
) -> io::Result<()> {
    let picker = cx.global::<Profiles>().picker;
    if let Some(picker) = picker
        && picker
            .update(cx, |picker, window, cx| {
                picker.set_theme(theme);
                picker.show(mode, window, cx);
                front::bring_to_front(window);
            })
            .is_ok()
    {
        engine_cef::diagnostic("profiles", "the picker is open: brought to the front");
        cx.activate(true);
        return Ok(());
    }
    let picker = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    display,
                    size(px(920.), px(710.)),
                    cx,
                ))),
                display_id: display,
                titlebar: Some(TitlebarOptions {
                    title: Some("Sid Profiles".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(480.), px(430.))),
                app_id: linux_app_id(),
                ..Default::default()
            },
            |window, cx| {
                #[cfg(target_os = "windows")]
                capture::apply_new_window(window, cx);
                install_close_handler(window, cx, |_| {});
                cx.new(|cx| ProfilePicker::new(mode, theme, window, cx))
            },
        )
        .map_err(io::Error::other)?;
    cx.global_mut::<Profiles>().picker = Some(picker);
    engine_cef::diagnostic("profiles", "the picker opened in a window of its own");
    // The window that asked for it may be a page's window, which is ordered over Sid's own and
    // has the keyboard: bring the picker to the front now that the click is handled, and once
    // more a moment later, in case that window took the front back while it was handled.
    let _ = picker.update(cx, |_, window, _| front::bring_to_front(window));
    cx.activate(true);
    cx.spawn(async move |cx| {
        gpui::Timer::after(std::time::Duration::from_millis(120)).await;
        let _ = picker.update(cx, |_, window, _| front::bring_to_front(window));
    })
    .detach();
    Ok(())
}

pub(crate) fn data_dir() -> io::Result<PathBuf> {
    match env::var_os("SID_DATA_DIR") {
        Some(path) => Ok(path.into()),
        None => own_data_dir(),
    }
}

/// The person's own data folder, which `SID_DATA_DIR` stands in for.
fn own_data_dir() -> io::Result<PathBuf> {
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
    #[cfg(target_os = "windows")]
    capture::apply_new_window(window, cx);
    let weak = cx.weak_entity();
    install_close_handler(window, cx, move |cx| {
        let quitting = cx.global::<Profiles>().runtime.is_quitting();
        let _ = weak.update(cx, |browser, cx| browser.prepare_to_close(quitting, cx));
    });
}
