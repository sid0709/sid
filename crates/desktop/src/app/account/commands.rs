use account::{Error, ErrorKind, IdentityToken};
use url::{Host, Url};
use zeroize::Zeroizing;

pub(crate) enum Command {
    Authenticate(Authentication),
    RefreshDevices,
    AcknowledgeTab(String),
    SignOut,
    SignOutEverywhere,
    Delete(Zeroizing<String>),
    ChangePassword {
        current: Zeroizing<String>,
        new: Zeroizing<String>,
    },
    RemoveDevice(String),
    /// A Google sign-in the window finished (`sid-server/docs/federated-sign-in.md` 4.1).
    ProviderSignIn {
        server: String,
        device_name: String,
        token: IdentityToken,
    },
    /// The person agreed to make an account for the identity that had none, with the invite code of a server closed
    /// to the public when there is one.
    CreateWithProvider {
        invite: Option<String>,
    },
    /// The person gave up the provider sign-in: the offered sign-up, or the device waiting for the key.
    CancelProvider,
    /// Ask the other devices again, after a refusal or a request that ran out.
    RequestJoin,
    UnlockWithRecovery(Zeroizing<String>),
    UnlockWithPassword(Zeroizing<String>),
    /// New keys when every device and the recovery key are lost; erases what was synced.
    StartOver(IdentityToken),
    DeleteWithIdentity(IdentityToken),
    LinkIdentity(IdentityToken),
    /// This device opens another device's request for the key: it gives its nonce and waits for the code.
    OpenJoin(String),
    /// Grants the key after the person said the codes match and passed Touch ID. Never from a page.
    GrantJoin(String),
    DenyJoin(String),
    /// Says yes to a deletion asked for on the website, after a prompt and Touch ID. Never from a page.
    ConfirmDeletion,
    /// Keeps the account: the waiting deletion is cancelled.
    CancelDeletion,
    /// End-to-end encryption off: the server keeps a copy of the account key. Only the person's own choice.
    StoreKeyCopy,
    /// End-to-end encryption on, after a fresh sign-in: a new recovery key, and the server's copy goes.
    TurnOnEndToEnd(IdentityToken),
}

/// What a Google sign-in started from Settings is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GooglePurpose {
    SignIn,
    StartOver,
    Delete,
    Link,
    EndToEnd,
}

pub(crate) struct Authentication {
    pub(super) kind: AuthenticationKind,
    pub(crate) server: String,
    pub(super) email: String,
    pub(super) device_name: String,
    pub(super) password: Zeroizing<String>,
    /// The invite code of a closed beta, when the server asks for one (only a registration sends it).
    pub(super) invite: Option<String>,
}

pub(super) enum AuthenticationKind {
    Register,
    SignIn,
    Recover(Zeroizing<String>),
}

impl Command {
    pub(crate) fn parse(action: &str, field: impl Fn(&str) -> String) -> Option<Self> {
        let exact = |expected| field("value") == expected;
        let secret = |name| {
            let value = Zeroizing::new(field(name));
            (!value.is_empty() && value.len() <= 1024).then_some(value)
        };
        Some(match action {
            "account-register" | "account-login" | "account-recover" => {
                let server = server_address(&field("server"))?;
                let device_name = field("device-name").trim().to_owned();
                if device_name.chars().count() > 60 || device_name.chars().any(char::is_control) {
                    return None;
                }
                let email = field("email");
                let email = email.trim();
                if email.is_empty() || email.len() > 254 {
                    return None;
                }
                let invite = field("invite");
                let invite = invite.trim();
                if invite.len() > 128 || invite.chars().any(char::is_control) {
                    return None;
                }
                let kind = match action {
                    "account-register" => AuthenticationKind::Register,
                    "account-recover" => AuthenticationKind::Recover(secret("recovery")?),
                    _ => AuthenticationKind::SignIn,
                };
                Self::Authenticate(Authentication {
                    kind,
                    server,
                    email: email.to_owned(),
                    device_name,
                    password: secret("password")?,
                    invite: (action == "account-register" && !invite.is_empty())
                        .then(|| invite.to_owned()),
                })
            }
            "account-refresh-devices" if exact("refresh") => Self::RefreshDevices,
            "account-sign-out" if exact("confirm") => Self::SignOut,
            "account-sign-out-everywhere" if exact("confirm") => Self::SignOutEverywhere,
            "account-delete" if exact("confirm") => Self::Delete(secret("password")?),
            "account-change-password" => Self::ChangePassword {
                current: secret("password")?,
                new: secret("new-password")?,
            },
            "account-remove-device" => Self::RemoveDevice(identifier(field("value"))?),
            "account-google-create" if exact("confirm") => Self::CreateWithProvider {
                invite: invite_code(&field("invite"))?,
            },
            "account-google-cancel" if exact("confirm") => Self::CancelProvider,
            "account-join-again" if exact("ask") => Self::RequestJoin,
            "account-pending-recovery" => Self::UnlockWithRecovery(secret("recovery")?),
            "account-pending-password" => Self::UnlockWithPassword(secret("password")?),
            "account-join-open" => Self::OpenJoin(identifier(field("value"))?),
            "account-join-deny" => Self::DenyJoin(identifier(field("value"))?),
            "account-deletion-cancel" if exact("confirm") => Self::CancelDeletion,
            "account-end-to-end-off" if exact("confirm") => Self::StoreKeyCopy,
            _ => return None,
        })
    }
}

/// An invite code as typed: trimmed, none when empty; refused when too long or with control characters.
fn invite_code(value: &str) -> Option<Option<String>> {
    let value = value.trim();
    if value.len() > 128 || value.chars().any(char::is_control) {
        return None;
    }
    Some((!value.is_empty()).then(|| value.to_owned()))
}

/// An id the server gave (a device's, a join request's): base64url characters only.
pub(crate) fn identifier(id: String) -> Option<String> {
    (!id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')))
    .then_some(id)
}

pub(crate) fn server_address(value: &str) -> Option<String> {
    let value = value.trim();
    if value.len() > 400 || value.contains('\\') {
        return None;
    }
    let url = Url::parse(value).ok()?;
    if !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let localhost = match url.host()? {
        Host::Domain(host) => host == "localhost" || host.ends_with(".localhost"),
        Host::Ipv4(host) => host == std::net::Ipv4Addr::LOCALHOST,
        Host::Ipv6(host) => host.is_loopback(),
    };
    match url.scheme() {
        "https" => {}
        "http" if localhost => {}
        _ => return None,
    }
    Some(url.as_str().trim_end_matches('/').to_owned())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    Account {
        kind: ErrorKind,
        retry_after: Option<u64>,
    },
    Credentials,
    LocalSync,
}

impl Failure {
    pub(super) fn for_sync(error: &Error) -> Self {
        match error.kind() {
            ErrorKind::Store => Self::LocalSync,
            kind => Self::Account {
                kind,
                retry_after: error.retry_after(),
            },
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        if error.kind() == ErrorKind::Store {
            Self::Credentials
        } else {
            Self::Account {
                kind: error.kind(),
                retry_after: error.retry_after(),
            }
        }
    }
}
