//! Linux user check. Not built yet: no prompt is shown, so card autofill goes ahead as before.

pub(super) async fn confirm_card_use() -> Result<(), String> {
    Ok(())
}

/// With no check of who is at the computer, saved passwords are not shown, copied or exported.
pub(super) async fn confirm_password_access(_reason: &str) -> Result<(), String> {
    Err("Sid cannot yet check who is using this computer here, so saved passwords are not shown, copied or exported.".into())
}

/// Private windows are locked only where Sid can check who is at the computer.
/// Nothing here can ask who is at the computer; the person already compared the codes and approved.
pub(super) async fn confirm_device_approval() -> Result<(), String> {
    Ok(())
}

/// The person answered Sid's own question; nothing here can ask who is at the computer.
pub(super) async fn confirm_account_deletion() -> Result<(), String> {
    Ok(())
}

pub(super) async fn confirm_unlock() -> Result<(), String> {
    Err("Sid cannot yet check who is using this computer here.".into())
}
