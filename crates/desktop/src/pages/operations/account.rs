use std::collections::HashMap;

use zeroize::Zeroizing;

use crate::app::account::Command;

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
        let command = if action == "account-show-recovery" && field("value") == "show" {
            Operation::AccountShowRecovery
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
