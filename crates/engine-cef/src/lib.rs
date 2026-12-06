mod automation;
mod client;
mod cookies;
mod downloads;
mod host;
mod page;
mod page_bridge;
mod page_styles;
mod policy;
mod popups;
mod runtime;
mod scheme;
pub mod shields;
pub mod threats;

#[cfg(target_os = "macos")]
mod inspector;

#[cfg(target_os = "linux")]
mod offscreen;

pub use automation::{FileTarget, PageInteraction, PageReply, PageRequest, TranslationRequest};
pub use client::set_custom_shortcuts;
pub use downloads::{Download, DownloadAction, DownloadQuestion, DownloadState};
#[cfg(target_os = "windows")]
pub use host::capture::CapturePolicy;
#[cfg(target_os = "macos")]
pub use host::macos::capture::set_window_capture_excluded;
pub use host::{OverlayRect, Viewport};
pub use page_bridge::{FillField, PageEvent};
pub use policy::set_managed_policy;
pub use runtime::{
    BrowserTask, EnergySaver, Engine, ExtensionsPage, MessagePump, MixedContent, PageCertificate,
    ProxyRoute, Runtime, Startup, Storage,
};
pub use scheme::{Extension, InternalPage, InternalRequest};

#[cfg(target_os = "linux")]
pub use offscreen::{InputModifiers, PaintFrame, PaintFrames, PointerButton, PointerState};
