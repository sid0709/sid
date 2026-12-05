mod card;
mod keychain;
mod password_health;
mod presence;
mod records;
mod store;
mod strong_password;

pub(crate) use card::Card;
pub(crate) use keychain::{proxy_password, set_proxy_password};
pub(crate) use presence::confirm_card_use;
pub(crate) use records::{Address, Login, Record, RecordKind, Summary};
pub(crate) use store::Store;
pub(crate) use strong_password::strong_password;

// Short-lived: a change is made, handed to the store and dropped.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Change {
    Refresh,
    Clear(Vec<RecordKind>),
    Save { id: Option<String>, record: Record },
    Delete { id: String, kind: RecordKind },
}

pub(crate) fn secure_origin(address: &str) -> Option<String> {
    browser_core::site_origin(address).filter(|url| url.starts_with("https://"))
}
