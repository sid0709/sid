//! A notification-area icon ("tray icon") with a menu, for keeping Sid running after its last
//! window closes.
//!
//! The icon lives on a thread of its own, with a hidden window that receives what the shell
//! reports about it. The window is a top-level one, never message-only: the shell broadcasts
//! `TaskbarCreated` (sent when Explorer starts again and the icon must be added again) to
//! top-level windows only. What the person does comes back as [`Event`]s on a channel, which the
//! owner polls from the thread that draws Sid's windows; nothing here touches those windows.

use std::sync::mpsc::Receiver;

use crate::{Error, Result};

/// The most entries a menu may have.
const MAX_ENTRIES: usize = 64;
/// The most characters a menu label may have.
const MAX_LABEL: usize = 256;
/// A tooltip holds 127 UTF-16 units and a terminating NUL.
const MAX_TOOLTIP_UNITS: usize = 127;
/// Menu command ids stay below this, as the value `TrackPopupMenu` answers is a signed integer.
const MAX_ID: u32 = 0x7fff_ffff;

/// The icon as RGBA pixels, row by row from the top, not premultiplied. Windows scales it to the
/// size the notification area needs, so give it at least 32 by 32.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Icon {
    /// Checks that the pixels fit the size, which is from 1 to 256 on each side.
    pub fn validate(&self) -> Result<()> {
        let sides = 1..=256;
        if !sides.contains(&self.width) || !sides.contains(&self.height) {
            return Err(Error::invalid(
                "The tray icon must be 1 to 256 pixels each way.",
            ));
        }
        let expected = (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|pixels| pixels.checked_mul(4));
        if expected != Some(self.rgba.len()) {
            return Err(Error::invalid(
                "The tray icon needs four bytes (red, green, blue, alpha) for every pixel.",
            ));
        }
        Ok(())
    }
}

/// One line of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A command. `id` is what [`Event::Menu`] reports; it is unique and not zero.
    Item {
        id: u32,
        label: String,
        enabled: bool,
    },
    Separator,
}

/// What the icon looks like and offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The tooltip. Cut to 127 UTF-16 units.
    pub tooltip: String,
    pub icon: Icon,
    pub menu: Vec<Entry>,
}

impl Config {
    /// Checks the icon and the menu and cuts the tooltip, answering the configuration to use.
    pub fn validated(mut self) -> Result<Self> {
        self.icon.validate()?;
        if self.menu.len() > MAX_ENTRIES {
            return Err(Error::invalid("The tray menu has too many entries."));
        }
        let mut seen = Vec::new();
        for entry in &mut self.menu {
            if let Entry::Item { id, label, .. } = entry {
                if *id == 0 || *id > MAX_ID {
                    return Err(Error::invalid(
                        "A tray menu id must be from 1 to 2147483647.",
                    ));
                }
                if seen.contains(id) {
                    return Err(Error::invalid("Two tray menu entries have the same id."));
                }
                seen.push(*id);
                let text: String = label.trim().chars().take(MAX_LABEL).collect();
                if text.is_empty() || text.contains('\0') {
                    return Err(Error::invalid("A tray menu entry needs a label."));
                }
                *label = text;
            }
        }
        self.tooltip = String::from_utf16_lossy(&tooltip_units(&self.tooltip));
        Ok(self)
    }
}

/// What the person did with the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// They clicked it (or pressed Enter or Space on it): bring Sid forward.
    Activate,
    /// They chose a menu entry; the value is its `id`.
    Menu(u32),
}

/// The icon in the notification area. It is removed when this is dropped.
pub struct Tray {
    events: Receiver<Event>,
    handle: imp::Handle,
}

impl Tray {
    /// Shows the icon. Fails when the configuration is not valid, or when Windows refuses the
    /// icon.
    pub fn new(config: Config) -> Result<Self> {
        let (events, handle) = imp::start(config.validated()?)?;
        Ok(Self { events, handle })
    }

    /// What the person has done since the last look; poll it from the thread of the windows.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.handle.close();
    }
}

/// The text of a tooltip as UTF-16, cut to the units the shell keeps, never in the middle of a
/// surrogate pair.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn tooltip_units(text: &str) -> Vec<u16> {
    let mut units = Vec::new();
    let mut pair = [0_u16; 2];
    for character in text.chars() {
        let encoded = character.encode_utf16(&mut pair);
        if units.len() + encoded.len() > MAX_TOOLTIP_UNITS {
            break;
        }
        units.extend_from_slice(encoded);
    }
    units
}

