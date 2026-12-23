//! Sid's menu bar item on macOS and notification-area icon on Windows and Linux. On macOS the
//! item is visible whenever Sid runs. On Windows and Linux it follows the background apps setting.
//! The platform implementations collect selections and the engine loop dispatches their commands.
//!
//! On Linux an icon needs a desktop that shows one (KDE Plasma, GNOME with the AppIndicator
//! extension, Xfce, Cinnamon, MATE, Budgie and others). Without one the setting does nothing, so
//! the last window still quits Sid rather than leaving it running where nobody can reach it.
#![cfg_attr(not(any(target_os = "windows", target_os = "linux")), allow(dead_code))]

#[cfg(target_os = "macos")]
mod macos;

use std::cell::Cell;

use gpui::{App, Global};

use super::{
    Profiles, RuntimeSettings,
    command_line::{Launch, NEW_PRIVATE_WINDOW, NEW_WINDOW},
};
use crate::{locale::t, window::BrowserWindow};

/// The icon used in the Windows and Linux notification areas: on Windows the sloth without the tile, as on
/// SID.exe (`assets/icon/AppIcon-Windows.svg`), elsewhere the tile.
#[cfg(target_os = "windows")]
const ICON: &[u8] = include_bytes!("../../../../assets/icon/AppIcon-Windows-64.png");
#[cfg(not(target_os = "windows"))]
const ICON: &[u8] = include_bytes!("../../../../assets/icon/AppIcon-64.png");

/// What choosing a line of the menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    /// Bring a window forward, or open one when there is none.
    Open,
    NewWindow,
    NewPrivateWindow,
    Settings,
    Quit,
}

/// One line of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    Item {
        id: u32,
        command: Command,
        label: &'static str,
    },
    Separator,
}

/// The menu: what to open, Settings, and Quit. A private window is offered only where the
/// organization's policy allows one.
fn menu(private_windows: bool) -> Vec<Line> {
    let mut commands = vec![
        (Command::Open, t("Open Sid")),
        (Command::NewWindow, t("New Window")),
    ];
    if private_windows {
        commands.push((Command::NewPrivateWindow, t("New Private Window")));
    }
    let mut lines = Vec::new();
    for (index, (command, label)) in commands.into_iter().enumerate() {
        lines.push(Line::Item {
            id: index as u32 + 1,
            command,
            label,
        });
    }
    let next = lines.len() as u32 + 1;
    lines.push(Line::Separator);
    lines.push(Line::Item {
        id: next,
        command: Command::Settings,
        label: t("Settings…"),
    });
    lines.push(Line::Separator);
    lines.push(Line::Item {
        id: next + 1,
        command: Command::Quit,
        label: t("Quit Sid"),
    });
    lines
}

/// What the person did with the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    /// A click on the icon itself.
    Activate,
    /// A line of the menu, by its id.
    Menu(u32),
}

/// What an event asks for: a click is Open, a menu id is that line's command.
fn command_for(lines: &[Line], heard: Heard) -> Option<Command> {
    match heard {
        Heard::Activate => Some(Command::Open),
        Heard::Menu(chosen) => lines.iter().find_map(|line| match line {
            Line::Item { id, command, .. } if *id == chosen => Some(*command),
            _ => None,
        }),
    }
}

/// The icon's pixels, not premultiplied: width, height and RGBA bytes.
fn picture() -> Option<(u32, u32, Vec<u8>)> {
    let image = image::load_from_memory_with_format(ICON, image::ImageFormat::Png).ok()?;
    let pixels = image.to_rgba8();
    Some((pixels.width(), pixels.height(), pixels.into_raw()))
}

/// The Windows tray's description of the menu.
fn windows_config(
    tooltip: &str,
    (width, height, rgba): (u32, u32, Vec<u8>),
    lines: &[Line],
) -> platform_windows::tray::Config {
    use platform_windows::tray::{Config, Entry, Icon};
    Config {
        tooltip: tooltip.to_owned(),
        icon: Icon {
            width,
            height,
            rgba,
        },
        menu: lines
            .iter()
            .map(|line| match line {
                Line::Item { id, label, .. } => Entry::Item {
                    id: *id,
                    label: (*label).to_owned(),
                    enabled: true,
                },
                Line::Separator => Entry::Separator,
            })
            .collect(),
    }
}

/// The Linux tray's description of the menu.
fn linux_config(
    title: &str,
    (width, height, rgba): (u32, u32, Vec<u8>),
    lines: &[Line],
) -> platform_linux::tray::Config {
    use platform_linux::tray::{Config, Entry, Icon};
    Config {
        title: title.to_owned(),
        icon: Icon {
            width,
            height,
            rgba,
        },
        menu: lines
            .iter()
            .map(|line| match line {
                Line::Item { id, label, .. } => Entry::Item {
                    id: *id,
                    label: (*label).to_owned(),
                    enabled: true,
                },
                Line::Separator => Entry::Separator,
            })
            .collect(),
    }
}

