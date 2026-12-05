use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutofillPreferences {
    pub logins: bool,
    pub cards: bool,
    pub addresses: bool,
    /// Offer to save a sign-in a page sends, and a strong password for a new one.
    pub save_logins: bool,
    /// The sites the person told never to offer saving a sign-in for, as origins.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub never_save: Vec<String>,
}

impl Default for AutofillPreferences {
    fn default() -> Self {
        Self {
            logins: true,
            cards: true,
            addresses: true,
            save_logins: true,
            never_save: Vec::new(),
        }
    }
}

impl AutofillPreferences {
    /// Whether a sign-in sent on `origin` may be offered for saving.
    pub fn offers_saving(&self, origin: &str) -> bool {
        self.save_logins && !self.never_save.iter().any(|site| site == origin)
    }

    /// Never offers saving a sign-in for `origin` again.
    pub fn never_save_on(&mut self, origin: &str) {
        if !self.never_save.iter().any(|site| site == origin) {
            self.never_save.push(origin.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AutofillPreferences;

    #[test]
    fn saving_is_offered_until_a_site_is_refused_or_it_is_turned_off() {
        let mut preferences: AutofillPreferences =
            serde_json::from_str(r#"{"logins":true}"#).unwrap();
        assert!(preferences.offers_saving("https://shop.example"));
        preferences.never_save_on("https://shop.example");
        preferences.never_save_on("https://shop.example");
        assert_eq!(preferences.never_save.len(), 1);
        assert!(!preferences.offers_saving("https://shop.example"));
        assert!(preferences.offers_saving("https://mail.example"));
        preferences.save_logins = false;
        assert!(!preferences.offers_saving("https://mail.example"));
    }
}