/// RGBA as the premultiplied BGRA a 32-bit bitmap with an alpha channel holds.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn premultiplied_bgra(rgba: &[u8]) -> Vec<u8> {
    let scale =
        |channel: u8, alpha: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = pixel[3];
            [
                scale(pixel[2], alpha),
                scale(pixel[1], alpha),
                scale(pixel[0], alpha),
                alpha,
            ]
        })
        .collect()
}

/// The all-zero monochrome mask an icon with an alpha channel carries: rows of 16-bit words.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn mask_bits(width: u32, height: u32) -> Vec<u8> {
    vec![0; width.div_ceil(16) as usize * 2 * height as usize]
}

/// What the shell's report means for the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum Action {
    Activate,
    /// Open the menu, at this point of the screen when the shell gave one.
    Menu(Option<(i32, i32)>),
}

// Notification codes of the shell and mouse messages, as numbers.
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CONTEXTMENU: u32 = 0x007b;
const NIN_SELECT: u32 = 0x0400;
const NIN_KEYSELECT: u32 = 0x0401;

/// Reads the callback message of the icon. With version 4 of the notification protocol the event
/// is the low word of `lparam` and `wparam` holds the screen point of the icon; before it, `lparam`
/// is the mouse message.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn decode(version4: bool, wparam: usize, lparam: isize) -> Option<Action> {
    if version4 {
        let code = (lparam as usize & 0xffff) as u32;
        let point = (
            i32::from((wparam & 0xffff) as u16 as i16),
            i32::from(((wparam >> 16) & 0xffff) as u16 as i16),
        );
        match code {
            NIN_SELECT | NIN_KEYSELECT => Some(Action::Activate),
            WM_CONTEXTMENU => Some(Action::Menu(Some(point))),
            _ => None,
        }
    } else {
        match lparam as u32 {
            WM_LBUTTONUP => Some(Action::Activate),
            WM_RBUTTONUP => Some(Action::Menu(None)),
            _ => None,
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::{
        cell::Cell,
        ffi::c_void,
        mem::size_of,
        ptr,
        sync::mpsc::{self, Receiver, Sender},
        thread::{self, JoinHandle},
        time::Duration,
    };

    use windows::{
        Win32::{
            Foundation::{E_OUTOFMEMORY, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
            Graphics::Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection,
                DIB_RGB_COLORS, DeleteObject, HGDIOBJ, RGBQUAD,
            },
            System::LibraryLoader::GetModuleHandleW,
            UI::{
                Shell::{
                    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
                    NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
                },
                WindowsAndMessaging::{
                    AppendMenuW, CREATESTRUCTW, CreateIconIndirect, CreatePopupMenu,
                    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow,
                    DispatchMessageW, EndMenu, GWLP_USERDATA, GetCursorPos, GetMessageW,
                    GetWindowLongPtrW, HICON, ICONINFO, MENU_ITEM_FLAGS, MF_GRAYED, MF_SEPARATOR,
                    MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
                    RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW,
                    TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
                    TranslateMessage, WM_CLOSE, WM_DESTROY, WM_NCCREATE, WM_NCDESTROY, WM_NULL,
                    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
                },
            },
        },
        core::{BOOL, PCWSTR},
    };

    use super::{
        Action, Config, Entry, Event, Icon, decode, mask_bits, premultiplied_bgra, tooltip_units,
    };
    use crate::{Error, Result, native};

    /// The message the shell sends to the window about the icon (`WM_APP + 1`).
    const CALLBACK_MESSAGE: u32 = 0x8000 + 1;
    const CLASS_NAME: &str = "SidTrayWindow";
    /// The one icon of this window.
    const ICON_ID: u32 = 1;

    /// What the window procedure needs. It lives in a box that the tray thread owns, and the
    /// window holds its address until the window is gone.
    struct State {
        events: Sender<Event>,
        menu: Vec<Entry>,
        icon: HICON,
        tooltip: [u16; 128],
        /// Whether the shell speaks version 4 of the protocol with this icon.
        version4: Cell<bool>,
        /// The message the shell broadcasts when the taskbar is created again.
        taskbar_created: u32,
    }

    /// What `Tray` keeps to stop the thread.
    pub(super) struct Handle {
        /// The hidden window, as a number so that this can cross threads.
        window: isize,
        done: Receiver<()>,
        thread: Option<JoinHandle<()>>,
    }

    impl Handle {
        pub(super) fn close(&mut self) {
            // SAFETY: PostMessageW accepts any handle and may be called from any thread. A window
            // that is gone only makes it fail, which ends nothing wrongly.
            let _ = unsafe {
                PostMessageW(
                    Some(native::hwnd(self.window)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                )
            };
            // The thread answers within moments; if it does not (a menu that will not close),
            // it is left to finish by itself rather than blocking the caller.
            if self.done.recv_timeout(Duration::from_secs(2)).is_ok()
                && let Some(thread) = self.thread.take()
            {
                let _ = thread.join();
            }
        }
    }

    pub(super) fn start(config: Config) -> Result<(Receiver<Event>, Handle)> {
        let (event_sender, events) = mpsc::channel();
        let (ready_sender, ready) = mpsc::sync_channel::<Result<isize>>(1);
        let (done_sender, done) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("sid-tray".into())
            .spawn(move || {
                run(config, event_sender, ready_sender);
                let _ = done_sender.send(());
            })
            .map_err(|_| Error::invalid("The tray icon could not start its thread."))?;
        match ready.recv() {
            Ok(Ok(window)) => Ok((
                events,
                Handle {
                    window,
                    done,
                    thread: Some(thread),
                },
            )),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                let _ = thread.join();
                Err(Error::invalid("The tray icon stopped before it was shown."))
            }
        }
    }

    /// The tray thread: makes the window and the icon, reports the window, and serves messages
    /// until the window is closed.
    fn run(config: Config, events: Sender<Event>, ready: mpsc::SyncSender<Result<isize>>) {
        match create(config, events) {
            Err(error) => {
                let _ = ready.send(Err(error));
            }
            Ok((window, state)) => {
                let _ = ready.send(Ok(window.0 as isize));
                // SAFETY: this thread owns the window it created; the loop ends at WM_QUIT.
                unsafe {
                    let mut message = MSG::default();
                    while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                        let _ = TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                    // Normally the window is gone already and this fails; if the loop ended for
                    // another reason, the window must not outlive the state it reads.
                    let _ = DestroyWindow(window);
                }
                // SAFETY: the window is destroyed, so nothing reads the state any more; it is
                // reclaimed exactly once, and the icon handle is freed after the shell dropped it.
                unsafe {
                    let state = Box::from_raw(state);
                    let _ = DestroyIcon(state.icon);
                }
            }
        }
    }

    /// Makes the icon, the window and the notification; answers the window and the state that it
    /// points to (a leaked box, reclaimed by `run`).
    fn create(config: Config, events: Sender<Event>) -> Result<(HWND, *mut State)> {
        let icon = icon_from_rgba(&config.icon)
            .map_err(|error| native::os("CreateIconIndirect", &error))?;
        let mut tooltip = [0_u16; 128];
        let units = tooltip_units(&config.tooltip);
        tooltip[..units.len()].copy_from_slice(&units);
        let class_name = native::wide(CLASS_NAME);
        // SAFETY: the name is NUL-terminated.
        let taskbar_created =
            unsafe { RegisterWindowMessageW(native::pcwstr(&native::wide("TaskbarCreated"))) };
        let state = Box::into_raw(Box::new(State {
            events,
            menu: config.menu,
            icon,
            tooltip,
            version4: Cell::new(false),
            taskbar_created,
        }));
        // SAFETY: `state` is a fresh box; on every failure below it and the icon are reclaimed,
        // and once the window exists they belong to it and to `run`.
        unsafe {
            let fail = |error: Error| {
                let state = Box::from_raw(state);
                let _ = DestroyIcon(state.icon);
                error
            };
            let module = GetModuleHandleW(None)
                .map_err(|error| fail(native::os("GetModuleHandleW", &error)))?;
            let instance = HINSTANCE(module.0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: native::pcwstr(&class_name),
                ..Default::default()
            };
            // Registering twice (a second tray in the process) answers 0 and is harmless: the
            // class is already there.
            RegisterClassW(&class);
            // A top-level window that is never shown: it has no taskbar button and no size.
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                native::pcwstr(&class_name),
                native::pcwstr(&class_name),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                Some(state.cast::<c_void>().cast_const()),
            )
            .map_err(|error| fail(native::os("CreateWindowExW", &error)))?;
            if let Err(error) = add_icon(window, &*state) {
                let _ = DestroyWindow(window);
                return Err(fail(error));
            }
            Ok((window, state))
        }
    }

    /// The notification data of the icon.
    fn data(window: HWND, state: &State) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: CALLBACK_MESSAGE,
            hIcon: state.icon,
            szTip: state.tooltip,
            ..Default::default()
        }
    }

    /// Puts the icon in the notification area, and asks for version 4 of its protocol.
    ///
    /// # Safety
    /// `window` is the live window of `state`.
    unsafe fn add_icon(window: HWND, state: &State) -> Result<()> {
        let mut data = data(window, state);
        // SAFETY: `data` is complete and outlives both calls.
        unsafe {
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                return Err(native::last_error("Shell_NotifyIconW(NIM_ADD)"));
            }
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            state
                .version4
                .set(Shell_NotifyIconW(NIM_SETVERSION, &data).as_bool());
        }
        Ok(())
    }

    /// The window procedure of the hidden window.
    unsafe extern "system" fn procedure(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: the user data is set below to the box that `run` keeps alive until the window
        // is destroyed, and cleared at WM_NCDESTROY, so a non-null value is a live `State`. The
        // procedure only reads it (interior mutability for the one flag), so the nested message
        // loop of a popup menu cannot alias a mutable borrow.
        unsafe {
            if message == WM_NCCREATE {
                let create = lparam.0 as *const CREATESTRUCTW;
                SetWindowLongPtrW(window, GWLP_USERDATA, (*create).lpCreateParams as isize);
                return DefWindowProcW(window, message, wparam, lparam);
            }
            let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const State;
            if state.is_null() {
                return DefWindowProcW(window, message, wparam, lparam);
            }
            let state = &*state;
            match message {
                CALLBACK_MESSAGE => {
                    match decode(state.version4.get(), wparam.0, lparam.0) {
                        Some(Action::Activate) => {
                            let _ = state.events.send(Event::Activate);
                        }
                        Some(Action::Menu(anchor)) => show_menu(window, state, anchor),
                        None => {}
                    }
                    LRESULT(0)
                }
                WM_CLOSE => {
                    // A menu that is open would keep this thread in its own loop.
                    let _ = EndMenu();
                    let _ = DestroyWindow(window);
                    LRESULT(0)
                }
                WM_DESTROY => {
                    let data = data(window, state);
                    let _ = Shell_NotifyIconW(NIM_DELETE, &data);
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                WM_NCDESTROY => {
                    SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                    DefWindowProcW(window, message, wparam, lparam)
                }
                // The registered message is 0 if registering it failed, which is WM_NULL: not it.
                other if state.taskbar_created != 0 && other == state.taskbar_created => {
                    // Explorer started again and lost its icons.
                    let _ = add_icon(window, state);
                    LRESULT(0)
                }
                _ => DefWindowProcW(window, message, wparam, lparam),
            }
        }
    }

    /// Opens the popup menu at `anchor` (or the pointer) and reports the choice.
    ///
    /// # Safety
    /// `window` is the live window of `state`, and this runs on its thread.
    unsafe fn show_menu(window: HWND, state: &State, anchor: Option<(i32, i32)>) {
        // SAFETY: the menu is made, shown and destroyed here; every label outlives its call.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            for entry in &state.menu {
                let _ = match entry {
                    Entry::Item { id, label, enabled } => {
                        let flags: MENU_ITEM_FLAGS = if *enabled {
                            MF_STRING
                        } else {
                            MF_STRING | MF_GRAYED
                        };
                        let label = native::wide(label);
                        AppendMenuW(menu, flags, *id as usize, native::pcwstr(&label))
                    }
                    Entry::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                };
            }
            let (x, y) = anchor.unwrap_or_else(|| {
                let mut point = POINT::default();
                let _ = GetCursorPos(&mut point);
                (point.x, point.y)
            });
            // The menu closes when the person clicks elsewhere only if its owner is in front.
            let _ = SetForegroundWindow(window);
            let chosen = TrackPopupMenu(
                menu,
                TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                x,
                y,
                None,
                window,
                None,
            );
            // Without this the next click on the icon may not open the menu again.
            let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            if chosen.0 > 0 {
                let _ = state.events.send(Event::Menu(chosen.0 as u32));
            }
        }
    }

    /// An icon handle made from RGBA pixels.
    fn icon_from_rgba(icon: &Icon) -> windows::core::Result<HICON> {
        let (width, height) = (icon.width as i32, icon.height as i32);
        let pixels = premultiplied_bgra(&icon.rgba);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative: the rows run from the top, as the pixels were given.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD::default()],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        // SAFETY: `info` describes a 32-bit top-down bitmap and `bits` receives its pixels.
        let color = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }?;
        if bits.is_null() {
            // SAFETY: `color` was just created and is not used again.
            let _ = unsafe { DeleteObject(HGDIOBJ(color.0)) };
            return Err(E_OUTOFMEMORY.into());
        }
        // SAFETY: the DIB holds width * height * 4 bytes, which is what `pixels` has.
        unsafe { ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len()) };
        let mask_data = mask_bits(icon.width, icon.height);
        // SAFETY: the mask data holds the rows a width by height monochrome bitmap needs.
        let mask = unsafe {
            CreateBitmap(
                width,
                height,
                1,
                1,
                Some(mask_data.as_ptr().cast::<c_void>()),
            )
        };
        let made = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        // SAFETY: both bitmaps are live; CreateIconIndirect copies them, so they are freed after.
        let result = unsafe { CreateIconIndirect(&made) };
        // SAFETY: neither bitmap is used again.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(color.0));
            let _ = DeleteObject(HGDIOBJ(mask.0));
        }
        result
    }
}