/// The icon of this system, while it is shown. Dropping it removes the icon.
#[allow(dead_code)]
enum Native {
    #[cfg(target_os = "macos")]
    Mac(macos::Tray),
    Windows(platform_windows::tray::Tray),
    Linux(platform_linux::tray::Tray),
}

impl Native {
    /// What the person did since the last look.
    fn heard(&self) -> Vec<Heard> {
        match self {
            #[cfg(target_os = "macos")]
            Self::Mac(tray) => tray.take_selection().map(Heard::Menu).into_iter().collect(),
            Self::Windows(tray) => tray
                .events()
                .try_iter()
                .map(|event| match event {
                    platform_windows::tray::Event::Activate => Heard::Activate,
                    platform_windows::tray::Event::Menu(id) => Heard::Menu(id),
                })
                .collect(),
            Self::Linux(tray) => tray
                .events()
                .try_iter()
                .map(|event| match event {
                    platform_linux::tray::Event::Activate => Heard::Activate,
                    platform_linux::tray::Event::Menu(id) => Heard::Menu(id),
                })
                .collect(),
        }
    }
}

/// Shows the icon of this system, or says why it cannot.
#[cfg(target_os = "macos")]
fn show(lines: &[Line]) -> Result<Native, String> {
    macos::Tray::new(lines).map(Native::Mac)
}

#[cfg(not(target_os = "macos"))]
fn show(lines: &[Line]) -> Result<Native, String> {
    let picture = picture().ok_or("The tray icon could not be read.")?;
    show_native(picture, lines)
}

