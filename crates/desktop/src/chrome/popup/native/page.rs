use browser_core::{EditCommand, NEW_TAB, NavigationCommand, TabId, web_address};
use gpui::{ClipboardItem, Context, Focusable as _, Window};

use crate::{address_bar, chrome::popup::Popup, window::BrowserWindow};

use super::{Entry, Entry::Separator};

pub(super) fn web_page(browser: &BrowserWindow) -> Vec<Entry> {
    let Some(tab) = browser.tabs.active() else {
        return Vec::new();
    };
    let id = tab.id;
    let address = tab.address.clone();
    let web = address != NEW_TAB && web_address(&address).is_some();
    let available = browser.engine.has_page(id);
    let (save, source) = (address.clone(), address.clone());
    let (x, y) = (browser.page_menu.x, browser.page_menu.y);
    let mut entries = contextual_entries(browser, id);
    entries.extend(super::send_tabs::menu(browser, &tab.address, tab.label()));
    entries.extend(super::collections::entries(browser));
    entries.extend([
        command(id, "Back", NavigationCommand::Back).enabled(tab.navigation.can_go_back),
        command(id, "Forward", NavigationCommand::Forward).enabled(tab.navigation.can_go_forward),
        command(id, "Reload", NavigationCommand::Reload).shortcut("r", true, false),
    ]);
    if browser.uses_ai() {
        entries.extend([
            Separator,
            Entry::item(
                "Ask the Agent About This Page",
                BrowserWindow::ask_about_page,
            ),
        ]);
    }
    entries.extend([
        Separator,
        Entry::item("Save As...", move |view, window, cx| {
            view.save_page_context(id, save, window, cx)
        })
        .enabled(web && available),
        Entry::item("Save Page as Single File…", |view, window, cx| {
            view.save_page_archive(window, cx)
        })
        .enabled(web && available),
        Entry::item("Capture Page", |view, window, cx| {
            view.capture_page(false, window, cx)
        })
        .enabled(available),
        Entry::item("Capture Full Page", |view, window, cx| {
            view.capture_page(true, window, cx)
        })
        .enabled(available),
        command(id, "Print...", NavigationCommand::Print)
            .shortcut("p", true, false)
            .enabled(available),
        Entry::item("Open in Reading Mode", move |view, window, cx| {
            view.reading_mode(id, window, cx)
        })
        .enabled(web && available),
        Entry::item("Read Aloud", move |view, window, cx| {
            view.read_aloud(id, window, cx)
        })
        .enabled(web && available),
        Entry::item("Hide Element", move |view, window, cx| {
            view.hide_element_at(id, x, y, window, cx)
        })
        .enabled(web && available),
        Entry::item("Show Hidden Elements", move |view, window, cx| {
            view.close_popup(window, cx);
            view.show_hidden_elements(id, cx)
        })
        .enabled(web && browser.has_hidden_elements(&address)),
        record_entry(browser),
        Separator,
        qr_entry(address).enabled(web),
        super::web_app::open_site_entry(
            web && browser.web_app.is_none() && !browser.kind.is_private(),
        ),
        Separator,
        Entry::item(
            format!("Translate to {}", browser.translation_target().1),
            |view, window, cx| view.translate_page(view.translation_target().0, window, cx),
        )
        .enabled(web),
    ]);
    // What extensions added to this menu (`chrome.contextMenus`), where Chromium made any.
    entries.extend(super::extension_items::entries(
        &browser.page_menu.extensions,
        id,
    ));
    entries.extend([
        Separator,
        Entry::item("View Page Source", move |view, window, cx| {
            view.show_page_source(id, source, window, cx)
        })
        .shortcut("u", true, false)
        .option_on_mac()
        .enabled(available),
        Entry::item("Inspect", move |view, window, cx| {
            view.close_popup(window, cx);
            view.inspect_at(id, x, y, window, cx);
        })
        .shortcut("i", true, !cfg!(target_os = "macos"))
        .option_on_mac()
        .enabled(available),
    ]);
    entries
}

/// Starts recording the steps done on the page, or ends the recording.
fn record_entry(browser: &BrowserWindow) -> Entry {
    if browser.is_recording() {
        Entry::item("Stop Recording Steps", |view, window, cx| {
            view.stop_recording(window, cx)
        })
    } else {
        Entry::item("Record Steps", |view, window, cx| {
            view.start_recording(window, cx)
        })
        .enabled(browser.can_record())
    }
}