#[cfg(not(windows))]
mod imp {
    use std::sync::mpsc::Receiver;

    use super::{Config, Event};
    use crate::{Error, Result};

    pub(super) struct Handle;

    impl Handle {
        pub(super) fn close(&mut self) {}
    }

    pub(super) fn start(_config: Config) -> Result<(Receiver<Event>, Handle)> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(width: u32, height: u32) -> Icon {
        Icon {
            width,
            height,
            rgba: vec![255; (width * height * 4) as usize],
        }
    }

    fn item(id: u32, label: &str) -> Entry {
        Entry::Item {
            id,
            label: label.into(),
            enabled: true,
        }
    }

    fn config(menu: Vec<Entry>) -> Config {
        Config {
            tooltip: "Sid".into(),
            icon: icon(32, 32),
            menu,
        }
    }

    #[test]
    fn an_icon_needs_pixels_for_its_size() {
        assert!(icon(32, 32).validate().is_ok());
        assert!(icon(1, 1).validate().is_ok());
        assert!(icon(256, 256).validate().is_ok());
        for (width, height) in [(0, 8), (8, 0), (257, 8), (8, 257)] {
            let bad = Icon {
                width,
                height,
                rgba: vec![0; 4],
            };
            assert!(
                matches!(bad.validate(), Err(Error::Invalid(_))),
                "{width}x{height}"
            );
        }
        let short = Icon {
            width: 4,
            height: 4,
            rgba: vec![0; 4 * 4 * 4 - 1],
        };
        assert!(matches!(short.validate(), Err(Error::Invalid(_))));
    }

