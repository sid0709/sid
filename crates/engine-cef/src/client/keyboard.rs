use std::sync::{PoisonError, RwLock};

use browser_core::{BrowserShortcut, EngineEvent, KeyChord};
use cef::{
    Browser, ImplBrowser as _, ImplFrame as _, ImplKeyboardHandler, KeyEvent, KeyEventType,
    KeyboardHandler, WrapKeyboardHandler, rc::Rc as _, sys::cef_event_flags_t as Flags,
    wrap_keyboard_handler,
};

use super::Events;

/// The system's own key event, as `cef` types it for a keyboard handler: an untyped pointer on
/// the Mac, a reference to the Win32 `MSG` on Windows. The handlers here do not read it.
#[cfg(target_os = "macos")]
pub(crate) type NativeKeyEvent<'a> = *mut u8;
#[cfg(target_os = "windows")]
pub(crate) type NativeKeyEvent<'a> = Option<&'a mut cef::sys::MSG>;

pub(super) fn new(events: Events) -> KeyboardHandler {
    Keyboard::new(events)
}

/// Whether a command of Sid's is taken from the keys pressed in Developer Tools. Most keys are the
/// tools' own there (find, print, zoom, back), as they are in Chrome; the commands of the window
/// around them (tabs, the address, the tools themselves) go to the window.
pub(crate) fn forwarded_from_devtools(shortcut: BrowserShortcut) -> bool {
    use BrowserShortcut::*;
    matches!(
        shortcut,
        Address
            | NewTab
            | NewWindow
            | Incognito
            | CloseTab
            | CloseWindow
            | ReopenTab
            | SearchTabs
            | NextTab
            | PreviousTab
            | Reload
            | HardReload
            | Settings
            | History
            | AgentPanel
            | TabSidebar
            | TaskManager
            | DevTools
            | DevToolsConsole
            | InspectElements
            | SelectTab(_)
    )
}

/// The keys the person chose for commands: set at launch, and again whenever they change in
/// Settings, so that a page follows the change at once.
static CUSTOM: RwLock<Vec<(KeyChord, BrowserShortcut)>> = RwLock::new(Vec::new());

/// Sets the person's keys for commands in pages, from now on. A changed command no longer
/// answers its default keys there.
pub fn set_custom_shortcuts(custom: Vec<(KeyChord, BrowserShortcut)>) {
    *CUSTOM.write().unwrap_or_else(PoisonError::into_inner) = custom;
}

/// The command the person's own keys give, or `None` when the press is not one of them, and
/// whether the default command of this press was moved to other keys.
fn custom(event: &KeyEvent, default: Option<BrowserShortcut>) -> Option<Option<BrowserShortcut>> {
    let custom = CUSTOM.read().unwrap_or_else(PoisonError::into_inner);
    if custom.is_empty() {
        return None;
    }
    let down = |flag: Flags| event.modifiers & u32::try_from(flag.0).unwrap_or(0) != 0;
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
            _os_event: NativeKeyEvent<'_>,
            _is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            let (Some(browser), Some(event)) = (browser, event) else { return 0 };
            if let Some(taken) = recording(browser, event) {
                return taken;
            }
            if extension_shortcut(browser, event) {
                return 1;
            }
            let loading = browser.is_loading() == 1;
            let default = shortcut(event, loading, cfg!(target_os = "macos"));
            let chosen = if matches!(event.type_, KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN) {
                custom(event, default).unwrap_or(default)
            } else {
                default
            };
            let Some(shortcut) = chosen else { return 0 };
            if matches!(shortcut, BrowserShortcut::Find) {
                crate::diagnostics::line("find", "the Find key, seen by the page's keyboard handler");
            }
            self.events.send(EngineEvent::Shortcut(self.events.id(), shortcut));
            1
        }

        /// A key that neither the page nor Sid's shortcuts took. On the Mac the keys of editing are
        /// the menu bar's (see `editing_key`), and when Chromium's way to the menu bar is not there
        /// they are run on the page's focused frame, as the page menu's Cut, Copy and Paste are.
        fn on_key_event(
            &self,
            browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: NativeKeyEvent<'_>,
        ) -> i32 {
            let (Some(browser), Some(event)) = (browser, event) else { return 0 };
            let Some(editing) = editing_key(event, cfg!(target_os = "macos")) else { return 0 };
            let Some(frame) = browser.focused_frame() else { return 0 };
            match editing {
                Editing::Cut => frame.cut(),
                Editing::Copy => frame.copy(),
                Editing::Paste => frame.paste(),
                Editing::SelectAll => frame.select_all(),
                Editing::Undo => frame.undo(),
                Editing::Redo => frame.redo(),
            }
            1
        }
    }
}

