//! The open tabs of a window as the records and the lists of other devices carry them.

use super::*;

pub(super) fn tabs_record(
    session: &account::SessionState,
    windows: &[TabWindow],
    now: u64,
) -> account::Result<PlainRecord> {
    let mut tabs = Vec::new();
    let mut ranges = Vec::new();
    for window in windows {
        let remain = account::schema::MAX_SHARED_TABS.saturating_sub(tabs.len());
        let before = tabs.len();
        tabs.extend(
            window
                .tabs
                .iter()
                .filter(|tab| web_url(&tab.url))
                .take(remain)
                .cloned(),
        );
        if tabs.len() > before {
            ranges.push(RemoteTabWindow {
                name: title(&window.name),
                tab_count: (tabs.len() - before) as u16,
            });
        }
    }
    let mut record = TabsRecord::of(&session.device_name, &session.platform, tabs, 0);
    record.windows = ranges;
    record.to_record(&session.device_id, now)
}

pub(super) fn tab_windows(record: TabsRecord) -> Vec<TabWindow> {
    let mut tabs = record
        .tabs
        .into_iter()
        .take(account::schema::MAX_SHARED_TABS);
    let mut windows = Vec::new();
    for window in record
        .windows
        .into_iter()
        .take(account::schema::MAX_SHARED_TABS)
    {
        let pages: Vec<_> = tabs
            .by_ref()
            .take(window.tab_count.into())
            .filter(|tab| web_url(&tab.url))
            .collect();
        if !pages.is_empty() {
            windows.push(TabWindow {
                name: title(&window.name),
                tabs: pages,
            });
        }
    }
    let rest: Vec<_> = tabs.filter(|tab| web_url(&tab.url)).collect();
    if !rest.is_empty() {
        windows.push(TabWindow {
            name: String::new(),
            tabs: rest,
        });
    }
    windows
}

pub(crate) fn capture_window(tabs: &browser_core::Tabs) -> TabWindow {
    TabWindow {
        name: title(tabs.window_name()),
        tabs: open_tabs(tabs)
            .take(account::schema::MAX_SHARED_TABS)
            .collect(),
    }
}

fn open_tabs(tabs: &browser_core::Tabs) -> impl Iterator<Item = RemoteTab> {
    tabs.iter()
        .filter(|tab| web_url(&tab.address))
        .map(|tab| RemoteTab {
            title: title(tab.label()),
            url: tab.address.clone(),
            pinned: tab.pinned,
            last_used: None,
            group: tab.group.as_deref().map(title),
        })
}
