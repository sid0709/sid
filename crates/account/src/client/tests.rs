use super::*;

fn is_send_sync<T: Send + Sync>() {}
fn is_send<T: Send>() {}

#[test]
fn the_handles_can_cross_threads() {
    is_send_sync::<Account>();
    is_send_sync::<AccountConfig>();
    is_send_sync::<SessionState>();
    is_send::<crate::sync::SyncEngine<crate::sync::MemoryStore>>();
    is_send::<crate::events::EventStream>();
}

#[test]
fn a_short_password_is_refused_before_anything_is_sent() {
    // The server address would be refused too; the password check comes first and needs no network.
    let config = AccountConfig::new("https://sid.invalid", "Mac", "macos");
    assert!(matches!(
        Account::register(config.clone(), "kim@example.com", "short"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        Account::recover(
            config,
            "kim@example.com",
            "not a key",
            "long enough password"
        ),
        Err(Error::RecoveryKeyTypo)
    ));
}
