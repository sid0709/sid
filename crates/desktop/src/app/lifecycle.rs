use std::{
    rc::Rc,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use engine_cef::MessagePump;
use gpui::{App, AsyncApp, Timer, Window};

use super::{Profiles, command_line::Launch, directory, open_browser};
use crate::{agent_settings::AgentHub, window::BrowserWindow};

#[track_caller]
pub(crate) fn request_quit(cx: &App) {
    crate::panic_log::quitting();
    if let Some(profiles) = cx.try_global::<Profiles>() {
        profiles.runtime.request_quit();
    } else {
        cx.quit();
    }
}

pub(super) async fn poll_engine(
    pump: MessagePump,
    incoming_urls: Receiver<Vec<String>>,
    launches: Receiver<Launch>,
    cx: &mut AsyncApp,
) {
    loop {
        // CEF's work runs when CEF says it is due, else 30 times a second (`pump_schedule.rs`).
        pump.rest(Timer::after).await;
        if pump.quit_requested() {
            break;
        }
        // CEF may deliver AppKit callbacks while pumping, outside the GPUI borrow.
        pump.run();
        if super::ask_anywhere::pressed() {
            let _ = cx.update(super::ask_anywhere::toggle);
        }
        // An address of Sid's own that a launcher of a web app hands over (macOS) is the app to
        // open and its profile; the rest are links to open as tabs.
        let mut apps = Vec::new();
        let addresses: Vec<_> = incoming_urls
            .try_iter()
            .flatten()
            .filter_map(|address| {
                if let Some(app) = browser_core::web_apps::from_launch_address(&address) {
                    apps.push(app);
                    return None;
                }
                browser_core::web_address(&address)
            })
            .collect();
        for (address, profile) in apps {
            let _ = cx.update(|cx| {
                if let Err(error) = super::web_apps::launch(profile, &address, cx) {
                    eprintln!("Sid: could not open the app: {error}");
                }
            });
        }
        if !addresses.is_empty() {
            let _ = cx.update(|cx| {
                let id = directory(cx).last_used;
                if let Err(error) = open_browser(Some(id), addresses, cx) {
                    eprintln!("Sid: could not open the link: {error}");
                }
            });
        }
        for launch in launches.try_iter() {
            let _ = cx.update(|cx| {
                if let Err(error) = launch.open(cx) {
                    eprintln!("Sid: could not open the window: {error}");
                }
            });
        }
        // What other programs asked, when the person lets them use Sid.
        #[cfg(unix)]
        let _ = cx.update(super::control::poll);
        // What the person chose in the notification-area icon's menu.
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        let _ = cx.update(super::tray::poll);
        // What the person chose in the Dock's menu of Sid's icon, and that menu's lines.
        #[cfg(target_os = "macos")]
        let _ = cx.update(super::dock_menu::poll);
        // The taskbar button's jump list follows the last-used profile's closed tabs.
        #[cfg(target_os = "windows")]
        let _ = cx.update(super::jump_list::poll);
    }
    // A launch now goes unconfirmed, so it starts on its own once this Sid has quit.
    drop(launches);
    #[cfg(target_os = "macos")]
    let _ = cx.update(super::tray::uninstall);
    let _ = cx.update(|cx| {
        for store in cx
            .global::<Profiles>()
            .stores
            .values()
            .filter_map(std::rc::Weak::upgrade)
        {
            store.stop_history_capture();
        }
    });
    let _ = cx.update(super::updates::before_quit);
    let _ = cx.update(close_windows);
    let _ = cx.update(|cx| cx.global::<AgentHub>().flush());
    // Windows: the update helper starts before the engine is shut down, so that a fault there does
    // not cost the update (the helper waits for this process to end either way). A shutdown that
    // hangs is ended rather than left holding the lock that keeps a second Sid out.
    #[cfg(windows)]
    {
        crate::update::apply_on_exit();
        platform_windows::shutdown::end_process_after(Duration::from_secs(60));
    }
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        pump.run();
        if pump.finish_shutdown(Instant::now() >= deadline) {
            break;
        }
        Timer::after(Duration::from_millis(10)).await;
    }
    // Chromium has let go of its files.
    let _ = cx.update(|cx| super::clear_on_exit::clear(cx));
    // An update fetched in the background goes in place once this process is gone.
    crate::update::apply_on_exit();
    let _ = cx.update(|cx| cx.quit());
}

fn close_windows(cx: &mut App) {
    crate::vault::flush_all(cx);
    for handle in cx.windows() {
        if let Some(browser) = handle.downcast::<BrowserWindow>() {
            let _ = browser.update(cx, |browser, window, cx| {
                browser.prepare_to_close(true, cx);
                window.remove_window();
            });
        } else {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
    }
}

pub(super) fn install_close_handler(
    window: &Window,
    cx: &App,
    prepare: impl Fn(&mut App) + 'static,
) {
    let prepare = Rc::new(prepare);
    window.on_window_should_close(cx, move |window, cx| {
        let prepare = prepare.clone();
        // Return to AppKit before removing the GPUI window.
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
