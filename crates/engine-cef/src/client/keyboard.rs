use browser_core::{BrowserShortcut, EngineEvent};
use cef::{
    Browser, ImplBrowser as _, ImplKeyboardHandler, KeyEvent, KeyEventType, KeyboardHandler,
    WrapKeyboardHandler, rc::Rc as _, sys::cef_event_flags_t as Flags, wrap_keyboard_handler,
};

use super::Events;

pub(super) fn new(events: Events) -> KeyboardHandler {
    Keyboard::new(events)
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
            let Some(shortcut) = shortcut(event, loading, cfg!(target_os = "macos")) else { return 0 };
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
            (0x44, false) => Some(Bookmark),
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
}
