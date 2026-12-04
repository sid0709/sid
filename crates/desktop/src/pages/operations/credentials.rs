use zeroize::Zeroizing;

use crate::sidebar::settings::{Change, Provider};

use super::Field;

pub(super) fn change(action: &str, field: Field<'_>) -> Option<Change> {
    match action {
        "agent-credentials-provider" => Provider::from_key(field("value")).map(Change::Select),
        "agent-credentials-remove" => Provider::from_key(field("value")).map(Change::Remove),
        "agent-credentials-save" => {
            let key = field("value").trim();
            if !(8..=512).contains(&key.len()) || !key.bytes().all(|byte| byte.is_ascii_graphic()) {
                return None;
            }
            let provider = Provider::from_key(field("provider"))?;
            Some(Change::Save(provider, Zeroizing::new(key.into())))
        }
        _ => None,
    }
}
