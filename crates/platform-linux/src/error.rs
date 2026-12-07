use std::{fmt, io};

/// What a call of this crate returns.
pub type Result<T> = core::result::Result<T, Error>;

/// Why a call of this crate failed. Each message is one short English sentence that may be shown
/// to the person as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// This system has no such feature (the crate was built for a system without Unix sockets).
    Unsupported,
    /// A part of the desktop that is needed is not there: no session bus, no Secret Service, a
    /// missing `xdg-*` tool.
    Unavailable(String),
    /// The person dismissed the unlock prompt of the keyring, or it did not finish in time.
    Locked(String),
    /// A D-Bus call failed.
    Dbus {
        /// The call that failed, as `Interface.Method`.
        call: &'static str,
        message: String,
    },
    /// A file or a process failed.
    Io(String),
    /// Sid runs in a sandbox (Flatpak), which does not allow this; the message says what to do
    /// instead.
    Sandboxed(String),
    /// An argument was not acceptable.
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => formatter.write_str("This is not available on this system."),
            Self::Dbus { call, message } => {
                write!(formatter, "The desktop did not accept {call}: {message}")
            }
            Self::Unavailable(message)
            | Self::Locked(message)
            | Self::Io(message)
            | Self::Sandboxed(message)
            | Self::Invalid(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for io::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Unsupported => Self::new(io::ErrorKind::Unsupported, error),
            error => Self::other(error),
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_reads_as_one_sentence() {
        assert_eq!(
            Error::Unsupported.to_string(),
            "This is not available on this system."
        );
        assert_eq!(
            Error::Dbus {
                call: "Secret.Service.OpenSession",
                message: "timed out".into()
            }
            .to_string(),
            "The desktop did not accept Secret.Service.OpenSession: timed out"
        );
        for error in [
            Error::Unavailable("No keyring.".into()),
            Error::Locked("No keyring.".into()),
            Error::Io("No keyring.".into()),
            Error::Sandboxed("No keyring.".into()),
            Error::Invalid("No keyring.".into()),
        ] {
            assert_eq!(error.to_string(), "No keyring.");
        }
    }

    #[test]
    fn an_error_becomes_an_io_error_that_keeps_its_words() {
        let unsupported = io::Error::from(Error::Unsupported);
        assert_eq!(unsupported.kind(), io::ErrorKind::Unsupported);
        let other = io::Error::from(Error::Locked("The keyring stays locked.".into()));
        assert_eq!(other.to_string(), "The keyring stays locked.");
        assert_eq!(
            Error::from(io::Error::other("disk full")),
            Error::Io("disk full".into())
        );
    }
}