/// Keys that are an extension's shortcut (`chrome.commands`), as Chrome takes them before its own:
/// Sid's own engine runs a named command itself, and a command that presses the extension's button
/// goes to the window, which presses it as a click would. True when the keys were an extension's.
fn extension_shortcut(browser: &mut Browser, event: &KeyEvent) -> bool {
    if !matches!(
        event.type_,
        KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN
    ) {
        return false;
    }
    let down = |flag: Flags| event.modifiers & u32::try_from(flag.0).unwrap_or(0) != 0;
    let (command, control, alt) = (
        down(Flags::EVENTFLAG_COMMAND_DOWN),
        down(Flags::EVENTFLAG_CONTROL_DOWN),
        down(Flags::EVENTFLAG_ALT_DOWN),
    );
    if !(command || control || alt) {
        return false;
    }
    let browser_id = browser.identifier();
    let Some(pressed) = crate::sid_engine::panels::key(
        browser_id,
        event.windows_key_code,
        down(Flags::EVENTFLAG_SHIFT_DOWN),
        control,
        alt,
        command,
    ) else {
        return false;
    };
    if pressed.action {
        crate::runtime::keep_extension_request(
            browser_id,
            crate::ExtensionRequest::PressButton {
                extension: pressed.extension,
            },
        );
    }
    true
}

/// While Settings records a shortcut (`key_record.rs`), the chord pressed goes to the page as
/// text and is not run. `Some(1)` when the press was taken, `Some(0)` for a modifier that the
/// page may have, `None` when nothing is recorded.
fn recording(browser: &mut Browser, event: &KeyEvent) -> Option<i32> {
    if !matches!(
        event.type_,
        KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN
    ) {
        return None;
    }
    let down = |flag: Flags| event.modifiers & u32::try_from(flag.0).unwrap_or(0) != 0;
    let chord = KeyChord {
        code: event.windows_key_code,
        command: down(Flags::EVENTFLAG_COMMAND_DOWN),
        control: down(Flags::EVENTFLAG_CONTROL_DOWN),
        alt: down(Flags::EVENTFLAG_ALT_DOWN),
        shift: down(Flags::EVENTFLAG_SHIFT_DOWN),
    };
    let frame = browser.main_frame()?;
    let address = cef::CefString::from(&frame.url()).to_string();
    match crate::key_record::capture(chord, &address)? {
        crate::key_record::Recorded::Modifier => Some(0),
        crate::key_record::Recorded::Chord { keys, usable } => {
            let script = crate::key_record::script(&keys, usable);
            frame.execute_java_script(Some(&cef::CefString::from(script.as_str())), None, 0);
            Some(1)
        }
    }
}

/// What the keys of editing do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Editing {
    Cut,
    Copy,
    Paste,
    SelectAll,
    Undo,
    Redo,
}

/// The editing a key is on the Mac: ⌘X, ⌘C, ⌘V and ⌘A, and ⌘Z with Shift for redoing, with no
/// other modifier. Nowhere else: on Windows and Linux Chromium takes Ctrl+C and the others from
/// the key itself; on the Mac it takes them from the menu bar (`cut:`, `copy:`, `paste:`,
/// `selectAll:`), which a window that Sid draws the menu bar of has to give it.
pub(crate) fn editing_key(event: &KeyEvent, mac: bool) -> Option<Editing> {
    if !mac
        || !matches!(
            event.type_,
            KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN
        )
    {
        return None;
    }
    let down = |flag: Flags| event.modifiers & u32::try_from(flag.0).unwrap_or(0) != 0;
    if !down(Flags::EVENTFLAG_COMMAND_DOWN)
        || down(Flags::EVENTFLAG_CONTROL_DOWN)
        || down(Flags::EVENTFLAG_ALT_DOWN)
    {
        return None;
    }
    let shift = down(Flags::EVENTFLAG_SHIFT_DOWN);
    match (event.windows_key_code, shift) {
        (0x58, false) => Some(Editing::Cut),
        (0x43, false) => Some(Editing::Copy),
        (0x56, false) => Some(Editing::Paste),
        (0x41, false) => Some(Editing::SelectAll),
        (0x5a, false) => Some(Editing::Undo),
        (0x5a, true) => Some(Editing::Redo),
        _ => None,
    }
}

