//! Windows Hello (face, fingerprint or PIN), asked for before something private is shown: the
//! counterpart of Touch ID on the Mac. It uses `UserConsentVerifier`, which also accepts a PIN,
//! so a PC with a PIN but no camera or reader still works.

use crate::{Error, Result};

/// Whether a prompt can be shown at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Available,
    /// Why not, as a sentence for a person.
    Unavailable(String),
}

/// What the person did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Verified,
    /// They closed the prompt.
    Canceled,
    /// The PC cannot ask (nothing set up, or switched off), and why.
    Unavailable(String),
    /// Too many wrong tries, or something unexpected.
    Failed(String),
}

/// The longest prompt text the system is given, in characters.
const MAX_REASON: usize = 256;

/// `UserConsentVerifierAvailability` as a value: `0` is available.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn availability_from(code: i32) -> Availability {
    match unavailable_reason(code) {
        None if code == 0 => Availability::Available,
        None => Availability::Unavailable(format!("Windows Hello answered with {code}.")),
        Some(reason) => Availability::Unavailable(reason.to_owned()),
    }
}

/// `UserConsentVerificationResult` as a value: `0` is verified and `6` canceled.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn outcome_from(code: i32) -> Outcome {
    match code {
        0 => Outcome::Verified,
        5 => Outcome::Failed("Too many wrong tries. Try again later.".to_owned()),
        6 => Outcome::Canceled,
        other => match unavailable_reason(other) {
            Some(reason) => Outcome::Unavailable(reason.to_owned()),
            None => Outcome::Failed(format!("Windows Hello answered with {other}.")),
        },
    }
}

/// The reasons the two enumerations share for codes 1 to 4.
#[cfg_attr(not(windows), allow(dead_code))]
fn unavailable_reason(code: i32) -> Option<&'static str> {
    match code {
        1 => Some("This PC has no Windows Hello device and no PIN is set up."),
        2 => Some(
            "Windows Hello is not set up for this account. Add a PIN in Settings > Accounts > Sign-in options.",
        ),
        3 => Some("Windows Hello is turned off by your organization."),
        4 => Some("Windows Hello is busy. Try again in a moment."),
        _ => None,
    }
}

/// Whether Windows Hello (or a PIN) can be asked for.
pub fn availability() -> Result<Availability> {
    imp::availability()
}

/// Asks the person to prove who they are, showing `reason` in the system's prompt over `window`
/// (an `HWND`; `0` picks the foreground window of this process, or its first visible window).
///
/// This waits for the answer, so call it on a thread of its own, never on the one that draws
/// the windows.
pub fn verify(window: isize, reason: &str) -> Result<Outcome> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::invalid("The prompt needs a reason to show."));
    }
    let reason: String = reason.chars().take(MAX_REASON).collect();
    imp::verify(window, &reason)
}

#[cfg(windows)]
mod imp {
    use windows::{
        Security::Credentials::UI::{
            UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
        },
        Win32::{
            Foundation::HWND,
            System::{Com::COINIT_MULTITHREADED, WinRT::IUserConsentVerifierInterop},
        },
        core::{HSTRING, Interface, factory},
    };

    use super::{Availability, Outcome, availability_from, outcome_from};
    use crate::{Result, native};

    pub(super) fn availability() -> Result<Availability> {
        // Held until the answer is in; WinRT calls need COM on the thread.
        let _com = native::Com::init(COINIT_MULTITHREADED);
        let answer: UserConsentVerifierAvailability = UserConsentVerifier::CheckAvailabilityAsync()
            .and_then(|operation| operation.get())
            .map_err(|error| native::os("CheckAvailabilityAsync", &error))?;
        Ok(availability_from(answer.0))
    }

    pub(super) fn verify(window: isize, reason: &str) -> Result<Outcome> {
        let _com = native::Com::init(COINIT_MULTITHREADED);
        let Some(owner) = native::window_of_this_process(window) else {
            return Ok(Outcome::Unavailable(
                "There is no Sid window to show the prompt over.".to_owned(),
            ));
        };
        let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
            .map_err(|error| native::os("RoGetActivationFactory(UserConsentVerifier)", &error))?;
        let message = HSTRING::from(reason);
        // The asynchronous operation answers a `UserConsentVerificationResult`.
        let operation = request(
            &interop,
            owner,
            &message,
            UserConsentVerifier::RequestVerificationAsync,
        )
        .map_err(|error| native::os("RequestVerificationForWindowAsync", &error))?;
        let result: UserConsentVerificationResult = operation
            .get()
            .map_err(|error| native::os("RequestVerificationForWindowAsync", &error))?;
        Ok(outcome_from(result.0))
    }

    /// Starts the prompt over `owner`. The operation's type comes from the `witness`, the
    /// function of the same name without a window: the `windows` crate does not re-export its
    /// `IAsyncOperation`, so it cannot be written here.
    fn request<T: Interface>(
        interop: &IUserConsentVerifierInterop,
        owner: HWND,
        message: &HSTRING,
        _witness: fn(&HSTRING) -> windows::core::Result<T>,
    ) -> windows::core::Result<T> {
        // SAFETY: `owner` may be a stale handle, which the call reports as an error.
        unsafe { interop.RequestVerificationForWindowAsync(owner, message) }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Availability, Outcome};
    use crate::{Error, Result};

    pub(super) fn availability() -> Result<Availability> {
        Err(Error::Unsupported)
    }

    pub(super) fn verify(_window: isize, _reason: &str) -> Result<Outcome> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn availability_codes_become_sentences() {
        assert_eq!(availability_from(0), Availability::Available);
        for code in 1..=4 {
            match availability_from(code) {
                Availability::Unavailable(text) => assert!(text.ends_with('.'), "{text}"),
                other => panic!("code {code} gave {other:?}"),
            }
        }
        assert!(
            matches!(availability_from(99), Availability::Unavailable(text) if text.contains("99"))
        );
    }

    #[test]
    fn result_codes_map_to_outcomes() {
        assert_eq!(outcome_from(0), Outcome::Verified);
        assert_eq!(outcome_from(6), Outcome::Canceled);
        assert!(matches!(outcome_from(5), Outcome::Failed(_)));
        for code in 1..=4 {
            assert!(
                matches!(outcome_from(code), Outcome::Unavailable(_)),
                "code {code}"
            );
        }
        assert!(matches!(outcome_from(42), Outcome::Failed(text) if text.contains("42")));
    }

    #[test]
    fn the_availability_and_the_result_name_their_reasons_alike() {
        for code in 1..=4 {
            let Availability::Unavailable(from_availability) = availability_from(code) else {
                panic!("code {code}");
            };
            let Outcome::Unavailable(from_result) = outcome_from(code) else {
                panic!("code {code}");
            };
            assert_eq!(from_availability, from_result);
        }
    }

    #[test]
    fn a_prompt_needs_a_reason() {
        assert!(matches!(verify(1, "  "), Err(Error::Invalid(_))));
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_are_unsupported() {
        assert_eq!(availability(), Err(Error::Unsupported));
        assert_eq!(verify(1, "Show saved passwords"), Err(Error::Unsupported));
    }
}