fn qr_entry(address: String) -> Entry {
    Entry::item(
        "Create QR Code for This Page...",
        move |view, window, cx| view.show_qr(&address, window, cx),
    )
}

fn contextual_entries(browser: &BrowserWindow, id: TabId) -> Vec<Entry> {
    let mut entries = Vec::new();
    if let Some(link) = &browser.page_menu.link {
        let (new, other, private, save) = (link.clone(), link.clone(), link.clone(), link.clone());
        let preview = link.clone();
        entries.push(
            Entry::item("Preview Link", move |view, window, cx| {
                view.preview_link(preview, window, cx)
            })
            .enabled(web_address(link).is_some()),
        );
        entries.extend([
            Entry::item("Open Link in New Tab", move |view, window, cx| {
                view.open_bookmark_tabs(vec![new], None, window, cx);
            }),
            Entry::item("Open Link in New Window", move |view, window, cx| {
                view.open_urls_in_window(vec![other], false, window, cx);
            }),
        ]);
        if !browser.kind.is_private() {
            entries.push(Entry::item(
                "Open Link in Incognito Window",
                move |view, window, cx| {
                    view.open_urls_in_window(vec![private], true, window, cx);
                },
            ));
        }
        entries.extend([
            Entry::item("Save Link As...", move |view, window, cx| {
                view.save_page_context(id, save, window, cx)
            })
            .enabled(web_address(link).is_some()),
            copy("Copy Link Address", link.clone()),
        ]);
        entries.extend(super::send_tabs::menu(browser, link, ""));
        entries.push(Separator);
    }
    if let Some(media) = &browser.page_menu.media {
        entries.extend(media_entries(
            media,
            id,
            browser.page_menu.x,
            browser.page_menu.y,
        ));
    }
    if let Some(image) = &browser.page_menu.image {
        let (open, save) = (image.clone(), image.clone());
        let lens = lens_search(image);
        entries.extend([
            Entry::item("Open Image in New Tab", move |view, window, cx| {
                view.open_bookmark_tabs(vec![open], None, window, cx);
            }),
            Entry::item("Save Image As...", move |view, window, cx| {
                view.save_page_context(id, save, window, cx)
            })
            .enabled(web_address(image).is_some()),
            copy("Copy Image Address", image.clone()),
            Entry::item("Search Image with Google Lens", move |view, window, cx| {
                if let Some(lens) = lens {
                    view.open_url(lens, true, window, cx);
                }
            })
            .enabled(lens_search(image).is_some()),
        ]);
        if browser.uses_ai() {
            let (x, y) = (browser.page_menu.x, browser.page_menu.y);
            entries.push(Entry::item("Describe Image", move |view, window, cx| {
                view.describe_image(id, x, y, window, cx)
            }));
        }
        entries.push(Separator);
    }
    entries.extend(edit_entries(browser, id));
    entries
}

fn edit_entries(browser: &BrowserWindow, id: TabId) -> Vec<Entry> {
    let menu = &browser.page_menu;
    let edit = |label, operation, enabled| {
        let frame = menu.frame.clone();
        Entry::item(label, move |view, window, cx| {
            view.close_popup(window, cx);
            view.engine.edit_context(id, &frame, operation);
        })
        .enabled(enabled)
    };
    if menu.editable {
        let mut entries = spelling(menu, id);
        if browser.alias_for_focused_email(id) {
            entries.push(Entry::item(
                "Create a new email alias",
                BrowserWindow::create_and_fill_alias,
            ));
        }
        entries.extend([
            Entry::item("Autofill…", BrowserWindow::fill_page).enabled(browser.can_fill_page()),
            edit("Cut", EditCommand::Cut, menu.can_cut),
            edit("Copy", EditCommand::Copy, menu.can_copy),
            edit("Paste", EditCommand::Paste, menu.can_paste),
            edit("Select All", EditCommand::SelectAll, menu.can_select_all),
        ]);
        if browser.uses_ai() && browser.profile.preferences.lasso.selection && menu.has_selection {
            let words = menu.selection.clone();
            entries.push(Entry::item(
                "Rewrite Selection with Sid",
                move |view, window, cx| view.rewrite_selection(words.clone(), window, cx),
            ));
        }
        entries.push(Separator);
        return entries;
    }
    if menu.has_selection {
        let selected = menu.selection.clone();
        let mut query = url::Url::parse(browser.profile.search_engine.endpoint()).ok();
        if let Some(query) = &mut query {
            query.query_pairs_mut().append_pair("q", &selected);
        }
        let highlight = browser
            .tabs
            .active()
            .and_then(|tab| browser_core::text_fragment_link(&tab.address, &selected));
        let mut entries = vec![copy("Copy", selected.clone())];
        if let Some(link) = highlight {
            entries.push(copy("Copy Link to Highlight", link));
        }
        entries.extend(super::annotations::entries(browser));
        if browser.profile.preferences.web.page_translation {
            let text = selected.clone();
            entries.push(Entry::item(
                format!("Translate Selection to {}", browser.translation_target().1),
                move |view, window, cx| view.translate_selection(text, window, cx),
            ));
        }
        entries.extend([
            Entry::item("Ask Sid About Selection", move |view, window, cx| {
                view.compose_selection(false, &selected, window, cx);
            })
            .enabled(browser.uses_ai() && browser.profile.preferences.lasso.selection),
            Entry::item("Search for Selected Text", move |view, window, cx| {
                if let Some(query) = query {
                    view.open_url(query.into(), true, window, cx);
                }
            }),
            Separator,
        ]);
        return entries;
    }
    Vec::new()
}