    #[test]
    fn menu_ids_are_unique_and_not_zero() {
        assert!(
            config(vec![item(1, "Open"), item(2, "Quit")])
                .validated()
                .is_ok()
        );
        for menu in [
            vec![item(0, "Open")],
            vec![item(1, "Open"), item(1, "Quit")],
            vec![item(0x8000_0000, "Open")],
        ] {
            assert!(matches!(config(menu).validated(), Err(Error::Invalid(_))));
        }
        // Separators have no id and may repeat.
        let with_separators = vec![
            item(1, "A"),
            Entry::Separator,
            Entry::Separator,
            item(2, "B"),
        ];
        assert!(config(with_separators).validated().is_ok());
    }

    #[test]
    fn labels_are_trimmed_and_must_not_be_empty() {
        let valid = config(vec![item(1, "  Open Sid  ")]).validated().unwrap();
        assert_eq!(valid.menu, [item(1, "Open Sid")]);
        assert!(config(vec![item(1, "   ")]).validated().is_err());
        assert!(config(vec![item(1, "a\0b")]).validated().is_err());
        let long = "x".repeat(1000);
        let Entry::Item { label, .. } = &config(vec![item(1, &long)]).validated().unwrap().menu[0]
        else {
            panic!("an item");
        };
        assert_eq!(label.chars().count(), 256);
    }

