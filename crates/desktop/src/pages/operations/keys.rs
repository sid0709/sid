//! The forms of Settings > Key Vault (docs/diary-memory-keys.md §6): a key added with its values, where a key is used
//! and when it is asked about, and a key deleted with its values. The Key Vault's file is changed, and its values are
//! kept in the system's credential store, before the page comes back.

use sid_harness::{
    diary,
    keys::{self, KeyAsk, KeyKind, NewKey},
};
use zeroize::Zeroizing;

use super::{Form, State};
use crate::{locale::message, vault::KeyCredentials};

impl State {
    /// Carries out a form of the Key Vault; false when it asks for something the Key Vault does not hold.
    pub(super) fn change_keys(&mut self, action: &str, form: &Form<'_>) -> bool {
        let field = |name: &str| form.get(name).map_or("", |value| value.as_ref());
        let Some(folder) = self.snapshot.folder.clone().filter(|_| !self.snapshot.guest) else {
            return false;
        };
        let values = KeyCredentials::of(&folder);
        let done = match action {
            "key-add" => {
                let Some(kind) = KeyKind::parse(field("kind")) else {
                    return false;
                };
                let given: Vec<(String, Zeroizing<String>)> = kind
                    .parts()
                    .iter()
                    .map(|part| {
                        let name = if *part == "value" { "value" } else { part };
                        (part.to_string(), Zeroizing::new(field(name).trim().to_owned()))
                    })
                    .collect();
                let key = NewKey {
                    label: field("label").to_owned(),
                    kind,
                    sites: vec![field("sites").to_owned()],
                    ask: KeyAsk::parse(field("ask")),
                    http: false,
                };
                let now = diary::millis(crate::window::local_now());
                keys::create(&folder, &values, key, &given, now).map(|_| ())
            }
            "key-use" => {
                let name = field("name");
                let Some(entry) = keys::load(&folder).get(name).cloned() else {
                    return false;
                };
                let ask = KeyAsk::parse(field("ask")).unwrap_or(entry.ask);
                keys::set_use(&folder, name, &[field("sites").to_owned()], ask, entry.http)
            }
            "key-delete" => keys::delete(&folder, &values, field("value")),
            _ => return false,
        };
        if let Err(said) = done {
            self.snapshot.status = Some((message(said), true));
        }
        true
    }
}
