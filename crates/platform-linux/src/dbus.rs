//! What the D-Bus users of this crate share: the session bus and the mapping of zbus errors.

use std::time::Duration;

use zbus::blocking::{Connection, connection::Builder};

use crate::{Error, Result};

/// How long one method call may take before it is given up. The keyring's unlock prompt is not
/// a method call: it is waited for separately.
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Connects to the person's session bus.
pub(crate) fn session(timeout: Duration) -> Result<Connection> {
    Builder::session()
        .and_then(|builder| builder.method_timeout(timeout).build())
        .map_err(|error| {
            Error::Unavailable(format!(
                "The desktop's session bus is not reachable ({error})."
            ))
        })
}

/// An error of a call to `call`, in this crate's words. A service that is not running is
/// `Unavailable`, anything else is the desktop's own answer.
pub(crate) fn call_error(call: &'static str, error: zbus::Error) -> Error {
    if let zbus::Error::MethodError(name, _, _) = &error
        && matches!(
            name.as_str(),
            "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
        )
    {
        return Error::Unavailable(format!("The desktop service for {call} is not running."));
    }
    Error::Dbus {
        call,
        message: error.to_string(),
    }
}