    #[test]
    fn a_menu_may_not_be_enormous() {
        let menu = (1..=65).map(|id| item(id, "x")).collect();
        assert!(config(menu).validated().is_err());
        let menu = (1..=64).map(|id| item(id, "x")).collect();
        assert!(config(menu).validated().is_ok());
    }

    #[test]
    fn a_tooltip_is_cut_on_a_utf16_boundary() {
        assert_eq!(
            tooltip_units("Sid"),
            "Sid".encode_utf16().collect::<Vec<_>>()
        );
        let long = "a".repeat(300);
        assert_eq!(tooltip_units(&long).len(), 127);
        // 126 units, then a pair of two that would make 128: the pair is dropped whole.
        let text = format!("{}\u{1f600}", "a".repeat(126));
        let units = tooltip_units(&text);
        assert_eq!(units.len(), 126);
        assert!(String::from_utf16(&units).is_ok());
        // 125 units, then the pair fits exactly.
        let text = format!("{}\u{1f600}x", "a".repeat(125));
        assert_eq!(tooltip_units(&text).len(), 127);
        // Korean text is one unit a character.
        let korean = "\u{c2dc}".repeat(200);
        assert_eq!(tooltip_units(&korean).len(), 127);
    }

    #[test]
    fn the_validated_tooltip_is_cut_too() {
        let mut long = config(vec![]);
        long.tooltip = "z".repeat(500);
        assert_eq!(long.validated().unwrap().tooltip.len(), 127);
    }

