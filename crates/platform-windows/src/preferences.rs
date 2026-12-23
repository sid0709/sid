//! What the person set in Windows that Sid follows: the language it shows itself in and whether
//! it animates.

use crate::Result;

/// The first of the person's display languages, such as `ko-KR`; None where Windows names none.
pub fn ui_language() -> Result<Option<String>> {
    imp::ui_language()
}

/// Whether "Animation effects" (Accessibility > Visual effects) is on.
pub fn animations() -> Result<bool> {
    imp::animations()
}

/// The first name of a list that Windows ends each name of with a NUL, and the list with another.
#[cfg_attr(not(windows), allow(dead_code))]
fn first_name(list: &[u16]) -> Option<String> {
    let name = list.split(|&unit| unit == 0).next()?;
    (!name.is_empty()).then(|| String::from_utf16_lossy(name))
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    use windows::{
        Win32::{
            Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME},
            UI::WindowsAndMessaging::{
                SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
                SystemParametersInfoW,
            },
        },
        core::{BOOL, PWSTR},
    };

    use super::first_name;
    use crate::{Result, native};

    pub(super) fn ui_language() -> Result<Option<String>> {
        let (mut count, mut length) = (0, 0);
        // SAFETY: without a buffer the call only writes the length it needs.
        unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length) }
            .map_err(|error| native::os("GetUserPreferredUILanguages", &error))?;
        let mut list = vec![0_u16; length as usize];
        // SAFETY: the buffer is `length` long, as the call asked.
        unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                Some(PWSTR(list.as_mut_ptr())),
                &mut length,
            )
        }
        .map_err(|error| native::os("GetUserPreferredUILanguages", &error))?;
        Ok(first_name(&list))
    }

    pub(super) fn animations() -> Result<bool> {
        let mut on = BOOL::from(true);
        // SAFETY: the value asked for is a BOOL, which the call writes.
        unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut on).cast::<c_void>()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(|error| native::os("SystemParametersInfoW", &error))?;
        Ok(on.as_bool())
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::{Error, Result};

    pub(super) fn ui_language() -> Result<Option<String>> {
        Err(Error::Unsupported)
    }

    pub(super) fn animations() -> Result<bool> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_language_of_the_list_is_read() {
        let list: Vec<u16> = "ko-KR\0en-US\0\0".encode_utf16().collect();
        assert_eq!(first_name(&list).as_deref(), Some("ko-KR"));
        assert_eq!(first_name(&[0, 0]), None);
        assert_eq!(first_name(&[]), None);
    }
}
