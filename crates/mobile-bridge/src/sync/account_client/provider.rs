//! The common sync interface of the account.

use super::*;

impl SyncProvider for MobileAccount {
    fn signed_in(&self) -> bool {
        lock(&self.projection).account.email.is_some()
    }

    fn devices(&self) -> Vec<MobileDevice> {
        lock(&self.projection).devices.clone()
    }

    fn remote_tabs(&self) -> Vec<MobileRemoteTab> {
        lock(&self.projection).tabs.clone()
    }

    fn send_tab(&self, device_id: String, title: String, address: String) -> Result<(), SyncError> {
        if !valid_page(&address) {
            return Err(SyncError::Failed {
                reason: "only web pages can be sent".into(),
            });
        }
        self.operate(|device| {
            device
                .sync
                .account()
                .send_tab(&device_id, &address, &safe_title(&title))
        })
    }
}
