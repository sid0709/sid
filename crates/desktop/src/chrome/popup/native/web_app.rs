//! The menus of web apps: "Open Site as App" in the page menu, and the menu of the bar of an
//! app's window, which has no tab strip or toolbar to hold the usual ones.

use browser_core::NavigationCommand;
use gpui::ClipboardItem;

use crate::window::BrowserWindow;

use super::{Entry, Entry::Separator};

/// The page menu's item that opens the page as an app, where that makes sense.
pub(super) fn open_site_entry(enabled: bool) -> Entry {
    Entry::item("Open Site as App", |view, window, cx| {
        view.close_popup(window, cx);
        view.open_site_as_app(cx);
    })
    .enabled(enabled)
}

fn navigate(title: &'static str, command: NavigationCommand) -> Entry {
    Entry::item(title, move |view, window, cx| {
        view.close_popup(window, cx);
        view.command(command);
    })
}

/// The menu of an app window's bar; none for a window of the browser.
pub(super) fn bar_menu(browser: &BrowserWindow) -> Option<Vec<Entry>> {
    browser.web_app.as_ref()?;
    let tab = browser.tabs.active();
    let address = tab.map(|tab| tab.address.clone()).unwrap_or_default();
    let web = browser_core::web_address(&address).is_some();
    let navigation = tab.map(|tab| tab.navigation).unwrap_or_default();
    let copied = address;
    Some(vec![
        navigate("Back", NavigationCommand::Back).enabled(navigation.can_go_back),
        navigate("Forward", NavigationCommand::Forward).enabled(navigation.can_go_forward),
        navigate("Reload", NavigationCommand::Reload),
        Separator,
        Entry::item("Open in Browser", |view, window, cx| {
            view.close_popup(window, cx);
            view.open_page_in_browser(cx);
        })
        .enabled(web),
        Entry::item("Copy Address", move |view, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copied));
            view.close_popup(window, cx);
        })
        .enabled(web),
        Entry::item("Share Page…", |view, window, cx| {
            view.close_popup(window, cx);
            view.share_page(window, cx);
        })
        .enabled(web),
        Separator,
        Entry::item("Manage Web Apps", |view, window, cx| {
            view.close_popup(window, cx);
            view.open_in_browser("sid://settings/webapps".into(), cx);
        }),
        Entry::item("Close App Window", |view, window, cx| {
            view.close_popup(window, cx);
            window.dispatch_action(Box::new(crate::keymap::CloseWindow), cx);
        }),
    ])
}
