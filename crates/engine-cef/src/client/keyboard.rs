use std::sync::OnceLock;

use browser_core::{BrowserShortcut, EngineEvent, KeyChord};
use cef::{
    Browser, ImplBrowser as _, ImplKeyboardHandler, KeyEvent, KeyEventType, KeyboardHandler,
    WrapKeyboardHandler, rc::Rc as _, sys::cef_event_flags_t as Flags, wrap_keyboard_handler,
};

use super::Events;

pub(super) fn new(events: Events) -> KeyboardHandler {
    Keyboard::new(events)
}

/// The keys the person chose for commands, set once at launch.
static CUSTOM: OnceLock<Vec<(KeyChord, BrowserShortcut)>> = OnceLock::new();

/// Sets the person's keys for commands in pages until Sid quits. A changed command no longer
/// answers its default keys there.
pub fn set_custom_shortcuts(custom: Vec<(KeyChord, BrowserShortcut)>) {
    let _ = CUSTOM.set(custom);
}

/// The command the person's own keys give, or `None` when the press is not one of them, and
/// whether the default command of this press was moved to other keys.
fn custom(event: &KeyEvent, default: Option<BrowserShortcut>) -> Option<Option<BrowserShortcut>> {
    let custom = CUSTOM.get()?;
    let down = |flag: Flags| event.modifiers & flag.0 != 0;
    let pressed = KeyChord {
        code: event.windows_key_code,
        command: down(Flags::EVENTFLAG_COMMAND_DOWN),
        control: down(Flags::EVENTFLAG_CONTROL_DOWN),
        alt: down(Flags::EVENTFLAG_ALT_DOWN),
        shift: down(Flags::EVENTFLAG_SHIFT_DOWN),
    };
    if let Some((_, shortcut)) = custom.iter().find(|(chord, _)| *chord == pressed) {
        return Some(Some(*shortcut));
    }
    let moved = default.is_some_and(|default| {
        custom.iter().any(|(_, shortcut)| {
            std::mem::discriminant(shortcut) == std::mem::discriminant(&default)
        })
    });
    moved.then_some(None)
}

wrap_keyboard_handler! {
    struct Keyboard { events: Events }
    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: *mut u8,
            _is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            let (Some(browser), Some(event)) = (browser, event) else { return 0 };
            let loading = browser.is_loading() == 1;
            let default = shortcut(event, loading, cfg!(target_os = "macos"));
            let chosen = if matches!(event.type_, KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN) {
                custom(event, default).unwrap_or(default)
            } else {
                default
            };
            let Some(shortcut) = chosen else { return 0 };
            self.events.send(EngineEvent::Shortcut(self.events.id(), shortcut));
            1
        }
    }
}

