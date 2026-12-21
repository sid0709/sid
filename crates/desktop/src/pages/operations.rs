mod account;
mod agent;
mod browsing;
mod clear;
mod connect;
mod fingerprint;
mod gestures;
mod hutchpet;
mod keys;
mod lasso;
mod limits;
mod memories;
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
mod apply;
mod web;

use std::{borrow::Cow, collections::HashMap, path::PathBuf};

use super::State;

type Form<'a> = HashMap<Cow<'a, str>, Cow<'a, str>>;
type Field<'a> = &'a dyn Fn(&str) -> &'a str;

/// What Settings > Command Line asks of other programs using Sid.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ControlAction {
    Enable(bool),
    /// Debug mode: the programs let in may run the agent.
    Agent(bool),
    Revoke(PathBuf),
    Stop,
    CopyMcp,
}

pub(crate) enum Operation {
    Account(crate::app::account::Command),
    /// A Google or Microsoft sign-in for the account (`sid-server/docs/federated-sign-in.md`): the window runs it in
    /// a tab of its own, then hands the ID token to the account worker. The server comes from the form when signing in.
    AccountGoogle {
        purpose: crate::app::account::GooglePurpose,
        provider: crate::services::sign_in::Provider,
        server: Option<String>,
        device_name: String,
    },
    /// Show the code of this device's answer to a join request again, to approve or refuse it.
    AccountJoinApprove(String),
    /// Ask again whether to delete the account a deletion from the website waits for (a prompt, then Touch ID).
    AccountDeletionConfirm,
    AccountShowRecovery,
    AccountSyncNow,
    AccountReceivedTab(String, bool),
    AccountOpenDeviceTabs(String),
    AccountSyncChoice(::account::Collection, bool),
    /// Chrome's "Sync everything" (true) or "Customize sync" (false).
    AccountSyncEverything(bool),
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
    /// A pane of the system's settings; a privacy list of macOS's gets the guide under it (`app::permission_guide`).
    OpenSystemPane(crate::app::system_pane::SystemPane),
    SetBackgroundApps(bool),
    SetGraphicsAcceleration(bool),
    ResetShortcuts,
    Private(crate::private_data::Change),
    Service(crate::services::Action),
    /// Opens a site's sign-in for Connected Apps in a tab in front, and checks the sign-ins again
    /// once the tab's address no longer starts with `away_from`, or it closes.
    ConnectSignIn {
        address: String,
        away_from: String,
    },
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

fn toggle(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}
