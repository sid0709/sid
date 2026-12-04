mod agent;
mod browsing;
mod lasso;
mod performance;
mod private;
mod services;
mod site;
mod transfer;

pub(crate) use transfer::Transfer;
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
    Private(crate::private_data::Change),
    Service(crate::services::Action),
    Transfer(Transfer),
    ImportAgentFile { skill: bool },
    ViewNote(String),
    InstallCommand,
    SetSecureDns(browser_core::SecureDns),
    CheckForUpdates,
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
            ("profile-transfer", mode) if !self.snapshot.guest => {
                let Some(transfer) = transfer::action(mode, &field) else {
                    return false;
                };
                Operation::Transfer(transfer)
            }
            ("agent-import", "note") if !self.snapshot.guest => {
                Operation::ImportAgentFile { skill: false }
            }
            ("agent-import", "skill") if !self.snapshot.guest => {
                Operation::ImportAgentFile { skill: true }
            }
            ("agent-view-note", id)
                if !self.snapshot.guest
                    && self.snapshot.private_rows.iter().any(|row| {
                        row.id == id && row.kind == crate::private_data::RecordKind::Note
                    }) =>
            {
                Operation::ViewNote(id.into())
            }
            ("cli-install", "install") => Operation::InstallCommand,
            ("secure-dns", key) if !self.snapshot.guest && self.snapshot.secure_dns.is_some() => {
                let Some((mode, _, _)) = browser_core::SecureDns::OPTIONS
                    .into_iter()
                    .find(|(_, word, _)| *word == key)
                else {
                    return false;
                };
                Operation::SetSecureDns(mode)
            }
            ("check-updates", "check") => Operation::CheckForUpdates,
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
            (action, _) if action.starts_with("service-") && !self.snapshot.guest => {
                let Some(action) = services::action(action, &field) else {
                    return false;
                };
                Operation::Service(action)
            }
            (action, _) if action.starts_with("private-") && !self.snapshot.guest => {
                let Some(change) = private::change(action, &field) else {
                    return false;
                };
                Operation::Private(change)
            }
            _ => {
                return self.snapshot.change_performance(action, value)
                    || self.snapshot.change_lasso(action, value)
                    || self.snapshot.change_autofill(action, value)
                    || self.snapshot.change_agent(action, &field)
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
        if !self.snapshot.guest {
            use crate::private_data::{Change, RecordKind};
            let kinds: Vec<_> = [
                ("saved-logins", RecordKind::Login),
                ("saved-cards", RecordKind::Card),
                ("saved-addresses", RecordKind::Address),
            ]
            .into_iter()
            .filter(|(name, _)| field(name) == "on")
            .map(|(_, kind)| kind)
            .collect();
            if !kinds.is_empty() {
                self.operations
                    .push(Operation::Private(Change::Clear(kinds)));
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
