//! Open-tab records and the other devices' tabs.

use super::*;

// ---- tabs --------------------------------------------------------------------------------------------------

/// The open tabs of one device, replaced as a whole each time. The record id is the device's own id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabsRecord {
    pub device_name: String,
    #[serde(default)]
    pub platform: String,
    pub tabs: Vec<RemoteTab>,
    /// Counts of consecutive tabs for each window. Older clients read the same flat tab list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<RemoteTabWindow>,
    /// When the list was taken, Unix milliseconds.
    #[serde(default)]
    pub captured_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTabWindow {
    pub name: String,
    pub tab_count: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTab {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub pinned: bool,
    /// When the tab was last in front, Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// The most tabs a device shares.
pub const MAX_SHARED_TABS: usize = 100;

impl Schema for TabsRecord {
    const COLLECTION: Collection = Collection::Tabs;
}

impl TabsRecord {
    /// The record of a device's open pages: web pages only, at most [`MAX_SHARED_TABS`].
    pub fn of(device_name: &str, platform: &str, tabs: Vec<RemoteTab>, captured_at: u64) -> Self {
        Self {
            device_name: device_name.to_owned(),
            platform: platform.to_owned(),
            tabs: tabs
                .into_iter()
                .filter(|tab| is_web_url(&tab.url))
                .take(MAX_SHARED_TABS)
                .collect(),
            captured_at,
            windows: Vec::new(),
        }
    }
}

/// Another device and the pages it has open, for "Tabs from your other devices".
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteDevice {
    pub device_id: String,
    /// The name in the device list (what the person called the device), not what the device wrote about itself.
    pub name: String,
    pub platform: String,
    pub tabs: Vec<RemoteTab>,
    /// When the device took the list, Unix milliseconds.
    pub captured_at: u64,
}

/// The open tabs of the account's other devices: the `tabs` records of the store joined with the device list.
/// A record of a device that is no longer in the list, of this device itself, or that cannot be read is left out;
/// the newest list comes first.
pub fn remote_devices<'a>(
    tabs_records: impl IntoIterator<Item = &'a PlainRecord>,
    own_device_id: &str,
    devices: &[DeviceEntry],
) -> Vec<RemoteDevice> {
    let mut out: Vec<RemoteDevice> = tabs_records
        .into_iter()
        .filter(|record| !record.deleted && record.id != own_device_id)
        .filter_map(|record| {
            let device = devices.iter().find(|device| device.id == record.id)?;
            let tabs = TabsRecord::from_record(record).ok()?;
            Some(RemoteDevice {
                device_id: device.id.clone(),
                name: device.name.clone(),
                platform: device.platform.clone(),
                tabs: tabs.tabs,
                captured_at: tabs.captured_at,
            })
        })
        .collect();
    out.sort_by_key(|device| std::cmp::Reverse(device.captured_at));
    out
}