#[cfg(target_os = "windows")]
fn show_native(picture: (u32, u32, Vec<u8>), lines: &[Line]) -> Result<Native, String> {
    platform_windows::tray::Tray::new(windows_config("Sid", picture, lines))
        .map(Native::Windows)
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "linux")]
fn show_native(picture: (u32, u32, Vec<u8>), lines: &[Line]) -> Result<Native, String> {
    platform_linux::tray::Tray::new(linux_config("Sid", picture, lines))
        .map(Native::Linux)
        .map_err(|error| error.to_string())
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn show_native(_picture: (u32, u32, Vec<u8>), _lines: &[Line]) -> Result<Native, String> {
    Err("There is no notification area on this system.".to_owned())
}

/// Whether something will show an icon: always on Windows (the shell has the notification area),
/// and on Linux only where a StatusNotifierWatcher is running.
#[cfg(target_os = "linux")]
fn host_available() -> bool {
    platform_linux::tray::is_available()
}

#[cfg(not(target_os = "linux"))]
fn host_available() -> bool {
    true
}

struct State {
    running: Option<(Native, Vec<Line>)>,
    /// Whether an icon can be shown, asked once each time the setting is turned on.
    host: Cell<Option<bool>>,
}

impl Global for State {}

/// Whether to show the icon. On Windows and Linux the background-app keeper also follows this.
pub(super) fn wanted(cx: &App) -> bool {
    let Some(state) = cx.try_global::<State>() else {
        return false;
    };
    let on = (cfg!(target_os = "macos")
        || cx.global::<RuntimeSettings>().preferences().background_apps)
        && !cx.global::<Profiles>().runtime.is_quitting();
    if !on {
        state.host.set(None);
        return false;
    }
    match state.host.get() {
        Some(host) => host,
        None => {
            let host = host_available();
            state.host.set(Some(host));
            host
        }
    }
}

/// Installs the icon and follows changes to the background apps setting.
pub(super) fn install(cx: &mut App) {
    cx.set_global(State {
        running: None,
        host: Cell::new(None),
    });
    sync(cx);
    cx.observe_global::<RuntimeSettings>(sync).detach();
}

#[cfg(target_os = "macos")]
pub(super) fn uninstall(cx: &mut App) {
    cx.global_mut::<State>().running = None;
}

fn sync(cx: &mut App) {
    let wanted = wanted(cx);
    let shown = cx
        .try_global::<State>()
        .is_some_and(|state| state.running.is_some());
    match (wanted, shown) {
        (true, false) => {
            let private = cx
                .global::<RuntimeSettings>()
                .policy()
                .policy
                .allows_incognito();
            let lines = menu(private);
            match show(&lines) {
                Ok(native) => cx.global_mut::<State>().running = Some((native, lines)),
                Err(error) => eprintln!("Sid: could not show the notification-area icon: {error}"),
            }
        }
        (false, true) => cx.global_mut::<State>().running = None,
        _ => {}
    }
}

/// Reads what the person did with the icon since the last look and carries it out. Called from
/// the engine loop, a hundred times a second.
pub(super) fn poll(cx: &mut App) {
    let commands: Vec<Command> = cx
        .try_global::<State>()
        .and_then(|state| state.running.as_ref())
        .map(|(native, lines)| {
            native
                .heard()
                .into_iter()
                .filter_map(|heard| command_for(lines, heard))
                .collect()
        })
        .unwrap_or_default();
    for command in commands {
        run(command, cx);
    }
}

fn run(command: Command, cx: &mut App) {
    #[cfg(target_os = "macos")]
    if command != Command::Quit {
        cx.activate(true);
    }
    let launch = match command {
        Command::Open => return open(cx),
        Command::NewWindow => Launch::parse([NEW_WINDOW.to_owned()]),
        Command::NewPrivateWindow => Launch::parse([NEW_PRIVATE_WINDOW.to_owned()]),
        Command::Settings => Launch::parse(["sid://settings".to_owned()]),
        Command::Quit => return super::request_quit(cx),
    };
    if let Err(error) = launch.open(cx) {
        eprintln!("Sid: could not open the window: {error}");
    }
}

/// Brings a browser window forward, or opens one (restoring the last session) when none is open.
fn open(cx: &mut App) {
    let window = cx
        .windows()
        .into_iter()
        .find_map(|handle| handle.downcast::<BrowserWindow>());
    if let Some(window) = window {
        let _ = window.update(cx, |_, window, _| super::front::bring_to_front(window));
    } else if let Err(error) = Launch::default().open(cx) {
        eprintln!("Sid: could not open the window: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(lines: &[Line]) -> Vec<u32> {
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Item { id, .. } => Some(*id),
                Line::Separator => None,
            })
            .collect()
    }

    #[test]
    fn the_menu_opens_windows_settings_and_quits() {
        let lines = menu(true);
        let commands: Vec<_> = lines
            .iter()
            .filter_map(|line| match line {
                Line::Item { command, .. } => Some(*command),
                Line::Separator => None,
            })
            .collect();
        assert_eq!(
            commands,
            [
                Command::Open,
                Command::NewWindow,
                Command::NewPrivateWindow,
                Command::Settings,
                Command::Quit
            ]
        );
        assert_eq!(
            lines.first().map(|line| matches!(line, Line::Item { .. })),
            Some(true)
        );
        assert!(matches!(
            lines.last(),
            Some(Line::Item {
                command: Command::Quit,
                ..
            })
        ));
    }

    #[test]
    fn a_policy_that_forbids_private_windows_removes_that_line() {
        let lines = menu(false);
        assert!(!lines.iter().any(|line| matches!(
            line,
            Line::Item {
                command: Command::NewPrivateWindow,
                ..
            }
        )));
        assert_eq!(ids(&lines), [1, 2, 3, 4]);
    }

    #[test]
    fn menu_ids_are_unique_and_never_zero() {
        for private in [true, false] {
            let mut seen = ids(&menu(private));
            let count = seen.len();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), count);
            assert!(seen.iter().all(|id| *id >= 1));
        }
    }

    #[test]
    fn a_click_opens_and_a_menu_id_runs_its_line() {
        let lines = menu(true);
        assert_eq!(command_for(&lines, Heard::Activate), Some(Command::Open));
        for line in &lines {
            if let Line::Item { id, command, .. } = line {
                assert_eq!(command_for(&lines, Heard::Menu(*id)), Some(*command));
            }
        }
        assert_eq!(command_for(&lines, Heard::Menu(99)), None);
    }

    #[test]
    fn the_icon_is_a_square_of_rgba_pixels() {
        let (width, height, rgba) = picture().expect("the bundled icon decodes");
        assert_eq!((width, height), (64, 64));
        assert_eq!(rgba.len(), 64 * 64 * 4);
        // A tile with rounded corners: the corner is clear, the middle is not.
        assert_eq!(rgba[3], 0);
        let middle = ((32 * 64 + 32) * 4) as usize;
        assert_eq!(rgba[middle + 3], 255);
    }

    #[test]
    fn the_windows_description_is_one_the_tray_accepts() {
        let lines = menu(true);
        let config = windows_config("Sid", picture().unwrap(), &lines)
            .validated()
            .expect("a valid configuration");
        assert_eq!(config.menu.len(), lines.len());
        assert_eq!(config.tooltip, "Sid");
    }

    #[test]
    fn the_linux_description_follows_the_same_menu() {
        let lines = menu(true);
        let config = linux_config("Sid", picture().unwrap(), &lines);
        assert_eq!(config.menu.len(), lines.len());
        assert_eq!(config.icon.rgba.len(), 64 * 64 * 4);
        let labels: Vec<_> = config
            .menu
            .iter()
            .filter_map(|entry| match entry {
                platform_linux::tray::Entry::Item { label, .. } => Some(label.as_str()),
                platform_linux::tray::Entry::Separator => None,
            })
            .collect();
        assert_eq!(
            labels,
            [
                "Open Sid",
                "New Window",
                "New Private Window",
                "Settings…",
                "Quit Sid"
            ]
        );
    }
}
