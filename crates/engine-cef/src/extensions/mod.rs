//! Chrome extensions in Sid's pages. Chromium's own extension system runs them once the pages are
//! of Chrome style (`docs/chrome-runtime.md`); this module is what Sid adds around it: the list of
//! what is installed, the toolbar's pins, and the Web Store's install button in Sid's name.

mod manager;
mod native_messaging;
mod permissions;
mod popup;
mod profile;
mod records;
mod side_panel;
mod store;
pub(crate) mod store_labels;
mod strays;

pub(crate) use manager::manager_logo_script;
pub(crate) use native_messaging::mirror_for as mirror_native_hosts;
pub use permissions::texts as permission_texts;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) use popup::ExtensionPopup;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) use popup::popup_address;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) use popup::unsupported;
pub(crate) use profile::{installed, set_pinned};
pub use records::is_extension_id;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) use side_panel::ExtensionPanel;
pub(crate) use store::{RESTORE_WORDS, is_store_address, store_words_script};
pub(crate) use strays::{
    client as stray_client, close_all as close_strays, extension_page_address, open_in_sid_tab,
    set_target as set_stray_target, tick as tick_strays,
};

/// The address of a page of an extension, `chrome-extension://<id>/<path>`, for a page its manifest
/// names (its options page); none for a path that would leave its folder.
pub fn extension_page(id: &str, path: &str) -> Option<String> {
    popup::popup_address(id, path)
}

impl From<records::Record> for crate::Extension {
    fn from(record: records::Record) -> Self {
        Self {
            id: record.id,
            name: record.name,
            version: record.version,
            install_version: record.install_version,
            description: record.description,
            enabled: record.enabled,
            pinned: record.pinned,
            pin_position: record.pin_position,
            incognito: record.incognito,
            unpacked: record.unpacked,
            permissions: record.permissions,
            all_sites: record.all_sites,
            sites: record.sites,
            has_action: record.has_action,
            popup: record.popup,
            icon: record.icon,
            withheld: record.withheld,
            granted_sites: record.granted_sites,
            options: record.options,
            side_panel: record.side_panel,
            panel_on_click: record.panel_on_click,
        }
    }
}
