//! Password and autofill records.

use super::*;

// ---- passwords ---------------------------------------------------------------------------------------------

/// A saved sign-in (`Login` of the private data store). Debug never prints the secrets; the memory is wiped on
/// drop.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct PasswordRecord {
    pub origin: String,
    pub username: String,
    pub password: String,
    /// The verification-code setup key or `otpauth://` address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp: Option<String>,
}

impl fmt::Debug for PasswordRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordRecord")
            .field("origin", &self.origin)
            .field("username", &"[redacted]")
            .field("password", &"[redacted]")
            .field("totp", &self.totp.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

impl Schema for PasswordRecord {
    const COLLECTION: Collection = Collection::Passwords;

    fn natural_key(&self) -> Option<String> {
        Some(format!(
            "{}\u{0}{}",
            self.origin.to_lowercase(),
            self.username
        ))
    }
}

// ---- autofill ----------------------------------------------------------------------------------------------

/// A saved address (`Address` of the private data store). Cards are never synced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressRecord {
    pub name: String,
    #[serde(default)]
    pub organization: String,
    pub street: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub postal: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub tel: String,
    #[serde(default)]
    pub email: String,
}

impl Schema for AddressRecord {
    const COLLECTION: Collection = Collection::Autofill;
}

impl AddressRecord {
    /// What makes two addresses the same when a device first joins.
    pub fn first_merge_key(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}",
            self.name.to_lowercase(),
            self.street.to_lowercase(),
            self.postal.to_lowercase()
        )
    }
}
