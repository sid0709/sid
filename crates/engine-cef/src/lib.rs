mod automation;
mod cdp_bridge;
mod client;
mod cookies;
mod devtools;
mod diagnostics;
mod downloads;
mod extensions;
mod host;
mod page;
mod page_bridge;
mod page_styles;
mod policy;
mod popups;
mod runtime;
mod runtime_style;
mod scheme;
mod session_fetch;
pub mod shields;
pub mod sid_engine;
pub mod threats;

mod history_text;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod inspector;

#[cfg(target_os = "linux")]
mod offscreen;

pub use automation::{
    AnnotateRequest, FileTarget, LimitRequest, PageInteraction, PageReply, PageRequest,
    TranslationRequest,
};
pub use client::set_custom_shortcuts;
pub use devtools::DevToolsPanel;
pub use diagnostics::{bring_back_lost_windows, line as diagnostic, report_time, window_snapshot};
pub use downloads::{Download, DownloadAction, DownloadProgress, DownloadQuestion, DownloadState};
pub use extensions::{
    extension_page, is_extension_id, permission_texts as extension_permission_texts,
};
#[cfg(target_os = "windows")]
pub use host::capture::CapturePolicy;
#[cfg(target_os = "macos")]
pub use host::macos::capture::set_window_capture_excluded;
pub use host::{Notch, OverlayRect, Viewport};
pub use page_bridge::{FillField, PageEvent};
pub use policy::{allows_sync, set_managed_policy};
pub use runtime::{
    BrowserTask, EnergySaver, Engine, ExtensionRequest, ExtensionsPage, MessagePump, MixedContent,
    PageCertificate, ProxyRoute, Runtime, Startup, Storage, TaskKind,
};
pub use runtime_style::chrome_style_active;
pub use scheme::{Extension, InternalPage, InternalRequest, Paper};
pub use session_fetch::SessionRequest;
pub use sid_engine::actions::{ActionSnapshot, ExtensionAction, RunOutcome};
pub use sid_engine::install::InstallOutcome;
pub use sid_engine::storage::{
    Items as ExtensionStorageItems, StorageArea as ExtensionStorageArea,
};

#[cfg(target_os = "linux")]
pub use offscreen::{InputModifiers, PaintFrame, PaintFrames, PointerButton, PointerState};

/// Keeps every page window see-through, or lets them show again: Sid hides its windows while
/// ⌘Q is held to quit, until the keys come up.
#[cfg(target_os = "macos")]
pub fn hide_page_windows(hidden: bool) {
    host::macos::chrome::hide_all(hidden);
}
