use browser_core::{Bookmark, BookmarkBar, Link};
use gpui::ClipboardItem;

use crate::{chrome::popup::Popup, window::BrowserWindow};

use super::{Entry, Entry::Separator};

pub(super) fn item(browser: &BrowserWindow, index: usize, child: Option<usize>) -> Vec<Entry> {
    let Some(bookmark) = browser.profile.bookmarks.get(index) else {
        return Vec::new();
    };
    match (bookmark, child) {
        (Bookmark::Page(page), None) => page_menu(browser, index, child, page),
        (Bookmark::Folder { pages, .. }, Some(child_index)) => pages
            .get(child_index)
            .map_or_else(Vec::new, |page| page_menu(browser, index, child, page)),
        (Bookmark::Folder { title, pages }, None) => {
            let mut entries = open_all(pages.iter().map(|page| page.url.clone()).collect());
            entries.extend([
                Separator,
                edit("Rename...", index, child, title.clone()),
                Separator,
                Entry::preview("Cut").enabled(false),
                Entry::preview("Copy").enabled(false),
                Entry::preview("Paste").enabled(false),
                Separator,
                Entry::item("Delete", move |view, window, cx| {
                    remove(view, index, child, window, cx)
                }),
            ]);
            entries.extend(common(browser));
            entries
        }
        _ => Vec::new(),
    }
}

pub(super) fn bar(browser: &BrowserWindow) -> Vec<Entry> {
    let addresses = browser
        .profile
        .bookmarks
        .iter()
        .flat_map(|bookmark| match bookmark {
            Bookmark::Page(page) => std::slice::from_ref(page),
            Bookmark::Folder { pages, .. } => pages.as_slice(),
        });
    let mut entries = open_all(addresses.map(|page| page.url.clone()).collect());
    entries.extend([
        Separator,
        Entry::preview("Rename...").enabled(false),
        Separator,
        Entry::preview("Cut").enabled(false),
        Entry::preview("Copy").enabled(false),
        Entry::preview("Paste").enabled(false),
        Separator,
        Entry::preview("Delete").enabled(false),
    ]);
    entries.extend(common(browser));
    entries
}

fn page_menu(
    browser: &BrowserWindow,
    index: usize,
    child: Option<usize>,
    page: &Link,
) -> Vec<Entry> {
    let (open, cut, copy) = (page.url.clone(), page.url.clone(), page.url.clone());
    let mut entries = vec![
        Entry::item("Open in New Tab", move |view, window, cx| {
            view.open_url(open, true, window, cx)
        }),
        Entry::preview("Open in New Window"),
        Entry::preview("Open in Split View"),
        Entry::preview("Open in Incognito Window"),
        Separator,
        edit("Edit...", index, child, page.title.clone()),
        Separator,
        Entry::item("Cut", move |view, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(cut));
            remove(view, index, child, window, cx);
        }),
        Entry::item("Copy", move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy))
        }),
        Entry::preview("Paste").enabled(false),
        Separator,
        Entry::item("Delete", move |view, window, cx| {
            remove(view, index, child, window, cx)
        }),
    ];
    entries.extend(common(browser));
    entries
}

fn open_all(urls: Vec<String>) -> Vec<Entry> {
    let count = urls.len();
    vec![
        Entry::item(format!("Open All ({count})"), move |view, window, cx| {
            for url in urls {
                view.open_url(url, true, window, cx);
            }
        })
        .enabled(count > 0),
        Entry::preview(format!("Open All ({count}) in New Window")).enabled(count > 0),
        Entry::preview(format!("Open All ({count}) in Incognito Window")).enabled(count > 0),
        Entry::preview(format!("Open All ({count}) in New Tab Group")).enabled(count > 0),
    ]
}

fn common(browser: &BrowserWindow) -> [Entry; 6] {
    let visibility = [
        ("Always", BookmarkBar::Always),
        ("On Start Page", BookmarkBar::StartPage),
        ("Never", BookmarkBar::Hidden),
    ];
    let options = visibility.into_iter().map(|(label, mode)| {
        Entry::item(label, move |view, window, cx| {
            view.profile.bookmark_bar = mode;
            view.save_profile();
            view.close_popup(window, cx);
        })
        .checked(mode == browser.profile.bookmark_bar)
    });
    [
        Separator,
        Entry::item("Add Page...", |view, window, cx| {
            view.begin_input(Popup::AddBookmark, "", window, cx)
        }),
        Entry::item("Add Folder...", |view, window, cx| {
            view.begin_input(Popup::AddFolder, "", window, cx)
        }),
        Separator,
        Entry::item("Open bookmarks manager", |view, window, cx| {
            view.dismiss_popup();
            view.toggle_popup(Popup::Bookmarks, window, cx);
        }),
        Entry::Submenu("Show Bookmark Bar", options.collect()),
    ]
}

fn edit(label: &'static str, index: usize, child: Option<usize>, title: String) -> Entry {
    Entry::item(label, move |view, window, cx| {
        view.begin_input(Popup::RenameBookmark(index, child), &title, window, cx);
    })
}

fn remove(
    view: &mut BrowserWindow,
    index: usize,
    child: Option<usize>,
    window: &mut gpui::Window,
    cx: &mut gpui::Context<BrowserWindow>,
) {
    if view.remove_bookmark(index, child).is_some() {
        view.save_profile();
    }
    view.close_popup(window, cx);
}
