use browser_core::{Bookmark, BookmarkBar, Link};
use gpui::Context;

use crate::{chrome::popup::Popup, window::BrowserWindow};

use super::{Entry, Entry::Separator};

pub(super) fn item(
    browser: &BrowserWindow,
    index: usize,
    child: Option<usize>,
    cx: &Context<BrowserWindow>,
) -> Vec<Entry> {
    let Some(bookmark) = browser.profile.bookmarks.get(index) else {
        return Vec::new();
    };
    if let Some(page) = browser.bookmark_link(index, child) {
        let mut entries = page_menu(browser, page);
        if browser.kind.is_private() {
            entries.push(edit_item("Copy", Some((index, child)), false));
            return entries;
        }
        entries.extend([
            Separator,
            Entry::item("Edit...", move |view, window, cx| {
                view.edit_bookmark(Some((index, child)), None, window, cx);
            }),
        ]);
        entries.extend(edit_commands(
            Some((index, child)),
            child.map(|_| index),
            cx,
        ));
        if child.is_some()
            || browser
                .profile
                .bookmarks
                .iter()
                .any(|bookmark| matches!(bookmark, Bookmark::Folder { .. }))
        {
            entries.push(Entry::item("Move to Folder...", move |view, window, cx| {
                view.dismiss_popup();
                view.toggle_popup(Popup::MoveBookmark(index, child), window, cx);
            }));
        }
        entries.extend(common(browser, child.map(|_| index)));
        entries
    } else if let (Bookmark::Folder { title, .. }, None) = (bookmark, child) {
        let every = browser_core::bookmark_tree::all_pages(bookmark);
        let mut entries = open_all(browser, every.iter(), title);
        if browser.kind.is_private() {
            entries.push(edit_item("Copy", Some((index, None)), false));
            return entries;
        }
        let title = title.clone();
        entries.extend([
            Separator,
            Entry::item("Rename...", move |view, window, cx| {
                view.begin_input(Popup::RenameBookmark(index, None), &title, window, cx);
            }),
        ]);
        entries.extend(edit_commands(Some((index, None)), Some(index), cx));
        entries.extend(common(browser, Some(index)));
        entries
    } else {
        Vec::new()
    }
}

pub(super) fn bar(browser: &BrowserWindow, cx: &Context<BrowserWindow>) -> Vec<Entry> {
    let pages = browser
        .profile
        .bookmarks
        .iter()
        .flat_map(|bookmark| match bookmark {
            Bookmark::Page(page) => std::slice::from_ref(page),
            Bookmark::Folder { pages, .. } => pages.as_slice(),
        });
    let mut entries = open_all(browser, pages, "Bookmarks");
    // The bar is no folder of its own: it has nothing to rename.
    if !browser.kind.is_private() {
        entries.push(Separator);
        entries.extend(edit_commands(None, None, cx));
    }
    entries.extend(common(browser, None));
    entries
}

fn page_menu(browser: &BrowserWindow, page: &Link) -> Vec<Entry> {
    let new_tab = page.url.clone();
    let split = page.url.clone();
    let new_window = page.url.clone();
    let private = page.url.clone();
    let mut entries = vec![
        Entry::item("Open in New Tab", move |view, window, cx| {
            view.open_bookmark_tabs(vec![new_tab], None, window, cx);
        }),
        Entry::item("Open in New Window", move |view, window, cx| {
            view.open_urls_in_window(vec![new_window], false, window, cx);
        }),
        Entry::item("Open in Split View", move |view, window, cx| {
            if let Some(tab) = view.tabs.active() {
                view.open_split(tab.id, split, window, cx);
            }
        })
        .enabled(browser.tabs.active().is_some_and(|tab| !tab.pinned)),
    ];
    if !browser.kind.is_private() {
        entries.push(Entry::item(
            "Open in Incognito Window",
            move |view, window, cx| {
                view.open_urls_in_window(vec![private], true, window, cx);
            },
        ));
    }
    entries
}

