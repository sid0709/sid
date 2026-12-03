use browser_core::TabId;

use cef::{
    ImplBrowserHost, KeyEvent, KeyEventType, MouseButtonType, MouseEvent,
    sys::cef_event_flags_t as Flags,
};

use crate::Engine;

#[derive(Clone, Copy)]
pub enum PointerButton {
    Left,
    Middle,
    Right,
}

impl PointerButton {
    fn cef_button(self) -> MouseButtonType {
        match self {
            Self::Left => MouseButtonType::LEFT,
            Self::Middle => MouseButtonType::MIDDLE,
            Self::Right => MouseButtonType::RIGHT,
        }
    }

    fn flag(self) -> Flags {
        match self {
            Self::Left => Flags::EVENTFLAG_LEFT_MOUSE_BUTTON,
            Self::Middle => Flags::EVENTFLAG_MIDDLE_MOUSE_BUTTON,
            Self::Right => Flags::EVENTFLAG_RIGHT_MOUSE_BUTTON,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct InputModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub command: bool,
}

impl InputModifiers {
    fn flags(self) -> u32 {
        u32::from(self.shift) * Flags::EVENTFLAG_SHIFT_DOWN.0
            | u32::from(self.control) * Flags::EVENTFLAG_CONTROL_DOWN.0
            | u32::from(self.alt) * Flags::EVENTFLAG_ALT_DOWN.0
            | u32::from(self.command) * Flags::EVENTFLAG_COMMAND_DOWN.0
    }
}

pub struct PointerState {
    pub x: i32,
    pub y: i32,
    pub modifiers: InputModifiers,
    pub pressed: Option<PointerButton>,
}

impl PointerState {
    fn event(&self) -> MouseEvent {
        MouseEvent {
            x: self.x,
            y: self.y,
            modifiers: self.modifiers.flags() | self.pressed.map_or(0, |button| button.flag().0),
        }
    }
}

impl Engine {
    pub fn pointer_move(&self, target: TabId, pointer: PointerState, outside: bool) {
        if let Some(host) = self.visible_page(target).and_then(crate::page::Page::host) {
            host.send_mouse_move_event(Some(&pointer.event()), i32::from(outside));
        }
    }

    pub fn pointer_click(
        &self,
        target: TabId,
        pointer: PointerState,
        button: PointerButton,
        released: bool,
        count: usize,
    ) {
        if let Some(host) = self.visible_page(target).and_then(crate::page::Page::host) {
            host.send_mouse_click_event(
                Some(&pointer.event()),
                button.cef_button(),
                i32::from(released),
                count as i32,
            );
        }
    }

    pub fn pointer_scroll(&self, target: TabId, pointer: PointerState, x: i32, y: i32) {
        if let Some(host) = self.visible_page(target).and_then(crate::page::Page::host) {
            host.send_mouse_wheel_event(Some(&pointer.event()), x, y);
        }
    }

    pub fn key(&self, key: &str, text: Option<&str>, modifiers: InputModifiers, released: bool) {
        let Some(host) = self.active_page().and_then(crate::page::Page::host) else {
            return;
        };
        let code = key_code(key);
        let event = KeyEvent {
            type_: if released {
                KeyEventType::KEYUP
            } else {
                KeyEventType::RAWKEYDOWN
            },
            windows_key_code: code,
            modifiers: modifiers.flags(),
            ..Default::default()
        };
        if code != 0 {
            host.send_key_event(Some(&event));
        }
        if !released && !modifiers.control && !modifiers.command {
            let text = if key == "enter" { Some("\r") } else { text };
            for character in text.unwrap_or_default().encode_utf16() {
                host.send_key_event(Some(&KeyEvent {
                    type_: KeyEventType::CHAR,
                    character,
                    unmodified_character: character,
                    windows_key_code: i32::from(character),
                    ..event.clone()
                }));
            }
        }
    }
}

fn key_code(key: &str) -> i32 {
    match key {
        "backspace" => 0x08,
        "tab" => 0x09,
        "enter" => 0x0d,
        "escape" => 0x1b,
        "space" | " " => 0x20,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "insert" => 0x2d,
        "delete" => 0x2e,
        ";" => 0xba,
        "=" => 0xbb,
        "," => 0xbc,
        "-" => 0xbd,
        "." => 0xbe,
        "/" => 0xbf,
        "`" => 0xc0,
        "[" => 0xdb,
        "\\" => 0xdc,
        "]" => 0xdd,
        "'" => 0xde,
        key if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() => {
            i32::from(key.as_bytes()[0].to_ascii_uppercase())
        }
        _ => 0,
    }
}
