use browser_core::Link;

use super::*;

fn png(shade: u8) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(2, 2, image::Rgba([shade, 0, 0, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn shade(icons: &KeptIcons, address: &str) -> Option<u8> {
    // The image holds blue first, so the red the test painted is the third byte.
    icons.of(address).map(|image| image.as_bytes(0).unwrap()[2])
}

fn page(address: &str) -> Bookmark {
    Bookmark::Page(Link::new("Page", address))
}

#[test]
fn only_what_is_bookmarked_is_kept_and_it_follows_the_site() {
    let folder = tempfile::tempdir().unwrap();
    let icons = KeptIcons::new(folder.path());
    let bookmarks = [Bookmark::Folder {
        title: "Work".into(),
        pages: Vec::new(),
        folders: vec![Bookmark::Folder {
            title: "Jobs".into(),
            pages: vec![Link::new("Joined", "https://joined.example/")],
            folders: Vec::new(),
        }],
    }];
    assert!(
        icons
            .sent("https://other.example/", &png(1), &bookmarks)
            .is_none()
    );
    assert_eq!(shade(&icons, "https://other.example/"), None);
    assert!(!folder.path().join(FOLDER).exists());

    let address = "https://joined.example/";
    assert_eq!(shade(&icons, address), None);
    assert!(icons.sent(address, &png(2), &bookmarks).is_some());
    assert_eq!(shade(&icons, address), Some(2));
    // The same icon again changes nothing.
    assert!(icons.sent(address, &png(2), &bookmarks).is_none());
    // A new icon takes the old one's place, and the old image is handed back to be let go.
    let old = icons.sent(address, &png(3), &bookmarks).unwrap();
    assert_eq!(old.len(), 1);
    assert_eq!(shade(&icons, address), Some(3));
    // Another start of Sid reads it from the folder.
    assert_eq!(shade(&KeptIcons::new(folder.path()), address), Some(3));
}

#[test]
fn a_bookmarked_page_has_its_own_icon_and_the_rest_of_its_site_the_sites() {
    let folder = tempfile::tempdir().unwrap();
    let icons = KeptIcons::new(folder.path());
    let bookmarks = [
        page("https://docs.example/document"),
        page("https://docs.example/sheet"),
    ];
    icons.sent("https://docs.example/document#top", &png(10), &bookmarks);
    icons.sent("https://docs.example/sheet", &png(20), &bookmarks);
    assert_eq!(shade(&icons, "https://docs.example/document"), Some(10));
    assert_eq!(shade(&icons, "https://docs.example/sheet"), Some(20));
    // A page of the site not seen yet, and the site with "www.", wear the site's latest.
    assert_eq!(shade(&icons, "https://docs.example/slides"), Some(20));
    assert_eq!(shade(&icons, "http://www.docs.example/"), Some(20));
    assert_eq!(shade(&icons, "https://docs.example:8443/"), None);
}

#[test]
fn a_page_bookmarked_after_it_loaded_keeps_the_icon_it_sent() {
    let folder = tempfile::tempdir().unwrap();
    let icons = KeptIcons::new(folder.path());
    let address = "https://later.example/";
    assert!(icons.sent(address, &png(4), &[]).is_none());
    assert_eq!(shade(&icons, address), None);
    icons.bookmarked(&[page(address)]);
    assert_eq!(shade(&icons, address), Some(4));
}

#[test]
fn another_browsers_icons_fill_in_only_what_is_missing() {
    let folder = tempfile::tempdir().unwrap();
    let icons = KeptIcons::new(folder.path());
    let (mine, theirs) = ("https://mine.example/", "https://theirs.example/");
    icons.sent(mine, &png(5), &[page(mine)]);
    // Asked before the icons came, and again after.
    assert_eq!(shade(&icons, theirs), None);
    bring(
        folder.path(),
        &[
            (mine.to_owned(), png(6)),
            (theirs.to_owned(), png(7)),
            (
                "https://broken.example/".to_owned(),
                b"not a picture".to_vec(),
            ),
        ],
    );
    assert_eq!(shade(&icons, mine), Some(5));
    assert_eq!(shade(&icons, theirs), Some(7));
    assert_eq!(shade(&icons, "https://broken.example/"), None);
}

#[test]
fn only_web_pages_have_kept_icons() {
    let folder = tempfile::tempdir().unwrap();
    let icons = KeptIcons::new(folder.path());
    for address in ["sid://settings/", "file:///tmp/a.html", "about:blank", ""] {
        assert!(icons.sent(address, &png(8), &[page(address)]).is_none());
        assert_eq!(shade(&icons, address), None, "{address}");
    }
}
