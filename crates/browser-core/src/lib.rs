#![forbid(unsafe_code)]

mod annotations;
mod calc;
mod cookies;
mod download_safety;
mod engine;
mod gestures;
mod history_digest;
mod internal;
mod key_chord;
mod omnibox;
mod pet;
mod plain_path;
mod preferences;
mod profile;
mod profiles;
mod proxy;
mod routine;
mod schedule;
mod sensitive;

mod session;
mod shield_report;
mod tabs;
mod text_fragment;
mod threats;
mod tracking;
mod url_filter;
pub mod web_apps;

pub use annotations::{
    Annotation, Annotations, Found as AnnotationFound, HighlightColor,
    LONGEST_NOTE as ANNOTATION_NOTE_LIMIT, PageAnnotations, locate_all as locate_annotations,
    markdown as annotations_markdown, page_key as annotation_key,
};
pub use calc::instant_answer;
pub use cookies::cookie_created_since;
pub use download_safety::{DownloadWarning, download_warning};
pub use engine::{
    BrowserShortcut, EditCommand, EngineEvent, LinkTarget, Navigation, NavigationCommand,
    PageMedia, PageMenu, PageMenuItem, PermissionPrompt, RendererExit,
};
pub use gestures::{
    Clock as MenuClock, DEFAULT_THRESHOLD as GESTURE_DEFAULT_THRESHOLD,
    Direction as GestureDirection, GestureAction, GesturePreferences,
    MAX_THRESHOLD as GESTURE_MAX_THRESHOLD, MIN_THRESHOLD as GESTURE_MIN_THRESHOLD, MenuHold,
    Release as MenuRelease, patterns as gesture_patterns,
};
pub use history_digest::history_digest;
pub use internal::{
    BuiltinGroup, BuiltinPage, CHROMIUM_EMBEDDED_PAGES, InternalUrl, Route, builtin_pages, route,
};
pub use key_chord::{KeyChord, REMAPPABLE, RESERVED, Remappable, Reserved, taken_by, taken_keys};
pub use omnibox::{
    NEW_TAB, navigation_address, resolve_address, resolve_address_with_search, resolve_web_address,
    search_address, web_address,
};
pub use pet::{HutchPetPreferences, PetCharacter, PetSize};
pub use plain_path::plain_path;
pub use preferences::{AccountPreferences, PendingExtension};
pub use preferences::AskAnywhere;
pub use preferences::{
    AUTOMATIC_DOWNLOAD_TYPES, AgentNote, AgentPreferences, AgentSettings, AgentViewMode,
    AnswerDepth, AutofillPreferences, BrowserPreferences, DEFAULT_AGENT_MODEL, DEFAULT_CAPTCHA_MODEL,
    DownloadPreferences, HistoryTextPreferences, InactiveSearch, LassoHotkey, LassoMode,
    LassoPreferences, LassoShortcut, ManagedPolicy, OPENAI_AGENT_MODEL, PerformancePreferences,
    RuntimePreferences, RuntimeStyle, SecureDns, ShieldPreferences, SitePermission,
    SitePreferences, SiteRule, SiteSearch, StartMotion, TRANSLATION_LANGUAGES, ThemeTint,
    TintColor, ToolbarButtons, USER_AGENTS, UiLanguage, WebPreferences, automatic_download_type,
    automation, automation_switches, model_id, remote_debugging_port, shield_host, site_origin,
    translation_language, user_agent_preset, valid_time_zone, valid_user_agent,
};
pub use preferences::{
    CPU_SLOWDOWNS, CustomNetwork, JS_HEAP_CHOICES_MB, MAX_JS_HEAP_MB, MAX_KBPS, MAX_LATENCY_MS,
    MIN_JS_HEAP_MB, MIN_KBPS, NetworkConditions, NetworkPreset, ResourceLimits, SLEEP_MINUTES,
    cpu_slowdown_factor, js_flags,
};
pub use preferences::{
    EngineIdentity, FingerprintLevel, engine_identity, seed_from_bytes, valid_seed,
};
pub use preferences::{IpProtection, IpProtectionMode};
pub use profile::{
    Bookmark, BookmarkBar, HISTORY_LIMIT, ImportMode, Link, Profile, ProfileFiles, ProfileSettings,
    ProfileTransfer, SearchEngine, Theme, TransferCounts, bookmark_tree, bookmarks_html,
};
pub use profile::{Clip, ClipKind, collections};
pub use profiles::{MAX_PICTURE, ProfileDirectory, ProfileIdentity, is_picture};
pub use proxy::{ProxyKind, ProxySettings};
pub use routine::{
    Action as RoutineAction, ImportError as RoutineImportError, Line as RoutineLine, MAX_ROUTINES,
    Pause as RoutinePause, Routine, Step as RoutineStep, Target as RoutineTarget,
};
pub use schedule::build as build_schedule;
pub use schedule::clip as clip_text;
pub use schedule::due as schedules_due;
pub use schedule::{
    Approval, Ask, Due, GRACE_MINUTES, MAX_SCHEDULES, Moment, Refusal, Reminded, Repeat, RunRecord,
    RunStatus, Schedule, ScheduleKind, ScheduleState, Step, Verdict, Weekday, address_allowed,
    judge, site_host, start_address, web_host,
};
pub use schedule::{
    Form as ScheduleForm, parse_time as parse_time_of_day, unique_id as unique_schedule_id,
};
pub use sensitive::{Sensitivity, is_secret_field};
pub use web_apps::{AppBounds, WebApp};

pub use session::Session;
pub use shield_report::{REPORT_DAYS, ShieldDay, ShieldReport};
pub use tabs::{
    CONTAINERS, ClosedEntry, ClosedRecord, ClosedTab, DropAt, GroupColor, SavedGroup, Tab, TabId,
    Tabs, container_color,
};
pub use text_fragment::text_fragment_link;
pub use threats::{
    Threat, ThreatList, ThreatSource, ThreatWarning, canonical_host, threat_expressions,
    warning_address, warning_address_from, warning_details,
};
pub use tracking::clean_link;
pub use url_filter::UrlFilter;
