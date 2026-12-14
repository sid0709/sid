//! Installing an extension from the Chrome Web Store as Chrome Sync does: Sid's own build of CEF
//! adds `sid_engine_extension_install` (`packaging/cef-build/engine/include/sid_engine.h`), which
//! hands the extension to Chromium's pending installs (`PendingExtensionManager::AddFromSync`); the
//! extension updater fetches it from the Store and installs it without a prompt, with its
//! permissions granted when the version asked for is the one it fetched. On stock CEF nothing
//! here finds the function, [`available`] is false, and Sid offers the Store's own page instead.

use std::{
    ffi::{CString, c_char, c_int, c_void},
    sync::OnceLock,
};

use super::{EXTENSION_INSTALL, supports, symbol};

/// What asking the engine to install an extension came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    /// No such page, an id that is not an extension's, a private profile, not on the UI thread, or
    /// stock CEF.
    Failed,
    /// Chromium will fetch and install it (or was already going to).
    Started,
    /// The profile has it already.
    Installed,
}

impl InstallOutcome {
    /// The engine's number (`SID_INSTALL_*` in `sid_engine.h`); one Sid does not know is a failure.
    pub fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Started,
            2 => Self::Installed,
            _ => Self::Failed,
        }
    }
}

type Install = unsafe extern "C" fn(c_int, *const c_char, *const c_char) -> c_int;

fn api() -> Option<Install> {
    static API: OnceLock<Option<Install>> = OnceLock::new();
    if !supports(EXTENSION_INSTALL) {
        return None;
    }
    *API.get_or_init(|| {
        let address = symbol(c"sid_engine_extension_install")?;
        assert_eq!(
            std::mem::size_of::<Install>(),
            std::mem::size_of::<*mut c_void>(),
            "a function pointer is not the size of a data pointer here"
        );
        // SAFETY: the engine exports `int sid_engine_extension_install(int, const char*, const
        // char*)` under that name, and reports `extension-install` only when it carries it.
        Some(unsafe { std::mem::transmute_copy::<*mut c_void, Install>(&address) })
    })
}

/// Whether this process's engine installs extensions as Chrome Sync does: Sid's own build of CEF.
pub fn available() -> bool {
    api().is_some()
}

/// Asks the engine to install extension `id` from the Chrome Web Store into the profile of the
/// page of browser `browser_id`. `version` is the version installed where the request comes from
/// (empty when unknown): the extension gets its permissions at once only when the Store gives
/// that version; otherwise Chromium keeps it off until the person allows them, as Chrome Sync does.
pub fn install(browser_id: i32, id: &str, version: &str) -> InstallOutcome {
    let Some(install) = api() else {
        return InstallOutcome::Failed;
    };
    let (Ok(id), Ok(version)) = (CString::new(id), CString::new(version)) else {
        return InstallOutcome::Failed;
    };
    // SAFETY: two NUL-terminated strings that outlive the call; the UI thread rule is the caller's.
    InstallOutcome::from_code(unsafe { install(browser_id, id.as_ptr(), version.as_ptr()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_sid_does_not_know_are_failures() {
        assert_eq!(InstallOutcome::from_code(1), InstallOutcome::Started);
        assert_eq!(InstallOutcome::from_code(2), InstallOutcome::Installed);
        assert_eq!(InstallOutcome::from_code(0), InstallOutcome::Failed);
        assert_eq!(InstallOutcome::from_code(-1), InstallOutcome::Failed);
        assert_eq!(InstallOutcome::from_code(7), InstallOutcome::Failed);
    }

    #[test]
    fn the_header_declares_the_function_and_codes_sid_reads() {
        let header = include_str!("../../../../packaging/cef-build/engine/include/sid_engine.h");
        let marker = include_str!(
            "../../../../packaging/cef-build/engine/src/common/cef/libcef/browser/sid/sid_engine_info.cc"
        );
        assert!(header.contains(
            "int sid_engine_extension_install(int browser_id, const char* extension_id, const char* version);"
        ));
        for (name, outcome) in [
            ("SID_INSTALL_FAILED", InstallOutcome::Failed),
            ("SID_INSTALL_STARTED", InstallOutcome::Started),
            ("SID_INSTALL_INSTALLED", InstallOutcome::Installed),
        ] {
            let line = header
                .lines()
                .find(|line| line.starts_with(&format!("#define {name} ")))
                .unwrap_or_else(|| panic!("{name} is not in sid_engine.h"));
            let code: i32 = line.split_whitespace().nth(2).unwrap().parse().unwrap();
            assert_eq!(InstallOutcome::from_code(code), outcome, "{name}");
        }
        assert!(marker.contains(r#"\"extension-install\""#));
        assert_eq!(EXTENSION_INSTALL, "extension-install");
    }

    #[test]
    fn without_sids_engine_nothing_is_installed() {
        // Unit tests run without CEF loaded, as on stock CEF.
        assert!(!available());
        assert_eq!(
            install(1, "cjpalhdlnbpafiamejdnhcphjbkeiagm", "1.0"),
            InstallOutcome::Failed
        );
    }
}
