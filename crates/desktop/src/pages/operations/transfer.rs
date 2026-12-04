use zeroize::Zeroizing;

use crate::profile_transfer::Remote;

use super::Field;

pub(crate) enum Transfer {
    Export(Zeroizing<String>),
    Import(Zeroizing<String>),
    Sync(Remote, Zeroizing<String>),
}

pub(super) fn action(mode: &str, field: Field<'_>) -> Option<Transfer> {
    let passphrase = field("passphrase");
    if passphrase.chars().count() < 12 || passphrase.len() > 1024 {
        return None;
    }
    let passphrase = Zeroizing::new(passphrase.into());
    match mode {
        "export" => Some(Transfer::Export(passphrase)),
        "import" => Some(Transfer::Import(passphrase)),
        "sync" => Some(Transfer::Sync(
            Remote::new(field("endpoint"), field("user"), field("password"))?,
            passphrase,
        )),
        _ => None,
    }
}