    #[test]
    fn pixels_are_premultiplied_and_swapped() {
        // Opaque red, half-transparent white, fully transparent blue.
        let rgba = [255, 0, 0, 255, 255, 255, 255, 128, 0, 0, 255, 0];
        let bgra = premultiplied_bgra(&rgba);
        assert_eq!(bgra, [0, 0, 255, 255, 128, 128, 128, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn the_mask_has_whole_sixteen_bit_rows() {
        assert_eq!(mask_bits(16, 16).len(), 2 * 16);
        assert_eq!(mask_bits(17, 3).len(), 4 * 3);
        assert_eq!(mask_bits(32, 32).len(), 4 * 32);
        assert!(mask_bits(32, 32).iter().all(|&byte| byte == 0));
    }

    #[test]
    fn version_four_reports_select_and_context_menu() {
        assert_eq!(decode(true, 0, 0x400), Some(Action::Activate));
        assert_eq!(decode(true, 0, 0x401), Some(Action::Activate));
        // The high word of lparam is the icon id and does not matter.
        assert_eq!(decode(true, 0, 0x0001_0400), Some(Action::Activate));
        // The point is two signed 16-bit words, so a second monitor to the left is negative.
        let wparam = ((200_u16 as usize) << 16) | (-30_i16 as u16 as usize);
        assert_eq!(
            decode(true, wparam, 0x7b),
            Some(Action::Menu(Some((-30, 200))))
        );
        // Mouse messages are ignored: version 4 sends the select and context menu ones as well.
        assert_eq!(decode(true, 0, 0x202), None);
        assert_eq!(decode(true, 0, 0x205), None);
        assert_eq!(decode(true, 0, 0x200), None);
    }

    #[test]
    fn the_old_protocol_reports_mouse_messages() {
        assert_eq!(decode(false, 1, 0x202), Some(Action::Activate));
        assert_eq!(decode(false, 1, 0x205), Some(Action::Menu(None)));
        assert_eq!(decode(false, 1, 0x200), None);
        assert_eq!(decode(false, 1, 0x7b), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_are_unsupported() {
        let result = Tray::new(config(vec![item(1, "Open")]));
        assert!(matches!(result, Err(Error::Unsupported)));
        // A configuration that is wrong is reported as wrong, not as unsupported.
        let result = Tray::new(config(vec![item(0, "Open")]));
        assert!(matches!(result, Err(Error::Invalid(_))));
    }
}
