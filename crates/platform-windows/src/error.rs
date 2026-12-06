use std::{fmt, io};

/// What a call of this crate can answer with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The feature exists only on Windows.
    Unsupported,
    /// A Windows call failed. `code` is the `HRESULT` it returned, or the Win32 error turned into
    /// one.
    Os { call: &'static str, code: i32 },
    /// An argument that Windows would refuse or that would be unsafe to hand over, in words for a
    /// person to read.
    Invalid(String),
}

pub type Result<T> = core::result::Result<T, Error>;

impl Error {
    pub(crate) fn invalid(text: impl Into<String>) -> Self {
        Self::Invalid(text.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => formatter.write_str("This works only on Windows."),
            // The code is shown as the unsigned 32-bit pattern Windows documents it by.
            Self::Os { call, code } => {
                write!(formatter, "{call} failed with code {:#010x}.", *code as u32)
            }
            Self::Invalid(text) => formatter.write_str(text),
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for io::Error {
    fn from(error: Error) -> Self {
        let kind = match error {
            Error::Unsupported => io::ErrorKind::Unsupported,
            Error::Os { .. } => io::ErrorKind::Other,
            Error::Invalid(_) => io::ErrorKind::InvalidInput,
        };
        io::Error::new(kind, error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_os_error_names_the_call_and_the_code_in_hex() {
        let error = Error::Os {
            call: "CredReadW",
            code: 0x8007_0490_u32 as i32,
        };
        assert_eq!(error.to_string(), "CredReadW failed with code 0x80070490.");
        let small = Error::Os {
            call: "CoCreateInstance",
            code: 5,
        };
        assert_eq!(
            small.to_string(),
            "CoCreateInstance failed with code 0x00000005."
        );
    }

    #[test]
    fn the_other_errors_read_as_sentences() {
        assert_eq!(
            Error::Unsupported.to_string(),
            "This works only on Windows."
        );
        assert_eq!(Error::invalid("Too long.").to_string(), "Too long.");
    }

    #[test]
    fn errors_become_io_errors_of_the_matching_kind() {
        let kinds = [
            (Error::Unsupported, io::ErrorKind::Unsupported),
            (Error::invalid("no"), io::ErrorKind::InvalidInput),
            (Error::Os { call: "X", code: 1 }, io::ErrorKind::Other),
        ];
        for (error, kind) in kinds {
            let text = error.to_string();
            let converted = io::Error::from(error);
            assert_eq!(converted.kind(), kind);
            assert_eq!(converted.to_string(), text);
        }
    }
}
