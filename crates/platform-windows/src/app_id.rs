//! The process-wide AppUserModelID.

use crate::Result;

/// Gives this process Sid's AppUserModelID, so that the taskbar groups its windows under the
/// Start Menu shortcut and the jump list that carry the same ID. Call it before any window is
/// created.
pub fn set_process_app_id() -> Result<()> {
    imp::set_process_app_id()
}

#[cfg(windows)]
mod imp {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    use crate::{APP_USER_MODEL_ID, Result, native};

    pub(super) fn set_process_app_id() -> Result<()> {
        let id = native::wide(APP_USER_MODEL_ID);
        // SAFETY: `id` is NUL-terminated and outlives the call.
        unsafe { SetCurrentProcessExplicitAppUserModelID(native::pcwstr(&id)) }
            .map_err(|error| native::os("SetCurrentProcessExplicitAppUserModelID", &error))
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::{Error, Result};

    pub(super) fn set_process_app_id() -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    #[test]
    fn other_systems_are_unsupported() {
        assert_eq!(super::set_process_app_id(), Err(crate::Error::Unsupported));
    }
}
