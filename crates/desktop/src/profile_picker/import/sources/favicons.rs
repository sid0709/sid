//! The icons a Chromium browser keeps for the bookmarked pages, in the `Favicons` database beside
//! its bookmarks, so that they arrive with the bookmarks.

use super::*;

/// The `Favicons` database's picture of one page, the size Sid draws from first.
const OF_PAGE: &str = "SELECT b.image_data FROM icon_mapping m JOIN favicon_bitmaps b ON b.icon_id = m.icon_id WHERE m.page_url = ?1 AND length(b.image_data) > 0 ORDER BY abs(b.width - 32) LIMIT 1";
/// And of the page of a site with the shortest address, for a bookmark the browser never opened.
const OF_SITE: &str = "SELECT b.image_data FROM icon_mapping m JOIN favicon_bitmaps b ON b.icon_id = m.icon_id WHERE m.page_url >= ?1 AND m.page_url < ?2 AND length(b.image_data) > 0 ORDER BY length(m.page_url), abs(b.width - 32) LIMIT 1";

/// The icons of `bookmarks`, by address, from the database beside the file they were read from.
/// None where there is no such database, or it cannot be read: a bookmark does without.
pub(super) fn beside(file: &Path, bookmarks: &[Bookmark]) -> Vec<(String, Vec<u8>)> {
    let database = file.with_file_name("Favicons");
    if bookmarks.is_empty() || !database.is_file() {
        return Vec::new();
    }
    let mut addresses = Vec::new();
    gather(bookmarks, &mut addresses);
    read(&database, &addresses).unwrap_or_else(|error| {
        eprintln!("Sid: could not read the icons beside the bookmarks: {error}");
        Vec::new()
    })
}

fn gather<'a>(bookmarks: &'a [Bookmark], addresses: &mut Vec<&'a str>) {
    for bookmark in bookmarks {
        match bookmark {
            Bookmark::Page(page) => addresses.push(&page.url),
            Bookmark::Folder { pages, folders, .. } => {
                addresses.extend(pages.iter().map(|page| page.url.as_str()));
                gather(folders, addresses);
            }
        }
    }
}

fn read(database: &Path, addresses: &[&str]) -> io::Result<Vec<(String, Vec<u8>)>> {
    // The browser may hold its database open and locked: read a copy.
    let copy = snapshot(database)?;
    let query = || -> Result<_, rusqlite::Error> {
        let db = Connection::open_with_flags(
            &copy.1,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let mut of_page = db.prepare(OF_PAGE)?;
        let mut of_site = db.prepare(OF_SITE)?;
        let mut icons = Vec::new();
        for &address in addresses {
            let Ok(url) = url::Url::parse(address) else {
                continue;
            };
            if !matches!(url.scheme(), "http" | "https") {
                continue;
            }
            // Every address of the site begins with its origin and "/", and sorts before the
            // origin and "0", the character after "/".
            let origin = url.origin().ascii_serialization();
            let icon = of_page
                .query_row([address], |row| row.get::<_, Vec<u8>>(0))
                .or_else(|_| {
                    of_site.query_row([format!("{origin}/"), format!("{origin}0")], |row| {
                        row.get::<_, Vec<u8>>(0)
                    })
                });
            if let Ok(png) = icon {
                icons.push((address.to_owned(), png));
            }
        }
        Ok(icons)
    };
    query().map_err(io::Error::other)
}
