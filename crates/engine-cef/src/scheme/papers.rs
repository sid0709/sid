//! Web pages kept on this computer that are about to be printed. Such a page is answered at an address of Sid's own scheme,
//! made up for it and known to nobody else, for as long as its `Paper` lives. What it names is found in its own folder and
//! nowhere else: no script of it runs, nothing of it goes to a network, and it leads to no other page.

use std::{
    cell::{Cell, OnceCell},
    collections::BTreeMap,
    io,
    os::raw::c_int,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use cef::*;

use super::{give, tell};

/// The host of these addresses.
const HOST: &str = "sid://paper/";
/// The page itself, beside the files it names.
const PAGE: &str = "page";
/// What such a page may load. The sandbox takes its scripts and forms away, and a page that sends its reader on; that it
/// keeps its origin lets it use the fonts beside it.
const POLICY: &str = "default-src 'none'; img-src sid://paper data:; style-src sid://paper 'unsafe-inline' data:; \
    font-src sid://paper data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; sandbox allow-same-origin";

/// The pages laid out to be printed, by the word their address has.
static LAID: Mutex<BTreeMap<String, Laid>> = Mutex::new(BTreeMap::new());

#[derive(Clone)]
struct Laid {
    page: PathBuf,
    /// The page's folder, as the system knows it.
    folder: PathBuf,
}

fn laid() -> MutexGuard<'static, BTreeMap<String, Laid>> {
    LAID.lock().unwrap_or_else(|error| error.into_inner())
}

/// A web page of this computer that opens at an address of its own until this value is gone.
pub struct Paper {
    word: String,
}

impl Paper {
    pub fn lay(page: &Path) -> io::Result<Self> {
        let page = page.canonicalize()?;
        let folder = match page.parent() {
            Some(folder) if page.is_file() => folder.to_owned(),
            _ => return Err(io::Error::other("There is no web page there.")),
        };
        let mut word = [0_u8; 16];
        getrandom::fill(&mut word).map_err(io::Error::other)?;
        let word: String = word.iter().map(|byte| format!("{byte:02x}")).collect();
        laid().insert(word.clone(), Laid { page, folder });
        Ok(Self { word })
    }

    pub fn address(&self) -> String {
        format!("{HOST}{}/{PAGE}", self.word)
    }
}

impl Drop for Paper {
    fn drop(&mut self) {
        laid().remove(&self.word);
    }
}

/// What answers `url`, when it is an address of a page to be printed or of something beside it.
pub(super) fn answer(url: &str) -> Option<ResourceHandler> {
    let asked = url.strip_prefix(HOST)?;
    Some(Sheet::new(found(asked), OnceCell::new(), Cell::new(0)))
}

/// The file an address stands for, and what it is served as.
fn found(asked: &str) -> Option<(PathBuf, &'static str)> {
    let asked = asked.split(['?', '#']).next().unwrap_or_default();
    let (word, rest) = asked.split_once('/')?;
    let laid = laid().get(word).cloned()?;
    if rest == PAGE {
        return Some((laid.page, "text/html"));
    }
    let mut file = laid.folder.clone();
    for name in rest.split('/').filter(|name| !name.is_empty()) {
        let name = plain(name)?;
        if name == ".." || name.contains(['/', '\\', '\0']) {
            return None;
        }
        file.push(name);
    }
    // A link in the folder leads nowhere outside of it.
    let file = file.canonicalize().ok()?;
    let inside = file.starts_with(&laid.folder) && file.is_file();
    let kind = kind(&file);
    inside.then_some((file, kind))
}

/// A part of an address as it is written on the disk.
fn plain(part: &str) -> Option<String> {
    let mut plain = Vec::with_capacity(part.len());
    let mut bytes = part.bytes();
    while let Some(byte) = bytes.next() {
        plain.push(if byte == b'%' {
            let digits = [bytes.next()?, bytes.next()?];
            u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?
        } else {
            byte
        });
    }
    String::from_utf8(plain).ok()
}

/// What a file beside a page is served as, by the end of its name: a style sheet and a drawing count as one only when they are
/// called so, and a picture is known by what is in it.
fn kind(file: &Path) -> &'static str {
    let end = file
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    match end.as_str() {
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => "application/octet-stream",
    }
}

/// The way its letters are written, when the file does not have to say it itself: an agent writes UTF-8 and seldom says so,
/// and a page of another kind names its own.
fn letters(body: &[u8]) -> Option<&'static str> {
    std::str::from_utf8(body).is_ok().then_some("utf-8")
}

