mod account;
mod agent;
mod browsing;
mod clear;
mod fingerprint;
mod gestures;
mod lasso;
mod limits;
mod performance;
mod private;
mod routines;
mod scheduled;
mod search;
mod services;
mod site;
mod transfer;

pub(crate) use routines::RoutineAction;
pub(crate) use scheduled::{ScheduleAction, date_text, time_text};
pub(crate) use transfer::Transfer;
mod web;

use std::{borrow::Cow, collections::HashMap, path::PathBuf};

use super::State;

type Form<'a> = HashMap<Cow<'a, str>, Cow<'a, str>>;
type Field<'a> = &'a dyn Fn(&str) -> &'a str;

/// What Settings > Command Line asks of other programs using Sid.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ControlAction {
    Enable(bool),
    Revoke(PathBuf),
    Stop,
    CopyMcp,
}

pub(crate) enum Operation {
    Account(crate::app::account::Command),
    AccountShowRecovery,
    AccountSyncNow,
    AccountReceivedTab(String, bool),
    AccountOpenDeviceTabs(String),
    AccountSyncChoice(::account::Collection, bool),
    ChooseDownloads,
    RevealDownloads,
    ClearHistory(Option<u64>),
    ClearHistoryText,
    ClearDownloads(Option<u64>),
    /// The cookies made since the time, in seconds since 1970; all of them when there is none.
    ClearCookies(Option<u64>),
    ClearCache,
    ClearSite(String),
    RevealProfile,
    RevealEngineLog,
    ImportProfile,
    OpenProfile(u64),
    EditProfile(u64),
    AddProfile,
    OpenDefaultApps,
    OpenIncognito,
    OpenCertificateManager,
    SetWebRisk(Option<zeroize::Zeroizing<String>>),
    OpenNetworkSettings,
    OpenSystemPane(&'static str),
    SetBackgroundApps(bool),
    SetGraphicsAcceleration(bool),
    ResetShortcuts,
    DeleteDiary(String),
    Private(crate::private_data::Change),
    Service(crate::services::Action),
    Transfer(Transfer),
    ImportAgentFile {
        skill: bool,
    },
    ViewNote(String),
    InstallCommand,
    SetSecureDns(browser_core::SecureDns),
    SetEnergySaver(engine_cef::EnergySaver),
    CheckForUpdates,
    /// Restart into the copy an earlier update kept beside this one.
    GoBackVersion,
    AddDictionaryWord(String),
    UpdateShields,
    ClearShieldReport,
    CrashReport(crate::app::crash_reports::Action),
    EmailAlias(crate::services::alias::Action),
    IpProtection(crate::app::ip_protection::Action),
    AskHistory(String),
    SetShieldsEnabled(bool),
    BlockShieldSite(String),
    OpenExtensions(engine_cef::ExtensionsPage),
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    SetCaptureExcluded(bool),
    ActivateSearch(browser_core::InactiveSearch),
    /// A button of the downloads page, for a download.
    Download(crate::window::downloads::DownloadCommand, u32),
    SetUiLanguage(browser_core::UiLanguage),
    RevealLicenses,
    SetBlockAutoplay(bool),
    /// Ends a process of the task manager page's list.
    EndTask(i64),
    /// The cap on the memory of page scripts, in megabytes, from the next launch; zero is none.
    SetJsHeapLimit(u32),
    /// Chrome style (on) or Alloy style (off) for the pages made from the next launch.
    SetRuntimeStyle(bool),
    /// Pins an extension to the toolbar, or takes it off.
    PinExtension(String, bool),
    SetReduceMotion(bool),
    /// Gives a command new keys, or its default with none.
    SetShortcut(String, String),
    ResetKeyShortcuts,
    ExportBookmarks,
    /// Copy, show, export or import saved passwords.
    Password(crate::window::PasswordAction),
    /// A change to the bookmark folders.
    Bookmarks(crate::window::BookmarkEdit),
    /// A change to the collections, or a file or text made of them.
    Collections(crate::window::CollectionEdit),
    /// A change to the highlights, or a file or text made of them, or a page to go to.
    Annotations(crate::window::AnnotationEdit),
    /// A change to the profile's web apps.
    WebApps(crate::window::WebAppEdit),
    /// Other programs using Sid.
    Control(ControlAction),
    /// A scheduled task to run now, or an action of a run that waits for a yes.
    Schedule(ScheduleAction),
    /// Replay a recorded routine, or turn it into a prompt.
    Routine(RoutineAction),
    /// Open a Tor window, install Tor, or start it again.
    Tor(crate::app::tor::Action),
}

impl State {
    pub(super) fn apply_operation(&mut self, action: &str, form: &Form<'_>) -> bool {
        let field = |name: &str| form.get(name).map_or("", |value| value.as_ref());
        let value = field("value");
        let command = match (action, value) {
            (name, value) if name.starts_with("ip-protection-") && !self.snapshot.guest => {
                let Some(action) = crate::app::ip_protection::Action::parse(name, value) else {
                    return false;
                };
                Operation::IpProtection(action)
            }
            (name, value) if name.starts_with("alias-") && !self.snapshot.guest => {
                let Some(action) = crate::services::alias::Action::parse(name, value) else {
                    return false;
                };
                Operation::EmailAlias(action)
            }
            ("crash-report-send", "send") if !self.snapshot.guest => {
                Operation::CrashReport(crate::app::crash_reports::Action::Send)
            }
            ("crash-report-consent", value) if !self.snapshot.guest => {
                let Some(consent) = crate::app::crash_reports::Consent::parse(value) else {
                    return false;
                };
                Operation::CrashReport(crate::app::crash_reports::Action::Consent(consent))
            }
            ("crash-report-delete", value) if !self.snapshot.guest && value.len() <= 128 => {
                Operation::CrashReport(crate::app::crash_reports::Action::Delete(value.to_owned()))
            }
            ("crash-report-configure", _) if !self.snapshot.guest => {
                Operation::CrashReport(crate::app::crash_reports::Action::Configure {
                    address: field("address").to_owned(),
                    key: zeroize::Zeroizing::new(field("key").trim().to_owned()),
                })
            }
            ("open-incognito", "open") => Operation::OpenIncognito,
            ("web-risk-enable", _) if !self.snapshot.guest => {
                let key = field("web-risk-key").trim();
                if !crate::private_data::valid_web_risk_key(key) {
                    return false;
                }
                Operation::SetWebRisk(Some(zeroize::Zeroizing::new(key.to_owned())))
            }
            ("web-risk-disable", "off") if !self.snapshot.guest => Operation::SetWebRisk(None),
            ("manage-certificates", "open") if !self.snapshot.guest => {
                Operation::OpenCertificateManager
            }
            ("system-pane", key) => {
                let Some(address) = crate::app::system_pane::SystemPane::from_key(key)
                    .and_then(crate::app::system_pane::SystemPane::address)
                else {
                    return false;
                };
                Operation::OpenSystemPane(address)
            }
            ("background-apps", value) if cfg!(target_os = "macos") && !self.snapshot.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                Operation::SetBackgroundApps(enabled)
            }
            ("block-autoplay", value) if !self.snapshot.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                self.snapshot.block_autoplay = enabled;
                Operation::SetBlockAutoplay(enabled)
            }
            ("end-task", id) if !self.snapshot.guest => {
                // Only a process the page listed, and Chromium lets be ended.
                let Some(id) = id.parse::<i64>().ok().filter(|id| {
                    self.snapshot
                        .tasks
                        .iter()
                        .any(|task| task.id == *id && task.can_end)
                }) else {
                    return false;
                };
                Operation::EndTask(id)
            }
            ("js-heap-limit", value) if !self.snapshot.guest => {
                let Some(megabytes) = limits::js_heap_limit(value) else {
                    return false;
                };
                self.snapshot.js_heap_limit_mb = megabytes;
                Operation::SetJsHeapLimit(megabytes)
            }
            ("runtime-style", value) if !self.snapshot.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                self.snapshot.runtime_style = if enabled {
                    browser_core::RuntimeStyle::Chrome
                } else {
                    browser_core::RuntimeStyle::Alloy
                };
                Operation::SetRuntimeStyle(enabled)
            }
            ("pin-extension", value) if !self.snapshot.guest => {
                // `<id>:on` pins, `<id>:off` takes it off the toolbar.
                let Some((id, pin)) = value.split_once(':') else {
                    return false;
                };
                if !engine_cef::is_extension_id(id) {
                    return false;
                }
                let Some(pin) = toggle(pin) else {
                    return false;
                };
                Operation::PinExtension(id.to_owned(), pin)
            }
            ("shortcut-set", _) => {
                let name = field("name");
                if !browser_core::REMAPPABLE
                    .iter()
                    .any(|command| command.name == name)
                {
                    return false;
                }
                Operation::SetShortcut(name.to_owned(), field("keys").trim().to_owned())
            }
            ("shortcuts-reset", "confirm") => Operation::ResetKeyShortcuts,
            ("reduce-motion", value) => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                self.snapshot.reduce_motion = enabled;
                Operation::SetReduceMotion(enabled)
            }
            ("ui-language", key) => {
                let Some(language) = browser_core::UiLanguage::from_key(key) else {
                    return false;
                };
                self.snapshot.ui_language = language;
                Operation::SetUiLanguage(language)
            }
            ("download", value) => {
                let Some((command, id)) = crate::window::downloads::DownloadCommand::parse(value)
                else {
                    return false;
                };
                Operation::Download(command, id)
            }
            ("downloads-folder", "choose") => Operation::ChooseDownloads,
            ("downloads-folder", "reveal") => Operation::RevealDownloads,
            ("reveal-engine-log", "open") if !self.snapshot.guest => Operation::RevealEngineLog,
            ("reveal-licenses", "open") => Operation::RevealLicenses,
            ("bookmarks-export", "export") if !self.snapshot.guest => Operation::ExportBookmarks,
            ("control-enabled", value) if !self.snapshot.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                self.snapshot.control.enabled = enabled;
                Operation::Control(ControlAction::Enable(enabled))
            }
            ("control-revoke", path) if !self.snapshot.guest && !path.is_empty() => {
                Operation::Control(ControlAction::Revoke(PathBuf::from(path)))
            }
            ("control-stop", "stop") => Operation::Control(ControlAction::Stop),
            ("control-copy-mcp", "copy") => Operation::Control(ControlAction::CopyMcp),
            (
                "bookmark-folder-add"
                | "bookmark-folder-rename"
                | "bookmark-folder-delete"
                | "bookmark-move"
                | "bookmark-edit",
                _,
            ) if !self.snapshot.guest => {
                let Some(edit) = crate::window::BookmarkEdit::parse(action, &field) else {
                    return false;
                };
                Operation::Bookmarks(edit)
            }
            (action, _) if action.starts_with("webapp-") && !self.snapshot.guest => {
                let Some(edit) = crate::window::WebAppEdit::parse(action, &field) else {
                    return false;
                };
                Operation::WebApps(edit)
            }
            (action, _) if action.starts_with("annotation-") && !self.snapshot.guest => {
                let Some(edit) = crate::window::AnnotationEdit::parse(action, &field) else {
                    return false;
                };
                Operation::Annotations(edit)
            }
            (action, _) if action.starts_with("collection-") && !self.snapshot.guest => {
                let Some(edit) = crate::window::CollectionEdit::parse(action, &field) else {
                    return false;
                };
                Operation::Collections(edit)
            }
            ("passwords-export", "export") if !self.snapshot.guest => {
                Operation::Password(crate::window::PasswordAction::Export)
            }
            ("passwords-breaches", "check") if !self.snapshot.guest => {
                Operation::Password(crate::window::PasswordAction::CheckBreaches)
            }
            ("passwords-import", "import") if !self.snapshot.guest => {
                Operation::Password(crate::window::PasswordAction::Import)
            }
            ("password-copy" | "password-show" | "password-code", _) if !self.snapshot.guest => {
                let Some(id) = private::record_id(&field) else {
                    return false;
                };
                Operation::Password(match action {
                    "password-copy" => crate::window::PasswordAction::Copy(id),
                    "password-code" => crate::window::PasswordAction::CopyCode(id),
                    _ => crate::window::PasswordAction::Show(id),
                })
            }
            ("reveal-profile", "open") if !self.snapshot.guest => Operation::RevealProfile,
            ("import-profile", "open") if !self.snapshot.guest => Operation::ImportProfile,
            ("profile-add", "open") if !self.snapshot.guest => Operation::AddProfile,
            ("profile-open" | "profile-edit", id) if !self.snapshot.guest => {
                let Ok(id) = id.parse::<u64>() else {
                    return false;
                };
                if !self
                    .snapshot
                    .profiles
                    .iter()
                    .any(|profile| profile.id == id)
                {
                    return false;
                }
                if action == "profile-open" {
                    Operation::OpenProfile(id)
                } else {
                    Operation::EditProfile(id)
                }
            }
            ("default-browser", "open") if !self.snapshot.guest => Operation::OpenDefaultApps,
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
            ("schedule-run" | "schedule-allow" | "schedule-skip" | "schedule-stop", value)
                if !self.snapshot.guest =>
            {
                let Some(operation) = scheduled::action(action, value) else {
                    return false;
                };
                Operation::Schedule(operation)
            }
            ("routine-replay" | "routine-prompt" | "routine-stop", value)
                if !self.snapshot.guest =>
            {
                let Some(operation) = routines::action(action, value) else {
                    return false;
                };
                Operation::Routine(operation)
            }
            ("tor-open", "open") if !self.snapshot.guest => {
                Operation::Tor(crate::app::tor::Action::Open)
            }
            ("tor-install", "install") if !self.snapshot.guest => {
                Operation::Tor(crate::app::tor::Action::Install)
            }
            ("tor-retry", "retry") if !self.snapshot.guest => {
                Operation::Tor(crate::app::tor::Action::Retry)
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
            ("energy-saver", key)
                if !self.snapshot.guest && self.snapshot.energy_saver.is_some() =>
            {
                let mode = match key {
                    "off" => engine_cef::EnergySaver::Off,
                    "on" | "low" => engine_cef::EnergySaver::LowBattery,
                    "unplugged" => engine_cef::EnergySaver::Unplugged,
                    "always" => engine_cef::EnergySaver::Always,
                    _ => return false,
                };
                Operation::SetEnergySaver(mode)
            }
            ("check-updates", "check") => Operation::CheckForUpdates,
            ("go-back-version", "go") => Operation::GoBackVersion,
            ("open-extensions", target) if !self.snapshot.guest => {
                let page = match target {
                    "manager" => engine_cef::ExtensionsPage::Manager,
                    "store" => engine_cef::ExtensionsPage::Store,
                    "shortcuts" => engine_cef::ExtensionsPage::Shortcuts,
                    id if id.len() == 32
                        && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte)) =>
                    {
                        engine_cef::ExtensionsPage::Details(id.into())
                    }
                    _ => return false,
                };
                Operation::OpenExtensions(page)
            }
            ("shields-update", "update") => {
                self.snapshot.shields.status.updating = true;
                Operation::UpdateShields
            }
            ("history-ask", question) if !question.trim().is_empty() => {
                Operation::AskHistory(question.trim().chars().take(300).collect())
            }
            ("history-text-clear", "confirm") if !self.snapshot.guest => {
                Operation::ClearHistoryText
            }
            ("shields-report-clear", "confirm") => {
                self.snapshot.shield_report = Default::default();
                Operation::ClearShieldReport
            }
            ("shields-enabled", value) => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                self.snapshot.shields.rules.enabled = enabled;
                Operation::SetShieldsEnabled(enabled)
            }
            ("shields-block-site", site) => {
                self.snapshot.shields.rules.set_blocking(site, true);
                Operation::BlockShieldSite(site.into())
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            ("capture-exclusion", value) if cfg!(target_os = "macos") || !self.snapshot.guest => {
                let Some(exclude) = toggle(value) else {
                    return false;
                };
                // The answer draws the switch as it was turned; the window then makes it so.
                self.snapshot.exclude_from_capture = exclude;
                Operation::SetCaptureExcluded(exclude)
            }
            ("site-search-activate", host) if !self.snapshot.guest => {
                let Some(entry) = self
                    .snapshot
                    .preferences
                    .inactive_searches
                    .iter()
                    .find(|entry| entry.host == host)
                else {
                    return false;
                };
                Operation::ActivateSearch(entry.clone())
            }
            ("site-search-dismiss", host) if !self.snapshot.guest => {
                return self.snapshot.preferences.dismiss_search(host);
            }
            ("spellcheck-add", word) => {
                let word = word.trim();
                if word.is_empty()
                    || word.len() > 99
                    || !word.chars().any(char::is_alphabetic)
                    || !word.chars().all(|character| {
                        character.is_alphabetic() || matches!(character, '\'' | '’' | '-')
                    })
                {
                    return false;
                }
                Operation::AddDictionaryWord(word.into())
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
                return self.snapshot.change_performance(action, &field)
                    || self.snapshot.change_limits(action, &field)
                    || self.snapshot.change_schedule(action, &field)
                    || self.snapshot.change_routine(action, &field)
                    || self.snapshot.change_gestures(action, &field)
                    || self.snapshot.change_lasso(action, &field)
                    || self.snapshot.change_autofill(action, value)
                    || self.snapshot.change_ai(action, value)
                    || self.snapshot.change_agent(action, &field)
                    || search::change(&mut self.snapshot.preferences, action, &field)
                    || self.snapshot.change_browsing(action, &field)
                    || self.snapshot.change_web(action, value)
                    || self.snapshot.change_site(action, &field);
            }
        };
        self.operations.push(command);
        true
    }
}

fn toggle(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}
