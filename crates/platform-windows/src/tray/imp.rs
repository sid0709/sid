//! The notification-area icon on Windows: its thread, hidden window and menu.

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