/// The spell checker's suggestions for the misspelled word the menu was opened on, and Add to
/// Dictionary; nothing when the word is spelled right.
fn spelling(menu: &browser_core::PageMenu, id: TabId) -> Vec<Entry> {
    if menu.misspelled.is_empty() {
        return Vec::new();
    }
    let mut entries: Vec<Entry> = menu
        .suggestions
        .iter()
        .map(|suggestion| {
            let word = suggestion.clone();
            Entry::item(suggestion.clone(), move |view, window, cx| {
                view.close_popup(window, cx);
                view.engine.replace_misspelling(id, &word);
            })
        })
        .collect();
    if entries.is_empty() {
        entries.push(Entry::disabled("No Spelling Suggestions"));
    }
    let word = menu.misspelled.clone();
    entries.extend([
        Entry::item("Add to Dictionary", move |view, window, cx| {
            view.close_popup(window, cx);
            view.engine.add_dictionary_word(&word);
        }),
        Separator,
    ]);
    entries
}

fn copy(label: &'static str, value: String) -> Entry {
    Entry::item(label, move |view, window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        view.close_popup(window, cx);
    })
}

fn command(id: TabId, label: &'static str, command: NavigationCommand) -> Entry {
    Entry::item(label, move |view, window, cx| {
        view.close_popup(window, cx);
        view.engine.command(id, command);
    })
}