pub(crate) fn shortcut(event: &KeyEvent, loading: bool, mac: bool) -> Option<BrowserShortcut> {
    if !matches!(
        event.type_,
        KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN
    ) {
        return None;
    }
    let down = |flag: Flags| event.modifiers & u32::try_from(flag.0).unwrap_or(0) != 0;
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
        // Developer Tools: F12 everywhere; ⌥⌘I, ⌥⌘J (console) and ⌥⌘C (pick an element) on
        // macOS; Ctrl+Shift+I elsewhere. Ctrl+Shift+J and C are Sid's own (autofill, copy the
        // address) there, so the console and the picker have no key there.
        (0x7b, _, false, false, false, false) => Some(DevTools),
        (0x49, true, false, true, true, false) if mac => Some(DevTools),
        (0x4a, true, false, true, true, false) if mac => Some(DevToolsConsole),
        (0x43, true, false, true, true, false) if mac => Some(InspectElements),
        (0x49, true, true, false, false, true) if !mac => Some(DevTools),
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

    /// A flag as a key event's `modifiers` holds it: `cef` types the flag as `u32` on the Mac and
    /// Linux and as `i32` on Windows, as the handlers above also allow for.
    fn bits(flag: Flags) -> u32 {
        u32::try_from(flag.0).unwrap_or(0)
    }

    #[test]
    fn browser_shortcuts_preserve_web_text_editing_keys() {
        let mut key = KeyEvent {
            windows_key_code: 0x4c,
            modifiers: bits(Flags::EVENTFLAG_COMMAND_DOWN),
            type_: KeyEventType::RAWKEYDOWN,
            ..Default::default()
        };
        assert!(matches!(
            shortcut(&key, false, true),
            Some(BrowserShortcut::Address)
        ));
        key.windows_key_code = 0x43;
        assert!(shortcut(&key, false, true).is_none());
        key.modifiers |= bits(Flags::EVENTFLAG_SHIFT_DOWN);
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
            modifiers: flags.iter().fold(0, |all, flag| all | bits(*flag)),
            type_: KeyEventType::RAWKEYDOWN,
            ..Default::default()
        }
    }

    #[test]
    fn developer_tools_keep_their_own_editing_and_search_keys() {
        use BrowserShortcut::*;
        for kept in [
            Find,
            Print,
            ZoomIn,
            ZoomOut,
            ResetZoom,
            Back,
            Forward,
            Bookmark,
            CopyAddress,
        ] {
            assert!(!forwarded_from_devtools(kept), "{kept:?}");
        }
        for sent in [NewTab, CloseTab, Address, Reload, DevTools, SelectTab(3)] {
            assert!(forwarded_from_devtools(sent), "{sent:?}");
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
        assert!(matches!(on_mac(0x49, &[command, option]), Some(DevTools)));
        assert!(matches!(
            on_mac(0x4a, &[command, option]),
            Some(DevToolsConsole)
        ));
        assert!(matches!(
            on_mac(0x43, &[command, option]),
            Some(InspectElements)
        ));
        assert!(matches!(on_mac(0x7b, &[]), Some(DevTools)));
        assert!(matches!(elsewhere(0x7b, &[]), Some(DevTools)));
        assert!(matches!(elsewhere(0x49, &[control, shift]), Some(DevTools)));
        // Sid's own Ctrl+Shift+J and Ctrl+Shift+C keep their meaning where Chrome uses them
        // for the tools.
        assert!(matches!(elsewhere(0x4a, &[control, shift]), Some(Autofill)));
        assert!(matches!(
            elsewhere(0x43, &[control, shift]),
            Some(CopyAddress)
        ));
        // ⌘I and ⌘J alone stay with the page.
        assert!(on_mac(0x49, &[command]).is_none());
        assert!(matches!(on_mac(0x31, &[command]), Some(SelectTab(1))));
        assert!(matches!(elsewhere(0x39, &[control]), Some(SelectTab(9))));
        assert!(matches!(elsewhere(0x74, &[]), Some(Reload)));
        assert!(matches!(elsewhere(0x74, &[control]), Some(HardReload)));
        assert!(on_mac(0x74, &[]).is_none());
    }

    #[test]
    fn the_keys_of_editing_are_the_macs_with_the_command_key_alone() {
        use Editing::*;
        let command = Flags::EVENTFLAG_COMMAND_DOWN;
        let control = Flags::EVENTFLAG_CONTROL_DOWN;
        let shift = Flags::EVENTFLAG_SHIFT_DOWN;
        let option = Flags::EVENTFLAG_ALT_DOWN;
        let on_mac = |code, flags: &[Flags]| editing_key(&press(code, flags), true);
        assert_eq!(on_mac(0x58, &[command]), Some(Cut));
        assert_eq!(on_mac(0x43, &[command]), Some(Copy));
        assert_eq!(on_mac(0x56, &[command]), Some(Paste));
        assert_eq!(on_mac(0x41, &[command]), Some(SelectAll));
        assert_eq!(on_mac(0x5a, &[command]), Some(Undo));
        assert_eq!(on_mac(0x5a, &[command, shift]), Some(Redo));
        // Another modifier makes it another key: ⇧⌘C copies the address, ⌥⌘C picks an element,
        // ⌃⌘V and ⇧⌘V are the page's.
        assert_eq!(on_mac(0x43, &[command, shift]), None);
        assert_eq!(on_mac(0x43, &[command, option]), None);
        assert_eq!(on_mac(0x56, &[command, shift]), None);
        assert_eq!(on_mac(0x56, &[command, control]), None);
        assert_eq!(on_mac(0x41, &[command, shift]), None);
        // Without ⌘ it is only a letter, and the other letters are not editing.
        assert_eq!(on_mac(0x43, &[]), None);
        assert_eq!(on_mac(0x43, &[control]), None);
        assert_eq!(on_mac(0x4c, &[command]), None);
        // Only a press is a key to act on, and only on the Mac.
        let mut released = press(0x43, &[command]);
        released.type_ = KeyEventType::KEYUP;
        assert_eq!(editing_key(&released, true), None);
        assert_eq!(editing_key(&press(0x43, &[command]), false), None);
        assert_eq!(editing_key(&press(0x43, &[control]), false), None);
    }
}