fn shortcut(event: &KeyEvent, loading: bool, mac: bool) -> Option<BrowserShortcut> {
    if !matches!(
        event.type_,
        KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN
    ) {
        return None;
    }
    let down = |flag: Flags| event.modifiers & flag.0 != 0;
    let shift = down(Flags::EVENTFLAG_SHIFT_DOWN);
    let control = down(Flags::EVENTFLAG_CONTROL_DOWN);
    let command = down(Flags::EVENTFLAG_COMMAND_DOWN);
    let alt = down(Flags::EVENTFLAG_ALT_DOWN);
    let primary = if mac { command } else { control };

    use BrowserShortcut::*;
    // CEF reports Chromium's virtual key for both windowed platforms.
    match (
        event.windows_key_code,
        primary,
        control,
        command,
        alt,
        shift,
    ) {
        (0x76, false, false, false, false, false) if !down(Flags::EVENTFLAG_IS_REPEAT) => {
            Some(CaretBrowsing)
        }
        (0x09, _, true, false, false, false) => Some(NextTab),
        (0x09, _, true, false, false, true) => Some(PreviousTab),
        (0x53, true, true, true, false, false) if mac => Some(TabSidebar),
        (0x53, true, true, false, false, true) if !mac => Some(TabSidebar),
        (0x25, false, false, false, true, false) => Some(Back),
        (0x27, false, false, false, true, false) => Some(Forward),
        (0x1b, false, false, false, false, false) if loading => Some(Stop),
        (0x1b, false, false, false, false, true) => Some(TaskManager),
        // F5 reloads, and with Ctrl or Shift without the cache, on Windows and Linux.
        (0x74, _, false, false, false, false) if !mac => Some(Reload),
        (0x74, _, true, false, false, false) | (0x74, _, false, false, false, true) if !mac => {
            Some(HardReload)
        }
        // View source is ⌥⌘U on macOS, where ⌘U underlines in editors.
        (0x55, true, false, true, true, false) if mac => Some(ViewSource),
        (code, true, _, _, false, shift) if control != command => match (code, shift) {
            (0x4c, false) => Some(Address),
            (0x4c, true) => Some(Lasso),
            (0x45, true) => Some(SelectText),
            (0x4a, true) => Some(Autofill),
            (0x4e, false) => Some(NewWindow),
            (0x4e, true) => Some(Incognito),
            (0x46, false) => Some(Find),
            (0xbb, _) | (0x6b, false) => Some(ZoomIn),
            (0xbd, false) | (0x6d, false) => Some(ZoomOut),
            (0x30, false) | (0x60, false) => Some(ResetZoom),
            (0x54, false) => Some(NewTab),
            (0x54, true) => Some(ReopenTab),
            (0x41, true) => Some(SearchTabs),
            (0x57, false) => Some(CloseTab),
            (0x57, true) => Some(CloseWindow),
            (0x52, false) => Some(Reload),
            (0x52, true) => Some(HardReload),
            (0x50, false) => Some(Print),
            (0x55, false) if !mac => Some(ViewSource),
            (0x44, false) => Some(Bookmark),
            (0x44, true) => Some(BookmarkAllTabs),
            (0x42, true) => Some(BookmarksBar),
            (0x31..=0x39, false) => Some(SelectTab((code - 0x30) as u8)),
            (0x43, true) => Some(CopyAddress),
            (0x59, false) => Some(History),
            (0xbc, false) => Some(Settings),
            (0x4b, false) => Some(AgentPanel),
            (0xdb, false) if mac => Some(Back),
            (0xdd, false) if mac => Some(Forward),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_shortcuts_preserve_web_text_editing_keys() {
        let mut key = KeyEvent {
            windows_key_code: 0x4c,
            modifiers: Flags::EVENTFLAG_COMMAND_DOWN.0,
            type_: KeyEventType::RAWKEYDOWN,
            ..Default::default()
        };
        assert!(matches!(
            shortcut(&key, false, true),
            Some(BrowserShortcut::Address)
        ));
        key.windows_key_code = 0x43;
        assert!(shortcut(&key, false, true).is_none());
        key.modifiers |= Flags::EVENTFLAG_SHIFT_DOWN.0;
        assert!(matches!(
            shortcut(&key, false, true),
            Some(BrowserShortcut::CopyAddress)
        ));
        key.type_ = KeyEventType::KEYUP;
        assert!(shortcut(&key, false, true).is_none());
    }

    fn press(code: i32, flags: &[Flags]) -> KeyEvent {
        KeyEvent {
            windows_key_code: code,
            modifiers: flags.iter().fold(0, |all, flag| all | flag.0),
            type_: KeyEventType::RAWKEYDOWN,
            ..Default::default()
        }
    }

    #[test]
    fn menu_shortcuts_reach_the_browser_from_the_page() {
        use BrowserShortcut::*;
        let command = Flags::EVENTFLAG_COMMAND_DOWN;
        let control = Flags::EVENTFLAG_CONTROL_DOWN;
        let shift = Flags::EVENTFLAG_SHIFT_DOWN;
        let option = Flags::EVENTFLAG_ALT_DOWN;
        let on_mac = |code, flags: &[Flags]| shortcut(&press(code, flags), false, true);
        let elsewhere = |code, flags: &[Flags]| shortcut(&press(code, flags), false, false);
        assert!(matches!(on_mac(0x52, &[command, shift]), Some(HardReload)));
        assert!(matches!(on_mac(0x50, &[command]), Some(Print)));
        assert!(matches!(on_mac(0x55, &[command, option]), Some(ViewSource)));
        assert!(on_mac(0x55, &[command]).is_none(), "⌘U stays with the page");
        assert!(matches!(elsewhere(0x55, &[control]), Some(ViewSource)));
        assert!(matches!(
            on_mac(0x44, &[command, shift]),
            Some(BookmarkAllTabs)
        ));
        assert!(matches!(
            on_mac(0x42, &[command, shift]),
            Some(BookmarksBar)
        ));
        assert!(matches!(on_mac(0x1b, &[shift]), Some(TaskManager)));
        assert!(matches!(on_mac(0x31, &[command]), Some(SelectTab(1))));
        assert!(matches!(elsewhere(0x39, &[control]), Some(SelectTab(9))));
        assert!(matches!(elsewhere(0x74, &[]), Some(Reload)));
        assert!(matches!(elsewhere(0x74, &[control]), Some(HardReload)));
        assert!(on_mac(0x74, &[]).is_none());
    }
}
