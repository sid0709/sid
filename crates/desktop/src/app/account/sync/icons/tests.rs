use account::{SyncStore as _, sync::Cursor};
use browser_core::Link;

use super::*;
use crate::app::account::tests::sample_account;

/// A real picture, as only those are kept.
fn png(shade: u8) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(2, 2, image::Rgba([shade, 0, 0, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

/// A device: its profile folder and its sync state of the icons.
struct Device {
    folder: tempfile::TempDir,
    store: Store,
}

impl Device {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            store: Store::default(),
        }
    }

    /// A page sends `png` as the icon of everything `bookmarks` show.
    fn sends(&self, bookmarks: &[Bookmark], png: &[u8]) {
        send(self.folder.path(), bookmarks, png);
    }

    fn shows(&self, bookmarks: &[Bookmark]) -> Vec<Option<Vec<u8>>> {
        bookmark_icon_keys(bookmarks)
            .iter()
            .map(|key| kept_icon(self.folder.path(), key))
            .collect()
    }

    /// One sync against the account's records, with `meanwhile` run before the answer is applied:
    /// the later write wins there, and the device then holds what the account does.
    fn sync_while(
        &mut self,
        account: &mut Records,
        bookmarks: &[Bookmark],
        now: u64,
        meanwhile: impl FnOnce(&Path),
    ) {
        let ids = sample_account().record_ids();
        let before = Before::capture(self.folder.path(), bookmarks, &ids, &mut self.store, now);
        let changes = self.store.changes_since(ICONS, 0, 100).unwrap();
        for record in changes.records {
            if account
                .get(&record.id)
                .is_none_or(|held| held.updated_at < record.updated_at)
            {
                account.insert(record.id.clone(), record);
            }
        }
        self.store
            .apply(ICONS, account.values().cloned().collect())
            .unwrap();
        meanwhile(self.folder.path());
        before.apply(self.folder.path(), &mut self.store);
    }

    fn sync(&mut self, account: &mut Records, bookmarks: &[Bookmark], now: u64) {
        self.sync_while(account, bookmarks, now, |_| {});
    }
}

/// The records the server holds, by id.
type Records = BTreeMap<String, PlainRecord>;

fn send(folder: &Path, bookmarks: &[Bookmark], png: &[u8]) {
    let icons: Vec<_> = bookmark_icon_keys(bookmarks)
        .into_iter()
        .map(|key| (key, png.to_vec()))
        .collect();
    keep_sent_icons(folder, &icons);
}

fn bookmarked() -> Vec<Bookmark> {
    vec![Bookmark::Page(Link::new("Page", "https://example.org/a"))]
}

/// What a bookmark shows with `png` as its page's and its site's icon.
fn both(png: &[u8]) -> Vec<Option<Vec<u8>>> {
    vec![Some(png.to_vec()); 2]
}

#[test]
fn an_icon_reaches_the_other_devices_and_follows_the_site() {
    let (mut a, mut b, mut account) = (Device::new(), Device::new(), Records::new());
    let marks = bookmarked();
    a.sends(&marks, &png(1));
    a.sync(&mut account, &marks, 10);
    b.sync(&mut account, &marks, 20);
    assert_eq!(b.shows(&marks), both(&png(1)));

    a.sends(&marks, &png(2));
    a.sync(&mut account, &marks, 30);
    b.sync(&mut account, &marks, 40);
    assert_eq!(a.shows(&marks), both(&png(2)));
    assert_eq!(b.shows(&marks), both(&png(2)));

    b.sends(&marks, &png(3));
    b.sync(&mut account, &marks, 50);
    a.sync(&mut account, &marks, 60);
    assert_eq!(a.shows(&marks), both(&png(3)));
}

#[test]
fn a_page_that_sends_an_icon_right_after_it_arrived_is_heard() {
    let (mut a, mut b, mut account) = (Device::new(), Device::new(), Records::new());
    let marks = bookmarked();
    a.sends(&marks, &png(1));
    a.sync(&mut account, &marks, 10);
    b.sync(&mut account, &marks, 20);

    b.sends(&marks, &png(4));
    b.sync(&mut account, &marks, 30);
    a.sync(&mut account, &marks, 40);
    assert_eq!(a.shows(&marks), both(&png(4)));
    assert_eq!(b.shows(&marks), both(&png(4)));
}

#[test]
fn an_icon_kept_from_before_the_bookmark_does_not_replace_the_accounts() {
    let (mut a, mut b, mut account) = (Device::new(), Device::new(), Records::new());
    let marks = bookmarked();
    // `b` has synced before, and still has a file from a bookmark long gone.
    let synced_before = Cursor {
        seq: 1,
        ..Cursor::default()
    };
    b.store.set_cursor(ICONS, synced_before).unwrap();
    b.sends(&marks, &png(5));
    a.sends(&marks, &png(6));
    a.sync(&mut account, &marks, 10);

    b.sync(&mut account, &marks, 20);
    assert_eq!(b.shows(&marks), both(&png(6)));
    a.sync(&mut account, &marks, 30);
    assert_eq!(a.shows(&marks), both(&png(6)));
}

#[test]
fn the_same_holds_when_the_record_came_before_the_bookmark() {
    let (mut a, mut b, mut account) = (Device::new(), Device::new(), Records::new());
    let marks = bookmarked();
    b.sends(&marks, &png(5));
    a.sends(&marks, &png(6));
    a.sync(&mut account, &marks, 10);

    b.sync(&mut account, &[], 20);
    assert_eq!(b.shows(&marks), both(&png(5)));
    b.sync(&mut account, &marks, 30);
    assert_eq!(b.shows(&marks), both(&png(6)));
    a.sync(&mut account, &marks, 40);
    assert_eq!(a.shows(&marks), both(&png(6)));
}

#[test]
fn only_a_removed_bookmark_takes_its_icon_from_the_account() {
    let (mut a, mut b, mut account) = (Device::new(), Device::new(), Records::new());
    let marks = bookmarked();
    a.sends(&marks, &png(1));
    a.sync(&mut account, &marks, 10);
    b.sync(&mut account, &marks, 20);
    b.sync(&mut account, &marks, 30);

    // A device whose files are gone gets them back, and takes nothing from the account.
    b.folder = tempfile::tempdir().unwrap();
    b.sync(&mut account, &marks, 40);
    assert_eq!(account.len(), 2);
    assert!(account.values().all(|record| !record.deleted));
    assert_eq!(b.shows(&marks), both(&png(1)));

    a.sync(&mut account, &[], 50);
    assert!(account.values().all(|record| record.deleted));
}

#[test]
fn an_icon_a_page_sent_while_the_sync_ran_is_kept() {
    let (mut a, mut b, mut account) = (Device::new(), Device::new(), Records::new());
    let marks = bookmarked();
    a.sends(&marks, &png(1));
    a.sync(&mut account, &marks, 10);
    b.sync(&mut account, &marks, 20);
    a.sends(&marks, &png(2));
    a.sync(&mut account, &marks, 30);

    b.sync_while(&mut account, &marks, 40, |folder| {
        send(folder, &bookmarked(), &png(7));
    });
    assert_eq!(b.shows(&marks), both(&png(7)));
    b.sync(&mut account, &marks, 50);
    a.sync(&mut account, &marks, 60);
    assert_eq!(a.shows(&marks), both(&png(7)));
}
