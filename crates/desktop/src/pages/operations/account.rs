use std::collections::HashMap;

use zeroize::Zeroizing;

use crate::{
    app::account::{Command, GooglePurpose, server_address},
    services::sign_in::Provider,
};

use super::{Operation, State};

impl State {
    pub(crate) fn apply_account_operation(&mut self, action: &str, form: &str) -> bool {
        if self.snapshot.guest || !self.snapshot.policy.policy.allows_sync() {
            return false;
        }
        let fields: HashMap<_, _> = url::form_urlencoded::parse(form.as_bytes())
            .map(|(key, value)| (key, Zeroizing::new(value.into_owned())))
            .collect();
        let field = |name: &str| fields.get(name).map_or("", |value| value.as_str());
        let command = if let Some((purpose, provider)) = provider_sign_in(action, field("value")) {
            let (server, device_name) = if purpose == GooglePurpose::SignIn {
                let Some(server) = server_address(field("server")) else {
                    return false;
                };
                let name = field("device-name").trim();
                if name.chars().count() > 60 || name.chars().any(char::is_control) {
                    return false;
                }
                (Some(server), name.to_owned())
            } else {
                (None, String::new())
            };
            Operation::AccountGoogle {
                purpose,
                provider,
                server,
                device_name,
            }
        } else if action == "account-deletion-confirm" && field("value") == "show" {
            Operation::AccountDeletionConfirm
        } else if action == "account-join-approve" {
            let Some(id) = crate::app::account::identifier(field("value").to_owned()) else {
                return false;
            };
            Operation::AccountJoinApprove(id)
        } else if action == "account-show-recovery" && field("value") == "show" {
            Operation::AccountShowRecovery
        } else if matches!(
            action,
            "account-inbox-open" | "account-inbox-dismiss" | "account-open-device-tabs"
        ) {
            let id = field("value");
            if id.is_empty()
                || id.len() > 128
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            {
                return false;
            }
            if action == "account-open-device-tabs" {
                Operation::AccountOpenDeviceTabs(id.into())
            } else {
                Operation::AccountReceivedTab(id.into(), action == "account-inbox-open")
            }
        } else if action == "account-sync-now" && field("value") == "sync" {
            Operation::AccountSyncNow
        } else if action == "account-sync-mode" {
            let Some(everything) = sync_everything(field("value")) else {
                return false;
            };
            Operation::AccountSyncEverything(everything)
        } else if let Some(key) = action.strip_prefix("account-sync-") {
            let Some(collection) = ::account::Collection::from_name(key) else {
                return false;
            };
            if !crate::app::account::sync::CHOICES
                .iter()
                .any(|(choice, _)| *choice == collection)
            {
                return false;
            }
            let on = match field("value") {
                "on" => true,
                "off" => false,
                _ => return false,
            };
            Operation::AccountSyncChoice(collection, on)
        } else {
            let Some(command) = Command::parse(action, |name| field(name).to_owned()) else {
                return false;
            };
            Operation::Account(command)
        };
        self.operations.push(command);
        self.pending = true;
        true
    }
}

/// A sign-in with Google or Microsoft a page asks for (`account-google`, `account-microsoft-link`, ...), and what for.
fn provider_sign_in(action: &str, value: &str) -> Option<(GooglePurpose, Provider)> {
    let (provider, rest) = Provider::ALL.into_iter().find_map(|provider| {
        let rest = action
            .strip_prefix("account-")?
            .strip_prefix(provider.name())?;
        Some((provider, rest))
    })?;
    let purpose = match (rest, value) {
        ("", _) => GooglePurpose::SignIn,
        ("-start-over", "confirm") => GooglePurpose::StartOver,
        ("-delete", "confirm") => GooglePurpose::Delete,
        ("-link", "link") => GooglePurpose::Link,
        ("-e2ee", "confirm") => GooglePurpose::EndToEnd,
        _ => return None,
    };
    Some((purpose, provider))
}

/// The choice of Chrome's "Manage what you sync": "Sync everything" or "Customize sync".
fn sync_everything(value: &str) -> Option<bool> {
    match value {
        "everything" => Some(true),
        "customize" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{GooglePurpose, Provider, provider_sign_in};

    #[test]
    fn google_and_microsoft_sign_ins_are_asked_for_the_same_way() {
        assert_eq!(
            provider_sign_in("account-google", ""),
            Some((GooglePurpose::SignIn, Provider::Google))
        );
        assert_eq!(
            provider_sign_in("account-microsoft", ""),
            Some((GooglePurpose::SignIn, Provider::Microsoft))
        );
        assert_eq!(
            provider_sign_in("account-microsoft-link", "link"),
            Some((GooglePurpose::Link, Provider::Microsoft))
        );
        assert_eq!(
            provider_sign_in("account-microsoft-delete", "confirm"),
            Some((GooglePurpose::Delete, Provider::Microsoft))
        );
        assert_eq!(
            provider_sign_in("account-google-start-over", "confirm"),
            Some((GooglePurpose::StartOver, Provider::Google))
        );
        assert_eq!(
            provider_sign_in("account-google-e2ee", "confirm"),
            Some((GooglePurpose::EndToEnd, Provider::Google))
        );
        // Unconfirmed, other actions of the same name, and providers this computer has no sign-in for.
        assert_eq!(provider_sign_in("account-microsoft-delete", ""), None);
        assert_eq!(provider_sign_in("account-google-create", "confirm"), None);
        assert_eq!(provider_sign_in("account-google-cancel", "confirm"), None);
        assert_eq!(provider_sign_in("account-apple", ""), None);
        assert_eq!(provider_sign_in("account-googlex", ""), None);
    }

    #[test]
    fn the_sync_mode_is_everything_or_customize_and_nothing_else() {
        assert_eq!(super::sync_everything("everything"), Some(true));
        assert_eq!(super::sync_everything("customize"), Some(false));
        assert_eq!(super::sync_everything(""), None);
        assert_eq!(super::sync_everything("on"), None);
    }
}
