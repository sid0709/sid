use crate::{
    pages::{
        PageSnapshot,
        operations::{Field, toggle},
    },
    private_data::{Address, Card, Change, Login, Record, RecordKind, secure_origin},
};

/// The saved entry a form names: 22 URL-safe characters, as the store makes them.
pub(super) fn record_id(field: Field<'_>) -> Option<String> {
    let value = field("id");
    (value.len() == 22
        && value
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_')))
    .then(|| value.to_owned())
}

pub(super) fn change(action: &str, field: Field<'_>) -> Option<Change> {
    let id = || record_id(field);
    let kind = match field("kind") {
        "login" => Some(RecordKind::Login),
        "card" => Some(RecordKind::Card),
        "address" => Some(RecordKind::Address),
        "note" => Some(RecordKind::Note),
        _ => None,
    };
    match action {
        "private-refresh" => return Some(Change::Refresh),
        "private-delete" => {
            return Some(Change::Delete {
                id: id()?,
                kind: kind?,
            });
        }
        "private-save" => {}
        _ => return None,
    }
    let id = if field("id").is_empty() {
        None
    } else {
        Some(id()?)
    };
    let record = match kind? {
        RecordKind::Login => {
            let origin = secure_origin(field("origin"))?;
            let username = bounded(field, "username")?;
            let password = field("password");
            if username.is_empty() || password.is_empty() || password.len() > 2048 {
                return None;
            }
            let key = field("totp").trim();
            let totp = if key.is_empty() {
                None
            } else if key.len() <= 1000 && crate::private_data::CodeGenerator::parse(key).is_some()
            {
                Some(key.to_owned())
            } else {
                return None;
            };
            Record::Login(Login {
                origin,
                username,
                password: password.into(),
                totp,
                older_sync_version: false,
            })
        }
        RecordKind::Card => Record::Card(Card::new(
            field("name"),
            field("number"),
            field("month"),
            field("year"),
        )?),
        RecordKind::Address => Record::Address(address(field)?),
        RecordKind::Note => {
            let title = bounded(field, "title")?;
            let text = field("value").trim();
            if title.is_empty() || text.is_empty() || text.len() > 4000 {
                return None;
            }
            Record::Note(browser_core::AgentNote {
                title,
                text: text.into(),
            })
        }
        _ => return None,
    };
    Some(Change::Save { id, record })
}

fn bounded(field: Field<'_>, name: &str) -> Option<String> {
    let value = field(name).trim();
    (value.len() <= 400 && !value.contains('\0')).then(|| value.to_owned())
}

fn address(field: Field<'_>) -> Option<Address> {
    let name = bounded(field, "name")?;
    let street = bounded(field, "street")?;
    let country = bounded(field, "country")?;
    if name.is_empty()
        || street.is_empty()
        || (!country.is_empty()
            && (country.len() != 2 || !country.bytes().all(|ch| ch.is_ascii_alphabetic())))
    {
        return None;
    }
    Some(Address {
        name,
        street,
        country: country.to_ascii_uppercase(),
        organization: bounded(field, "organization")?,
        city: bounded(field, "city")?,
        region: bounded(field, "region")?,
        postal: bounded(field, "postal")?,
        tel: bounded(field, "tel")?,
        email: bounded(field, "email")?,
    })
}

impl PageSnapshot {
    pub(super) fn change_autofill(&mut self, action: &str, value: &str) -> bool {
        let Some(enabled) = toggle(value).filter(|_| !self.guest) else {
            return false;
        };
        let fill = &mut self.preferences.autofill;
        match action {
            "fill-logins" => fill.logins = enabled,
            "save-logins" => fill.save_logins = enabled,
            "fill-cards" => fill.cards = enabled,
            "fill-addresses" => fill.addresses = enabled,
            _ => return false,
        }
        true
    }
}
