//! The settings of a profile as an archive carries them, and putting them back.

use super::*;

/// Profile fields that are not settings: the library, which an archive carries on its own, and
/// what the profile records as it is used.
pub(super) const NOT_SETTINGS: [&str; 7] = [
    "bookmarks",
    "history",
    "reading_list",
    "shortcuts",
    "diary",
    "saved_groups",
    "recently_closed",
];

/// The settings of a profile as an archive carries them.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfileSettings(Map<String, Value>);

impl ProfileSettings {
    pub fn capture(profile: &Profile) -> Self {
        let mut fields = to_fields(profile).unwrap_or_default();
        fields.retain(|name, _| !NOT_SETTINGS.contains(&name.as_str()));
        leave_out_seed(&mut fields);
        if let Some(Value::Object(preferences)) = fields.get_mut("preferences") {
            preferences.remove("account");
        }
        Self(fields)
    }

    /// `profile` with the archive's settings in place of its own. A setting the archive lacks,
    /// because an older Sid made it, takes its default.
    pub fn replaced(&self, profile: &Profile) -> Result<Profile, String> {
        let mut fields = to_fields(profile)?;
        fields.retain(|name, _| NOT_SETTINGS.contains(&name.as_str()));
        for (name, value) in &self.0 {
            if !NOT_SETTINGS.contains(&name.as_str()) {
                fields.insert(name.clone(), value.clone());
            }
        }
        rebuild(fields, profile)
    }

    /// `profile` with what the archive sets added where the profile has not chosen itself: a
    /// setting the profile still has at its default takes the archive's value, a site the
    /// profile has no rule for takes the archive's rule, and every other setting stays.
    pub fn merged(&self, profile: &Profile) -> Result<Profile, String> {
        let mut fields = to_fields(profile)?;
        let defaults = to_fields(&Profile::default())?;
        for (name, incoming) in &self.0 {
            if NOT_SETTINGS.contains(&name.as_str()) {
                continue;
            }
            match (fields.get_mut(name), defaults.get(name)) {
                (Some(local), Some(default)) => fill(local, default, incoming),
                // Not a setting this Sid knows by default: the profile has it, so it stays.
                (Some(_), None) => {}
                (None, _) => {
                    fields.insert(name.clone(), incoming.clone());
                }
            }
        }
        rebuild(fields, profile)
    }
}

/// Puts `incoming` where `local` is still what a new profile has. Settings made of named parts
/// go part by part; a part a map has for one site (a zoom, a rule) is kept when the profile
/// has one for that site.
fn fill(local: &mut Value, default: &Value, incoming: &Value) {
    match (local, default, incoming) {
        (Value::Object(local), Value::Object(default), Value::Object(incoming)) => {
            for (name, value) in incoming {
                match (local.get_mut(name), default.get(name)) {
                    (Some(mine), Some(base)) => fill(mine, base, value),
                    (Some(_), None) => {}
                    (None, _) => {
                        local.insert(name.clone(), value.clone());
                    }
                }
            }
        }
        (local, default, incoming) => {
            if local == default {
                *local = incoming.clone();
            }
        }
    }
}

/// The seed of a profile's fingerprint protection is its own: it stays out of an archive, so that
/// two profiles (or two people) never get the same noise and cannot be told to be the same.
fn leave_out_seed(fields: &mut Map<String, Value>) {
    if let Some(Value::Object(web)) = fields
        .get_mut("preferences")
        .and_then(|preferences| preferences.get_mut("web"))
    {
        web.remove("fingerprint_seed");
    }
}

fn to_fields(profile: &Profile) -> Result<Map<String, Value>, String> {
    match serde_json::to_value(profile) {
        Ok(Value::Object(fields)) => Ok(fields),
        _ => Err("This profile's settings could not be read.".into()),
    }
}

/// The profile the fields make, with the history `current` has: it is kept beside the
/// settings, and is not among them.
fn rebuild(fields: Map<String, Value>, current: &Profile) -> Result<Profile, String> {
    let mut next: Profile = serde_json::from_value(Value::Object(fields))
        .map_err(|_| "The settings in this archive could not be read.".to_owned())?;
    next.history.clone_from(&current.history);
    sanitize(&mut next, current);
    Ok(next)
}

/// Puts back what `current` had for a setting whose value an archive could not have chosen
/// through the settings pages: it would not reach a header, an address bar or a search.
fn sanitize(next: &mut Profile, current: &Profile) {
    let web = &mut next.preferences.web;
    if !valid_user_agent(&web.user_agent) {
        web.user_agent
            .clone_from(&current.preferences.web.user_agent);
    }
    if !valid_time_zone(&web.time_zone) {
        web.time_zone.clone_from(&current.preferences.web.time_zone);
    }
    // The profile's own seed stays, whatever an archive made by another tool says: the level may
    // travel, the seed never does (a profile that has none makes its own when it needs one).
    web.fingerprint_seed
        .clone_from(&current.preferences.web.fingerprint_seed);
    let preferences = &mut next.preferences;
    // The address and collection consents belong to this device's account session.
    preferences.account.clone_from(&current.preferences.account);
    // A downloads folder of another computer means nothing on this one.
    if preferences
        .downloads
        .directory
        .as_ref()
        .is_some_and(|folder| !folder.is_dir())
    {
        preferences
            .downloads
            .directory
            .clone_from(&current.preferences.downloads.directory);
    }
    for (address, before) in [
        (&mut preferences.home_url, &current.preferences.home_url),
        (
            &mut preferences.new_tab_url,
            &current.preferences.new_tab_url,
        ),
    ] {
        if !address.is_empty() && web_address(address).is_none() {
            address.clone_from(before);
        }
    }
    preferences
        .startup_pages
        .retain(|address| web_address(address).is_some());
    let mut keywords = HashSet::new();
    preferences.site_searches = std::mem::take(&mut preferences.site_searches)
        .into_iter()
        .filter_map(|search| SiteSearch::new(&search.name, &search.keyword, &search.template))
        .filter(|search| keywords.insert(search.keyword.clone()))
        .collect();
}