fn open_all<'a>(
    browser: &BrowserWindow,
    pages: impl Iterator<Item = &'a Link>,
    group: &str,
) -> Vec<Entry> {
    let urls: Vec<_> = pages.map(|page| page.url.clone()).collect();
    let count = urls.len();
    let (new_tab, new_window, incognito) = (urls.clone(), urls.clone(), urls.clone());
    let group = group.to_owned();
    let mut entries = vec![
        Entry::item(format!("Open All ({count})"), move |view, window, cx| {
            view.open_bookmark_tabs(new_tab, None, window, cx);
        })
        .enabled(count > 0),
        Entry::item(
            format!("Open All ({count}) in New Window"),
            move |view, window, cx| {
                view.open_urls_in_window(new_window, false, window, cx);
            },
        )
        .enabled(count > 0),
    ];
    if !browser.kind.is_private() {
        entries.push(
            Entry::item(
                format!("Open All ({count}) in Incognito Window"),
                move |view, window, cx| {
                    view.open_urls_in_window(incognito, true, window, cx);
                },
            )
            .enabled(count > 0),
        );
    }
    entries.push(
        Entry::item(
            format!("Open All ({count}) in New Tab Group"),
            move |view, window, cx| {
                view.open_bookmark_tabs(urls, Some(group), window, cx);
            },
        )
        .enabled(count > 0),
    );
    entries
}

fn edit_commands(
    target: Option<(usize, Option<usize>)>,
    folder: Option<usize>,
    cx: &Context<BrowserWindow>,
) -> [Entry; 6] {
    let clipboard = BrowserWindow::bookmark_clipboard(cx);
    [
        Separator,
        edit_item("Cut", target, true),
        edit_item("Copy", target, false),
        Entry::item("Paste", move |view, window, cx| {
            view.paste_bookmark(folder, window, cx);
        })
        .enabled(
            clipboard.is_some()
                && (folder.is_none() || matches!(clipboard, Some(Bookmark::Page(_)))),
        ),
        Separator,
        Entry::item("Delete", move |view, window, cx| {
            if let Some((index, child)) = target
                && view.remove_bookmark(index, child).is_some()
            {
                view.save_profile();
            }
            view.close_popup(window, cx);
        })
        .enabled(target.is_some()),
    ]
}

fn edit_item(title: &'static str, target: Option<(usize, Option<usize>)>, cut: bool) -> Entry {
    Entry::item(title, move |view, window, cx| {
        if let Some((index, child)) = target {
            view.copy_bookmark(index, child, cut, window, cx);
        }
    })
    .enabled(target.is_some())
}

fn common(browser: &BrowserWindow, folder: Option<usize>) -> [Entry; 6] {
    let options = [
        ("Always", BookmarkBar::Always),
        ("On Start Page", BookmarkBar::StartPage),
        ("Never", BookmarkBar::Hidden),
    ]
    .into_iter()
    .map(|(label, mode)| {
        Entry::item(label, move |view, window, cx| {
            view.profile.bookmark_bar = mode;
            view.save_profile();
            view.close_popup(window, cx);
        })
        .checked(mode == browser.profile.bookmark_bar)
    });
    [
        Separator,
        Entry::item("Add Page...", move |view, window, cx| {
            view.edit_bookmark(None, folder, window, cx);
        })
        .enabled(!browser.kind.is_private()),
        Entry::item("Add Folder...", move |view, window, cx| {
            view.begin_input(Popup::AddFolder(folder), "", window, cx);
        })
        .enabled(!browser.kind.is_private()),
        Separator,
        Entry::item("Open bookmarks manager", |view, window, cx| {
            view.dismiss_popup();
            view.toggle_popup(Popup::Bookmarks, window, cx);
        }),
        Entry::Submenu("Show Bookmark Bar", options.collect()),
    ]
}