pub(super) fn address(
    browser: &BrowserWindow,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Vec<Entry> {
    if browser.address.read(cx).focus_handle(cx).is_focused(window) {
        let has_selection = browser.address.read(cx).has_selection();
        let has_text = !browser.address.read(cx).text().is_empty();
        let clipboard = cx.read_from_clipboard().and_then(|item| item.text());
        let has_clipboard = clipboard.is_some();
        vec![
            edit_address("Cut", address_bar::Cut, has_selection),
            edit_address("Copy", address_bar::Copy, has_selection),
            edit_address("Paste", address_bar::Paste, has_clipboard),
            paste_and_go(clipboard),
            edit_address("Select All", address_bar::SelectAll, has_text),
            Separator,
            Entry::item("Always Show Full URLs", |view, _, cx| {
                view.profile.show_full_urls = !view.profile.show_full_urls;
                view.save_profile();
                cx.notify();
            })
            .checked(browser.profile.show_full_urls),
        ]
    } else {
        let address = browser
            .tabs
            .active()
            .map(|tab| tab.address.clone())
            .unwrap_or_default();
        let web = !browser.shows_start_page() && web_address(&address).is_some();
        vec![
            Entry::item("Copy Link", |view, _, cx| view.copy_address(cx))
                .enabled(!browser.shows_start_page()),
            Entry::item("Copy Clean Link", |view, _, cx| view.copy_clean_address(cx))
                .enabled(!browser.shows_start_page()),
            qr_entry(address).enabled(web),
            Entry::item("Edit Address", BrowserWindow::focus_address),
            Separator,
            Entry::item("Always Show Full URLs", BrowserWindow::toggle_full_urls)
                .checked(browser.profile.show_full_urls),
        ]
    }
}

/// Puts the clipboard's text in the address bar and goes there, as a search when it is not an address.
fn paste_and_go(text: Option<String>) -> Entry {
    let enabled = text.is_some();
    Entry::item("Paste and Go", move |view, window, cx| {
        let Some(text) = text else {
            return;
        };
        view.dismiss_popup();
        view.address
            .update(cx, |input, cx| input.set_text(text, cx));
        window.focus(&view.address.read(cx).focus_handle(cx));
        window.dispatch_action(Box::new(address_bar::Submit), cx);
    })
    .enabled(enabled)
}

fn edit_address(label: &'static str, action: impl gpui::Action + 'static, enabled: bool) -> Entry {
    Entry::item(label, move |browser, window, cx| {
        browser.dismiss_popup();
        window.focus(&browser.address.read(cx).focus_handle(cx));
        window.dispatch_action(Box::new(action), cx);
    })
    .enabled(enabled)
}

pub(super) fn start_page() -> Vec<Entry> {
    vec![
        Entry::item("New Tab", BrowserWindow::new_tab),
        Entry::item("Customize Start Page", |view, window, cx| {
            view.close_popup(window, cx);
            view.start_customize = true;
            cx.notify();
        }),
        Entry::item("Bookmarks", |view, window, cx| {
            view.dismiss_popup();
            view.toggle_popup(Popup::Bookmarks, window, cx);
        }),
    ]
}

/// The pages back or forward of a tab's page, nearest first, and the full history.
pub(super) fn navigation_history(browser: &BrowserWindow, tab: TabId) -> Vec<Entry> {
    let mut entries: Vec<Entry> = browser
        .navigation_lists
        .entries
        .iter()
        .map(|entry| {
            let id = entry.id;
            let title = if entry.title.is_empty() {
                entry.address.clone()
            } else {
                entry.title.clone()
            };
            Entry::item(title, move |view, window, cx| {
                view.go_to_history_entry(tab, id, window, cx)
            })
        })
        .collect();
    entries.extend([
        Separator,
        Entry::item("Show Full History", |view, window, cx| {
            view.close_popup(window, cx);
            view.open_builtin("sid://settings/history", window, cx);
        }),
    ]);
    entries
}

/// Google Lens's search for a web image, by its address: the image's address goes to Google
/// only when the person chooses this.
fn lens_search(image: &str) -> Option<String> {
    let image = web_address(image)?;
    let mut lens = url::Url::parse("https://lens.google.com/uploadbyurl").ok()?;
    lens.query_pairs_mut().append_pair("url", &image);
    Some(lens.into())
}

/// Play, mute, loop, controls and picture-in-picture for the video or audio under the menu,
/// and its address.
fn media_entries(media: &browser_core::PageMedia, id: TabId, x: i32, y: i32) -> Vec<Entry> {
    let act = |label: &'static str, action: &'static str| {
        Entry::item(label, move |view, window, cx| {
            view.close_popup(window, cx);
            view.control_media(id, x, y, action, window, cx);
        })
    };
    let noun = if media.video { "Video" } else { "Audio" };
    let mut entries = vec![
        if media.paused {
            act("Play", "play")
        } else {
            act("Pause", "pause")
        },
        act(if media.muted { "Unmute" } else { "Mute" }, "mute").enabled(media.has_audio),
        act("Loop", "loop")
            .checked(media.looping)
            .enabled(media.can_loop),
        act("Show Controls", "controls")
            .checked(media.controls)
            .enabled(media.can_toggle_controls),
    ];
    if media.video {
        entries.push(
            act("Picture in Picture", "pip")
                .checked(media.in_picture_in_picture)
                .enabled(media.can_picture_in_picture),
        );
    }
    if let Some(source) = &media.source {
        let (open, save) = (source.clone(), source.clone());
        entries.extend([
            Separator,
            Entry::item(
                format!("Open {noun} in New Tab"),
                move |view, window, cx| {
                    view.open_bookmark_tabs(vec![open.clone()], None, window, cx);
                },
            ),
            Entry::item(format!("Save {noun} As..."), move |view, window, cx| {
                view.save_page_context(id, save.clone(), window, cx)
            }),
            copy(
                if media.video {
                    "Copy Video Address"
                } else {
                    "Copy Audio Address"
                },
                source.clone(),
            ),
        ]);
    }
    entries.push(Separator);
    entries
}

#[cfg(test)]
mod tests {
    use super::lens_search;

    #[test]
    fn lens_searches_web_images_only() {
        assert_eq!(
            lens_search("https://images.example/cat.png?size=2").as_deref(),
            Some(
                "https://lens.google.com/uploadbyurl?url=https%3A%2F%2Fimages.example%2Fcat.png%3Fsize%3D2"
            )
        );
        assert_eq!(lens_search("data:image/png;base64,AAAA"), None);
    }
}
