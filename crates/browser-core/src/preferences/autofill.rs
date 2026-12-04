use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutofillPreferences {
    pub logins: bool,
    pub cards: bool,
    pub addresses: bool,
}

impl Default for AutofillPreferences {
    fn default() -> Self {
        Self {
            logins: true,
            cards: true,
            addresses: true,
        }
    }
}
