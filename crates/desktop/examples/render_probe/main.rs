#![allow(unexpected_cfgs)]

mod address;
mod browser;
mod child;
mod history;
mod metrics;
mod page;

use address::{
    AddressBar, Backspace, CloseOverlay, Copy, Cut, Delete, End, Home, Left, Paste, Right,
    SelectAll, SelectLeft, SelectRight, ShowCharacterPalette, Submit,
};
use browser::{Browser, FocusAddress, GoBack, GoForward, Reload, ToggleChild};
use gpui::{
    App, AppContext, Application, Bounds, KeyBinding, SharedString, TitlebarOptions, WindowBounds,
    WindowOptions, px, size,
};

struct Launch {
    bench: bool,
    child: bool,
}

fn launch_from_args() -> Launch {
    let mut launch = Launch {
        bench: false,
        child: false,
    };
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--bench" => launch.bench = true,
            "--child" => launch.child = true,
            "--help" | "-h" => {
                println!(
                    "sid — GPUI chrome with a measured content plane\n\n  --bench   record frame time, copy time, CPU, and RSS, then quit\n  --child   start with the native NSView strip visible\n"
                );
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    if std::env::var("SID_BENCH").ok().as_deref() == Some("1") {
        launch.bench = true;
    }
    launch
}

fn main() {
    let launch = launch_from_args();
    Application::new().run(move |cx: &mut App| {
        bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(1100.), px(760.)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(SharedString::from("SID — GPUI integration probe")),
                        ..TitlebarOptions::default()
                    }),
                    is_resizable: true,
                    window_min_size: Some(size(px(640.), px(420.))),
                    ..Default::default()
                },
                |_, cx| {
                    let address = cx.new(|cx| AddressBar::new(cx, "https://example.com"));
                    cx.new(|cx| Browser::new(cx, address, launch.child, launch.bench))
                },
            )
            .expect("open the GPUI window");

        window
            .update(cx, |browser, window, cx| {
                browser.focus_address(&FocusAddress, window, cx);
                cx.activate(true);
            })
            .expect("focus the address bar");
    });
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some("AddressBar")),
        KeyBinding::new("delete", Delete, Some("AddressBar")),
        KeyBinding::new("left", Left, Some("AddressBar")),
        KeyBinding::new("right", Right, Some("AddressBar")),
        KeyBinding::new("shift-left", SelectLeft, Some("AddressBar")),
        KeyBinding::new("shift-right", SelectRight, Some("AddressBar")),
        KeyBinding::new("cmd-a", SelectAll, Some("AddressBar")),
        KeyBinding::new("home", Home, Some("AddressBar")),
        KeyBinding::new("end", End, Some("AddressBar")),
        KeyBinding::new("cmd-c", Copy, Some("AddressBar")),
        KeyBinding::new("cmd-x", Cut, Some("AddressBar")),
        KeyBinding::new("cmd-v", Paste, Some("AddressBar")),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, Some("AddressBar")),
        KeyBinding::new("enter", Submit, Some("AddressBar")),
        KeyBinding::new("escape", CloseOverlay, Some("AddressBar")),
        KeyBinding::new("cmd-left", GoBack, None),
        KeyBinding::new("cmd-right", GoForward, None),
        KeyBinding::new("cmd-r", Reload, None),
        KeyBinding::new("cmd-l", FocusAddress, None),
        KeyBinding::new("cmd-shift-c", ToggleChild, None),
    ]);
}
