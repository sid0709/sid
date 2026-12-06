//! The Windows share UI for a web page.

use crate::{Error, Result};

/// The longest title the share UI is given, in characters.
const MAX_TITLE: usize = 256;

/// The address and the title that are handed to the share UI, or why they are refused: only
/// `http` and `https` addresses are shared.
pub(crate) fn check(title: &str, url: &str) -> Result<(String, String)> {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    let web = ["http://", "https://"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme))
        .is_some_and(|rest| !rest.is_empty());
    if !web || url.chars().any(char::is_control) {
        return Err(Error::invalid("Only web pages can be shared."));
    }
    let title = title.trim();
    let title = if title.is_empty() { url } else { title };
    Ok((title.chars().take(MAX_TITLE).collect(), url.to_owned()))
}

/// Opens the share UI for the page, attached to the window (an `HWND`). The handler that answers
/// the share UI's request for the page is removed once it has answered, or when the next share
/// starts. Call it on the thread of the window.
pub fn show(window: isize, title: &str, url: &str) -> Result<()> {
    let (title, url) = check(title, url)?;
    if window == 0 {
        return Err(Error::invalid("There is no window to share from."));
    }
    imp::show(window, title, url)
}

#[cfg(windows)]
mod imp {
    use std::cell::RefCell;

    use windows::{
        ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager},
        Foundation::{TypedEventHandler, Uri},
        Win32::System::Com::COINIT_APARTMENTTHREADED,
        Win32::UI::Shell::IDataTransferManagerInterop,
        core::{HSTRING, factory},
    };

    use crate::{Result, native};

    /// The handler that is waiting for the share UI's request.
    struct Registered {
        manager: DataTransferManager,
        token: i64,
    }

    thread_local! {
        static ACTIVE: RefCell<Option<Registered>> = const { RefCell::new(None) };
    }

    /// Unregisters the handler of the last share, if it is still there.
    fn forget() {
        let previous = ACTIVE.with(|slot| slot.try_borrow_mut().ok().and_then(|mut s| s.take()));
        if let Some(previous) = previous {
            // The window may be gone already, which is no reason to fail.
            let _ = previous.manager.RemoveDataRequested(previous.token);
        }
    }

    pub(super) fn show(window: isize, title: String, url: String) -> Result<()> {
        // The handler and the share UI outlive this call, so COM stays up for the thread.
        native::keep_com(COINIT_APARTMENTTHREADED);
        forget();
        let handle = native::hwnd(window);
        let interop = factory::<DataTransferManager, IDataTransferManagerInterop>()
            .map_err(|error| native::os("RoGetActivationFactory(DataTransferManager)", &error))?;
        // SAFETY: the window handle may be stale, which the call reports as an error.
        let manager: DataTransferManager = unsafe { interop.GetForWindow(handle) }
            .map_err(|error| native::os("GetForWindow", &error))?;
        let handler = TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(
            move |_, arguments| {
                let data = arguments.ok()?.Request()?.Data()?;
                let properties = data.Properties()?;
                properties.SetTitle(&HSTRING::from(title.as_str()))?;
                properties.SetDescription(&HSTRING::from(url.as_str()))?;
                data.SetWebLink(&Uri::CreateUri(&HSTRING::from(url.as_str()))?)?;
                // The request is answered: this handler has nothing more to say.
                forget();
                Ok(())
            },
        );
        let token = manager
            .DataRequested(&handler)
            .map_err(|error| native::os("DataRequested", &error))?;
        ACTIVE.with(|slot| {
            *slot.borrow_mut() = Some(Registered {
                manager: manager.clone(),
                token,
            });
        });
        // SAFETY: the window handle may be stale, which the call reports as an error.
        let shown = unsafe { interop.ShowShareUIForWindow(handle) };
        if let Err(error) = shown {
            forget();
            return Err(native::os("ShowShareUIForWindow", &error));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::{Error, Result};

    pub(super) fn show(_window: isize, _title: String, _url: String) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_are_shared() {
        assert_eq!(
            check("Example", " https://example.com/a?b=1 "),
            Ok(("Example".to_owned(), "https://example.com/a?b=1".to_owned()))
        );
        assert!(check("x", "HTTP://example.com").is_ok());
        for refused in [
            "file:///C:/a.html",
            "javascript:alert(1)",
            "sid://settings",
            "https://",
            "https://exa\nmple.com",
            "",
            "example.com",
        ] {
            assert!(
                matches!(check("x", refused), Err(Error::Invalid(_))),
                "{refused:?} should be refused"
            );
        }
    }

    #[test]
    fn a_missing_title_is_the_address_and_a_long_one_is_cut() {
        assert_eq!(
            check("  ", "https://a.example/").unwrap().0,
            "https://a.example/"
        );
        let long = "t".repeat(1000);
        assert_eq!(
            check(&long, "https://a.example/")
                .unwrap()
                .0
                .chars()
                .count(),
            256
        );
    }

    #[test]
    fn a_missing_window_is_invalid_and_other_systems_are_unsupported() {
        assert!(matches!(
            show(0, "x", "https://a.example/"),
            Err(Error::Invalid(_))
        ));
        #[cfg(not(windows))]
        assert_eq!(show(9, "x", "https://a.example/"), Err(Error::Unsupported));
    }
}
