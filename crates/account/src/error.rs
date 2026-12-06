//! The one error type of the library, and the coarse kinds a screen can switch on.

use std::fmt;

/// What went wrong, as a screen would put it. Stable; new kinds may be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The email or password (or recovery key) is wrong.
    InvalidCredentials,
    /// Too many wrong tries for this email; `Error::retry_after` says when.
    Locked,
    /// Too many requests; `Error::retry_after` says when.
    RateLimited,
    /// An account with this email exists already.
    EmailTaken,
    /// The server is closed to new sign-ups, or wants another invite.
    RegistrationClosed,
    /// The account's server storage is full.
    QuotaExceeded,
    /// This device is no longer signed in (removed, signed out elsewhere, session revoked).
    SignedOut,
    /// The server needs the email address verified first.
    EmailUnverified,
    /// The server could not be reached or the connection broke.
    Offline,
    /// This device's clock is too far ahead for the server to accept its records.
    ClockSkew,
    /// The input is not acceptable (a bad address, an empty password, a mistyped recovery key).
    Invalid,
    /// The server's answer could not be understood or does not check out (a hostile or newer server).
    Protocol,
    /// The local store failed.
    Store,
    /// Anything else the server refused.
    Server,
}

/// Why a call failed.
#[derive(Debug)]
pub enum Error {
    /// The input is not acceptable. The text names the problem, never a secret.
    Invalid(&'static str),
    /// A recovery key was typed wrong (its check did not match).
    RecoveryKeyTypo,
    /// A cryptographic check failed: a ciphertext did not open, a key was refused. Never carries data.
    Crypto(&'static str),
    /// The server answered with an error.
    Api {
        status: u16,
        code: String,
        message: String,
        retry_after: Option<u64>,
    },
    /// No answer: the network, TLS or a timeout. The text is for logs.
    Network(String),
    /// The server's answer is not what the protocol says.
    Protocol(String),
    /// No session is held: the person has to sign in.
    SignedOut,
    /// The store behind the sync engine failed.
    Store(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// The kind a screen switches on.
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Invalid(_) | Self::RecoveryKeyTypo => ErrorKind::Invalid,
            Self::Crypto(_) | Self::Protocol(_) => ErrorKind::Protocol,
            Self::Network(_) => ErrorKind::Offline,
            Self::SignedOut => ErrorKind::SignedOut,
            Self::Store(_) => ErrorKind::Store,
            Self::Api { status, code, .. } => match (*status, code.as_str()) {
                (_, "invalid_credentials") => ErrorKind::InvalidCredentials,
                (_, "locked") => ErrorKind::Locked,
                (_, "rate_limited") | (429, _) => ErrorKind::RateLimited,
                (_, "email_taken") => ErrorKind::EmailTaken,
                (_, "registration_closed") => ErrorKind::RegistrationClosed,
                (_, "quota_exceeded") => ErrorKind::QuotaExceeded,
                (_, "invalid_refresh") | (_, "unauthorized") => ErrorKind::SignedOut,
                (_, "email_unverified") => ErrorKind::EmailUnverified,
                (_, "bad_timestamp") => ErrorKind::ClockSkew,
                (400, _) => ErrorKind::Invalid,
                _ => ErrorKind::Server,
            },
        }
    }

    /// Seconds to wait before trying again, when the server said so.
    pub fn retry_after(&self) -> Option<u64> {
        match self {
            Self::Api { retry_after, .. } => *retry_after,
            _ => None,
        }
    }

    /// Whether trying the same call again later can work (no answer, a busy or restarting server).
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Network(_) => true,
            Self::Api { status, .. } => matches!(*status, 429 | 500 | 502 | 503 | 504),
            _ => false,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "invalid input: {what}"),
            Self::RecoveryKeyTypo => f.write_str("the recovery key has a typing mistake"),
            Self::Crypto(what) => write!(f, "cryptographic check failed: {what}"),
            Self::Api {
                status,
                code,
                message,
                ..
            } => write!(f, "the server refused ({status} {code}): {message}"),
            Self::Network(what) => write!(f, "no answer from the server: {what}"),
            Self::Protocol(what) => write!(f, "unexpected answer from the server: {what}"),
            Self::SignedOut => f.write_str("not signed in"),
            Self::Store(what) => write!(f, "local store failed: {what}"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(status: u16, code: &str) -> Error {
        Error::Api {
            status,
            code: code.into(),
            message: String::new(),
            retry_after: Some(7),
        }
    }

    #[test]
    fn kinds_follow_the_codes_of_the_protocol() {
        assert_eq!(
            api(401, "invalid_credentials").kind(),
            ErrorKind::InvalidCredentials
        );
        assert_eq!(api(429, "locked").kind(), ErrorKind::Locked);
        assert_eq!(api(429, "rate_limited").kind(), ErrorKind::RateLimited);
        assert_eq!(api(413, "quota_exceeded").kind(), ErrorKind::QuotaExceeded);
        assert_eq!(api(401, "invalid_refresh").kind(), ErrorKind::SignedOut);
        assert_eq!(api(409, "email_taken").kind(), ErrorKind::EmailTaken);
        assert_eq!(api(500, "internal").kind(), ErrorKind::Server);
        assert_eq!(Error::Network("x".into()).kind(), ErrorKind::Offline);
        assert_eq!(api(429, "locked").retry_after(), Some(7));
    }

    #[test]
    fn only_transport_and_busy_failures_are_transient() {
        assert!(Error::Network("reset".into()).is_transient());
        assert!(api(503, "unavailable").is_transient());
        assert!(api(429, "rate_limited").is_transient());
        assert!(!api(401, "invalid_credentials").is_transient());
        assert!(!Error::SignedOut.is_transient());
    }
}
