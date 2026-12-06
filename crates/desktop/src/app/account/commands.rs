use account::{Error, ErrorKind};
use url::{Host, Url};
use zeroize::Zeroizing;

pub(crate) enum Command {
    Authenticate(Authentication),
    RefreshDevices,
    SendTab {
        device: String,
        address: String,
        title: String,
    },
    AcknowledgeTab(String),
    SignOut,
    SignOutEverywhere,
    Delete(Zeroizing<String>),
    ChangePassword {
        current: Zeroizing<String>,
        new: Zeroizing<String>,
    },
    RemoveDevice(String),
}

pub(crate) struct Authentication {
    pub(super) kind: AuthenticationKind,
    pub(crate) server: String,
    pub(super) email: String,
    pub(super) device_name: String,
    pub(super) password: Zeroizing<String>,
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
            "account-remove-device" => {
                let id = field("value");
                if id.is_empty()
                    || id.len() > 128
                    || !id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                {
                    return None;
                }
                Self::RemoveDevice(id)
            }
            _ => return None,
        })
    }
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
