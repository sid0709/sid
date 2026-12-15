//! Chrome's saved addresses ("Addresses and more"), from the profile's `Web Data`. They are not
//! sealed, so no Keychain is asked. Chrome has kept them in several layouts over the years; each
//! that this profile's database has is read:
//!
//! - `addresses` with `address_type_tokens` (Chrome 120 and later), and the account's addresses in
//!   the same layout in `Account Web Data` when Chrome keeps one;
//! - `local_addresses` with `local_addresses_type_tokens`, and `contact_info` with
//!   `contact_info_type_tokens` (Chrome 112 to 119);
//! - `autofill_profiles` with its `autofill_profile_names`, `_emails` and `_phones` (earlier).
//!
//! A token's `type` is Chromium's `FieldType` number.

use std::{collections::HashSet, path::Path};

use rusqlite::{Connection, OpenFlags};

use crate::private_data::Address;

// Chromium's `FieldType` (components/autofill/core/browser/field_types.h).
const NAME_FIRST: i64 = 3;
const NAME_MIDDLE: i64 = 4;
const NAME_LAST: i64 = 5;
const NAME_FULL: i64 = 7;
const EMAIL_ADDRESS: i64 = 9;
const PHONE_HOME_WHOLE_NUMBER: i64 = 14;
const ADDRESS_HOME_LINE1: i64 = 30;
const ADDRESS_HOME_LINE2: i64 = 31;
const ADDRESS_HOME_CITY: i64 = 33;
const ADDRESS_HOME_STATE: i64 = 34;
const ADDRESS_HOME_ZIP: i64 = 35;
const ADDRESS_HOME_COUNTRY: i64 = 36;
const COMPANY_NAME: i64 = 60;
const ADDRESS_HOME_STREET_ADDRESS: i64 = 77;

/// The longest value kept from a field.
const LONGEST: usize = 300;

/// The addresses of Chrome's profile at `profile` that `saved` (the vault's, by
/// [`fingerprint`]) does not have yet.
pub(super) fn read(profile: &Path, saved: &HashSet<String>) -> Result<Vec<Address>, String> {
    let mut found = Vec::new();
    for name in ["Web Data", "Account Web Data"] {
        let path = profile.join(name);
        if path.is_file() {
            found.extend(addresses_in(&path).map_err(|error| error.to_string())?);
        }
    }
    let mut known = saved.clone();
    found.retain(|address| {
        let mark = fingerprint(address);
        !mark.is_empty() && known.insert(mark)
    });
    Ok(found)
}

/// What makes two addresses the same one: the name, street and postal code, ignoring case and
/// spacing. Empty for an address with none of them, which is not brought.
pub(crate) fn fingerprint(address: &Address) -> String {
    let squash = |text: &str| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let parts = [
        squash(&address.name),
        squash(&address.street),
        squash(&address.postal),
    ];
    if parts.iter().all(String::is_empty) {
        return String::new();
    }
    parts.join("\u{1f}")
}

fn addresses_in(path: &Path) -> Result<Vec<Address>, rusqlite::Error> {
    // Chrome holds the database open: read a copy, as for history and passwords.
    let copy = crate::profile_picker::import::sources::snapshot(path)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    let db = Connection::open_with_flags(
        &copy.1,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut found = Vec::new();
    for (table, tokens) in [
        ("addresses", "address_type_tokens"),
        ("local_addresses", "local_addresses_type_tokens"),
        ("contact_info", "contact_info_type_tokens"),
    ] {
        if has_table(&db, table)? && has_table(&db, tokens)? {
            found.extend(from_tokens(&db, table, tokens)?);
        }
    }
    if found.is_empty() && has_table(&db, "autofill_profiles")? {
        found.extend(from_profiles(&db)?);
    }
    Ok(found)
}

fn has_table(db: &Connection, name: &str) -> Result<bool, rusqlite::Error> {
    db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|count| count > 0)
}