wrap_resource_handler! {
    struct Sheet {
        file: Option<(PathBuf, &'static str)>,
        body: OnceCell<Vec<u8>>,
        offset: Cell<usize>,
    }
    impl ResourceHandler {
        /// Not on the browser's own thread, which every tab waits for: the file is read here.
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut c_int>,
            _callback: Option<&mut Callback>,
        ) -> c_int {
            if let Some((file, _)) = &self.file && let Ok(body) = std::fs::read(file) {
                let _ = self.body.set(body);
            }
            if let Some(flag) = handle_request {
                *flag = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            let Some(response) = response else {
                return;
            };
            let kind = self.file.as_ref().map_or("text/plain", |(_, kind)| kind);
            let (status, body) = match self.body.get() {
                Some(body) => (200, body.as_slice()),
                None => (404, [].as_slice()),
            };
            tell(response, status, kind, letters(body), POLICY);
            if let Some(length) = response_length {
                *length = body.len() as i64;
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: c_int,
            bytes_read: Option<&mut c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> c_int {
            let body = self.body.get().map_or([].as_slice(), Vec::as_slice);
            give(body, &self.offset, data_out, bytes_to_read, bytes_read)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(paper: &Paper, rest: &str) -> Option<(PathBuf, &'static str)> {
        let address = paper.address();
        found(&format!(
            "{}{rest}",
            address
                .strip_prefix(HOST)
                .unwrap()
                .strip_suffix(PAGE)
                .unwrap()
        ))
    }

    #[test]
    fn a_page_and_what_lies_beside_it_are_found_while_its_paper_lives() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().canonicalize().unwrap();
        std::fs::create_dir(place.join("pictures of mine")).unwrap();
        for name in [
            "plan.html",
            "look.css",
            "pictures of mine/말.png",
            "a%b.svg",
        ] {
            std::fs::write(place.join(name), name).unwrap();
        }
        let paper = Paper::lay(&place.join("plan.html")).unwrap();
        let address = paper.address();
        assert!(address.starts_with("sid://paper/") && address.ends_with("/page"));
        assert_eq!(
            at(&paper, "page"),
            Some((place.join("plan.html"), "text/html"))
        );
        assert_eq!(
            at(&paper, "page?x=1#top"),
            Some((place.join("plan.html"), "text/html"))
        );
        assert_eq!(
            at(&paper, "look.css?v=2"),
            Some((place.join("look.css"), "text/css"))
        );
        assert_eq!(
            at(&paper, "a%25b.svg"),
            Some((place.join("a%b.svg"), "image/svg+xml"))
        );
        assert_eq!(
            at(&paper, "pictures%20of%20mine/%EB%A7%90.png"),
            Some((place.join("pictures of mine/말.png"), "image/png"))
        );
        assert_eq!(at(&paper, "missing.png"), None);
        assert_eq!(
            at(&paper, "pictures%20of%20mine"),
            None,
            "a folder is no file"
        );
        let asked = address.strip_prefix(HOST).unwrap().to_owned();
        drop(paper);
        assert_eq!(found(&asked), None, "nothing answers once it is printed");
    }

    #[test]
    fn nothing_outside_the_pages_folder_is_found() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().canonicalize().unwrap();
        std::fs::create_dir(place.join("chat")).unwrap();
        std::fs::write(place.join("private.txt"), "of somebody else").unwrap();
        std::fs::write(place.join("chat/plan.html"), "a plan").unwrap();
        // Windows lets few accounts make links; there `link.png` is simply not there.
        #[cfg(unix)]
        std::os::unix::fs::symlink(place.join("private.txt"), place.join("chat/link.png")).unwrap();
        let paper = Paper::lay(&place.join("chat/plan.html")).unwrap();
        for way in [
            "../private.txt",
            "%2E%2E/private.txt",
            "..%2Fprivate.txt",
            "%2Fetc%2Fhosts",
            "/etc/hosts",
            "link.png",
            "%",
            "%zz",
            "%FF",
        ] {
            assert_eq!(at(&paper, way), None, "{way}");
        }
        let own = at(&paper, "page").unwrap();
        assert_eq!(own.0, place.join("chat/plan.html"));
        // Another page's word, or none, finds nothing.
        assert_eq!(found("0123456789abcdef0123456789abcdef/page"), None);
        assert_eq!(found("page"), None);
        assert!(
            Paper::lay(&place.join("chat")).is_err()
                && Paper::lay(&place.join("none.html")).is_err()
        );
    }

    #[test]
    fn two_pages_are_laid_out_at_once_under_words_of_their_own() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["one.html", "two.html"] {
            std::fs::write(folder.path().join(name), name).unwrap();
        }
        let one = Paper::lay(&folder.path().join("one.html")).unwrap();
        let two = Paper::lay(&folder.path().join("two.html")).unwrap();
        assert_ne!(one.address(), two.address());
        drop(one);
        assert!(at(&two, "page").unwrap().0.ends_with("two.html"));
        assert!(
            at(&two, "one.html").is_some(),
            "a page finds what lies beside it"
        );
    }

    #[test]
    fn a_page_that_does_not_say_how_it_is_written_is_told_to_be_utf_8() {
        assert_eq!(letters("Malmö 말뫼".as_bytes()), Some("utf-8"));
        // Written in another way, it says so itself.
        assert_eq!(letters(b"<meta charset=windows-1252>Malm\xF6"), None);
    }

    #[test]
    fn a_page_to_be_printed_may_run_nothing_and_reach_no_network() {
        for part in [
            "default-src 'none'",
            "form-action 'none'",
            "sandbox allow-same-origin",
        ] {
            assert!(POLICY.split("; ").any(|rule| rule == part), "{part}");
        }
        for never in ["script-src", "allow-scripts", "connect-src", "http", "*"] {
            assert!(!POLICY.contains(never), "{never}");
        }
    }
}
