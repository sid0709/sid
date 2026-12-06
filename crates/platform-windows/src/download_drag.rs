use std::path::Path;

use crate::{Error, Result};

/// Starts a copy drag from Sid's foreground window while the left button is held.
/// Call on the UI thread, outside the browser-window update, because OLE pumps messages.
pub fn begin(path: &Path) -> Result<()> {
    if !path.is_absolute() || !path.symlink_metadata().is_ok_and(|entry| entry.is_file()) {
        return Err(Error::invalid("The download is no longer available."));
    }
    #[cfg(windows)]
    return windows_impl::begin(path);
    #[cfg(not(windows))]
    Err(Error::Unsupported)
}

#[cfg(windows)]
mod windows_impl {
    use std::{os::windows::ffi::OsStrExt as _, path::Path, ptr};

    use windows::{
        Win32::{
            Foundation::{
                DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK,
            },
            System::{
                Com::{DVASPECT_CONTENT, FORMATETC, IBindCtx, IDataObject, TYMED_HGLOBAL},
                Ole::{
                    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DoDragDrop, IDropSource,
                    IDropSource_Impl, OleInitialize, OleUninitialize,
                },
                SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS},
                Threading::GetCurrentProcessId,
            },
            UI::{
                Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
                Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName},
                WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
            },
        },
        core::{BOOL, HRESULT, implement},
    };

    use crate::{Error, Result, native};

    struct Ole;

    impl Drop for Ole {
        fn drop(&mut self) {
            // SAFETY: Balances OleInitialize on this same thread.
            unsafe { OleUninitialize() }
        }
    }

    #[implement(IDropSource)]
    struct Source;

    impl IDropSource_Impl for Source_Impl {
        fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
            if escape.as_bool() {
                DRAGDROP_S_CANCEL
            } else if keys.0 & MK_LBUTTON.0 == 0 {
                DRAGDROP_S_DROP
            } else {
                S_OK
            }
        }

        fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    pub(super) fn begin(path: &Path) -> Result<()> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        if wide.contains(&0) {
            return Err(Error::invalid("The download path contains a null character."));
        }
        let wide: Vec<u16> = wide.into_iter().chain(Some(0)).collect();
        // SAFETY: All interfaces live on this UI thread. The shell takes the UTF-16 path
        // synchronously and the data and source interfaces are kept until DoDragDrop returns.
        unsafe {
            let mut process = 0;
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process));
            if process != GetCurrentProcessId() || GetAsyncKeyState(i32::from(VK_LBUTTON.0)) >= 0 {
                return Ok(());
            }

            OleInitialize(None).map_err(|error| native::os("OleInitialize", &error))?;
            let _ole = Ole;
            let shell: IShellItem =
                SHCreateItemFromParsingName(native::pcwstr(&wide), None::<&IBindCtx>)
                    .map_err(|error| native::os("SHCreateItemFromParsingName", &error))?;
            let data: IDataObject = shell
                .BindToHandler(None::<&IBindCtx>, &BHID_DataObject)
                .map_err(|error| native::os("BindToHandler", &error))?;
            let format = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            data.QueryGetData(&format)
                .ok()
                .map_err(|error| native::os("QueryGetData(CF_HDROP)", &error))?;
            // Preparing the shell item can take time. Do not begin after the button is released.
            if GetAsyncKeyState(i32::from(VK_LBUTTON.0)) >= 0 {
                return Ok(());
            }
            let source: IDropSource = Source.into();
            let mut effect = DROPEFFECT::default();
            DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect)
                .ok()
                .map_err(|error| native::os("DoDragDrop", &error))
        }
    }
}
