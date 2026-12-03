mod agent;
mod browsing;
mod site;
mod web;

use std::{borrow::Cow, collections::HashMap, path::PathBuf};

use super::State;

type Form<'a> = HashMap<Cow<'a, str>, Cow<'a, str>>;
type Field<'a> = &'a dyn Fn(&str) -> &'a str;

pub(crate) enum Operation {
    ChooseDownloads,
    RevealDownloads,
    ClearDownloads,
    ClearCookies,
    ClearCache,
    ClearSite(String),
    RevealProfile,
    ImportProfile,
    OpenDefaultApps,
    OpenNetworkSettings,
    SetGraphicsAcceleration(bool),
    ResetShortcuts,
    DeleteDiary(String),
}

impl State {
    pub(super) fn apply_operation(&mut self, action: &str, form: &Form<'_>) -> bool {
        let field = |name: &str| form.get(name).map_or("", |value| value.as_ref());
        let value = field("value");
        let command = match (action, value) {
            ("downloads-folder", "choose") => Operation::ChooseDownloads,
            ("downloads-folder", "reveal") => Operation::RevealDownloads,
            ("reveal-profile", "open") if !self.snapshot.guest => Operation::RevealProfile,
            ("import-profile", "open") if !self.snapshot.guest => Operation::ImportProfile,
            ("default-browser", "open") => Operation::OpenDefaultApps,
            ("network-settings", "open") => Operation::OpenNetworkSettings,
            ("graphics-acceleration", value) if !self.snapshot.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                let (selected, restart_required) = self.snapshot.graphics;
                let launch = if restart_required {
                    !selected
                } else {
                    selected
                };
                self.snapshot.graphics = (enabled, launch != enabled);
                Operation::SetGraphicsAcceleration(enabled)
            }
            ("reset-shortcuts", "confirm") => Operation::ResetShortcuts,
            ("diary-delete", day) if self.snapshot.diary.iter().any(|entry| entry.day == day) => {
                self.snapshot.diary.retain(|entry| entry.day != day);
                Operation::DeleteDiary(day.into())
            }
            ("clear-data", "confirm") => return self.clear_data(&field),
            ("clear-site-data", address) => {
                let Some(origin) = browser_core::site_origin(address) else {
                    return false;
                };
                Operation::ClearSite(origin)
            }
            ("download-directory", path) if path != "default" => {
                let directory = PathBuf::from(path.trim());
                if !directory.is_absolute() || directory.to_str().is_none() {
                    return false;
                }
                self.snapshot.preferences.downloads.directory = Some(directory);
                return true;
            }
            _ => {
                return self.snapshot.change_agent(action, &field)
                    || self.snapshot.change_browsing(action, &field)
                    || self.snapshot.change_web(action, value)
                    || self.snapshot.change_site(action, &field);
            }
        };
        self.operations.push(command);
        true
    }

    fn clear_data(&mut self, field: Field<'_>) -> bool {
        let mut selected = false;
        if field("history") == "on" {
            self.snapshot.history.clear();
            self.clear_history = true;
            selected = true;
        }
        for (field_name, operation) in [
            ("downloads", Operation::ClearDownloads),
            ("cookies", Operation::ClearCookies),
            ("cache", Operation::ClearCache),
        ] {
            if field(field_name) == "on" {
                self.operations.push(operation);
                selected = true;
            }
        }
        if selected && self.operations.is_empty() {
            self.snapshot.status = Some(("Browsing history cleared.".into(), false));
        }
        selected
    }
}

fn toggle(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}
