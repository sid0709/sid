mod breaches;
mod card;
mod keychain;
mod password_csv;
mod password_health;
mod presence;
mod records;
mod store;
mod strong_password;
mod totp;

pub(crate) use breaches::check as check_breaches;
pub(crate) use card::Card;
pub(crate) use keychain::{
    account_session, proxy_password, set_account_session, set_proxy_password,
};
pub(crate) use keychain::{crash_key, set_crash_key};
pub(crate) use keychain::{model_key, set_model_key};
pub(crate) use keychain::{set_web_risk_key, valid_web_risk_key, web_risk_key};
pub(crate) use password_csv::{read as read_password_csv, write as password_csv};
pub(crate) use presence::{
    confirm_account_deletion, confirm_card_use, confirm_device_approval, confirm_password_access,
    confirm_unlock,
};
pub(crate) use records::{Address, Login, Record, RecordKind, Summary};
pub(crate) use store::{Store, VaultSyncEdit};
pub(crate) use strong_password::strong_password;
pub(crate) use totp::Generator as CodeGenerator;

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