/// Addresses kept as one row per address and one token per field.
fn from_tokens(
    db: &Connection,
    table: &str,
    tokens: &str,
) -> Result<Vec<Address>, rusqlite::Error> {
    // The names come from the fixed list above, never from the file.
    let mut guids = db.prepare(&format!("SELECT guid FROM {table}"))?;
    let guids: Vec<String> = guids
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut fields = db.prepare(&format!(
        "SELECT type, COALESCE(value, '') FROM {tokens} WHERE guid = ?1"
    ))?;
    let mut found = Vec::new();
    for guid in guids {
        let pairs: Vec<(i64, String)> = fields
            .query_map([&guid], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        found.push(address_of(&pairs));
    }
    Ok(found)
}

/// Addresses of the layout before Chrome 112.
fn from_profiles(db: &Connection) -> Result<Vec<Address>, rusqlite::Error> {
    let mut rows = db.prepare(
        "SELECT guid, COALESCE(company_name, ''), COALESCE(street_address, ''), COALESCE(city, ''), \
         COALESCE(state, ''), COALESCE(zipcode, ''), COALESCE(country_code, '') FROM autofill_profiles",
    )?;
    let profiles: Vec<[String; 7]> = rows
        .query_map([], |row| {
            Ok([
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ])
        })?
        .collect::<Result<_, _>>()?;
    let first = |sql: &str, guid: &str| -> Result<String, rusqlite::Error> {
        if !has_table(db, sql.split_whitespace().nth(3).unwrap_or_default())? {
            return Ok(String::new());
        }
        let mut query = db.prepare(sql)?;
        let mut rows = query.query([guid])?;
        Ok(match rows.next()? {
            Some(row) => row.get::<_, Option<String>>(0)?.unwrap_or_default(),
            None => String::new(),
        })
    };
    let mut found = Vec::new();
    for [guid, company, street, city, state, zip, country] in profiles {
        let name = first(
            "SELECT full_name FROM autofill_profile_names WHERE guid = ?1",
            &guid,
        )?;
        let email = first(
            "SELECT email FROM autofill_profile_emails WHERE guid = ?1",
            &guid,
        )?;
        let tel = first(
            "SELECT number FROM autofill_profile_phones WHERE guid = ?1",
            &guid,
        )?;
        found.push(Address {
            name: clean(&name),
            organization: clean(&company),
            street: clean(&street),
            city: clean(&city),
            region: clean(&state),
            postal: clean(&zip),
            country: clean(&country),
            tel: clean(&tel),
            email: clean(&email),
        });
    }
    Ok(found)
}

/// An address from its fields, by Chromium's field numbers.
fn address_of(pairs: &[(i64, String)]) -> Address {
    let get = |kind: i64| {
        pairs
            .iter()
            .find(|(field, value)| *field == kind && !value.trim().is_empty())
            .map(|(_, value)| clean(value))
            .unwrap_or_default()
    };
    let name = match get(NAME_FULL) {
        full if !full.is_empty() => full,
        _ => [get(NAME_FIRST), get(NAME_MIDDLE), get(NAME_LAST)]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    };
    let street = match get(ADDRESS_HOME_STREET_ADDRESS) {
        whole if !whole.is_empty() => whole,
        _ => [get(ADDRESS_HOME_LINE1), get(ADDRESS_HOME_LINE2)]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    };
    Address {
        name,
        organization: get(COMPANY_NAME),
        street,
        city: get(ADDRESS_HOME_CITY),
        region: get(ADDRESS_HOME_STATE),
        postal: get(ADDRESS_HOME_ZIP),
        country: get(ADDRESS_HOME_COUNTRY),
        tel: get(PHONE_HOME_WHOLE_NUMBER),
        email: get(EMAIL_ADDRESS),
    }
}

fn clean(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(LONGEST)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web_data(folder: &Path, sql: &str) {
        let db = Connection::open(folder.join("Web Data")).unwrap();
        db.execute_batch(sql).unwrap();
    }

    #[test]
    fn addresses_of_each_layout_are_read_once() {
        let folder = tempfile::tempdir().unwrap();
        web_data(
            folder.path(),
            "CREATE TABLE addresses (guid VARCHAR PRIMARY KEY);
             CREATE TABLE address_type_tokens (guid VARCHAR, type INTEGER, value VARCHAR);
             INSERT INTO addresses VALUES ('a'), ('b'), ('empty');
             INSERT INTO address_type_tokens VALUES
               ('a', 7, 'Ada Lovelace'), ('a', 77, '12 St James''s Square'), ('a', 33, 'London'),
               ('a', 35, 'SW1Y 4JH'), ('a', 36, 'GB'), ('a', 9, 'ada@example.org'), ('a', 14, '+44 20 1234'),
               ('b', 3, 'Grace'), ('b', 5, 'Hopper'), ('b', 30, '1 Navy Way'), ('b', 31, 'Suite 2'),
               ('b', 60, 'US Navy'), ('b', 35, '20350');",
        );
        let found = read(folder.path(), &HashSet::new()).unwrap();
        assert_eq!(found.len(), 2);
        let ada = &found[0];
        assert_eq!(ada.name, "Ada Lovelace");
        assert_eq!(ada.street, "12 St James's Square");
        assert_eq!(
            (ada.city.as_str(), ada.postal.as_str()),
            ("London", "SW1Y 4JH")
        );
        assert_eq!(
            (ada.email.as_str(), ada.tel.as_str()),
            ("ada@example.org", "+44 20 1234")
        );
        let grace = &found[1];
        assert_eq!(grace.name, "Grace Hopper");
        assert_eq!(grace.street, "1 Navy Way\nSuite 2");
        assert_eq!(grace.organization, "US Navy");

        // What the vault has is left out, compared without case or spacing.
        let saved = HashSet::from([fingerprint(&Address {
            name: "ada  LOVELACE".into(),
            street: "12 St James's Square".into(),
            postal: "sw1y 4jh".into(),
            ..empty()
        })]);
        let found = read(folder.path(), &saved).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Grace Hopper");
    }

    #[test]
    fn the_layout_before_chrome_112_is_read() {
        let folder = tempfile::tempdir().unwrap();
        web_data(
            folder.path(),
            "CREATE TABLE autofill_profiles (guid VARCHAR, company_name VARCHAR, street_address VARCHAR,
               city VARCHAR, state VARCHAR, zipcode VARCHAR, country_code VARCHAR);
             CREATE TABLE autofill_profile_names (guid VARCHAR, full_name VARCHAR);
             CREATE TABLE autofill_profile_emails (guid VARCHAR, email VARCHAR);
             INSERT INTO autofill_profiles VALUES ('x', 'Acme', '5 Main St', 'Springfield', 'IL', '62701', 'US');
             INSERT INTO autofill_profile_names VALUES ('x', 'Homer Simpson');
             INSERT INTO autofill_profile_emails VALUES ('x', 'homer@example.org');",
        );
        let found = read(folder.path(), &HashSet::new()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Homer Simpson");
        assert_eq!(found[0].region, "IL");
        assert_eq!(found[0].email, "homer@example.org");
        assert!(found[0].tel.is_empty());
    }

    fn empty() -> Address {
        Address {
            name: String::new(),
            organization: String::new(),
            street: String::new(),
            city: String::new(),
            region: String::new(),
            postal: String::new(),
            country: String::new(),
            tel: String::new(),
            email: String::new(),
        }
    }
}
