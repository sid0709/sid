//! A PDF through PDFKit: the words of every page in the order a person reads them, with what was filled into its fields,
//! noted on it and linked from it, and a page as a picture.

mod marks;
mod page;

use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use cocoa::{
    base::{NO, id, nil},
    foundation::NSUInteger,
};
use objc::{class, msg_send, runtime::BOOL, sel, sel_impl};
use sid_harness::work::Document;

use super::letters;
use crate::foundation::{Pool, file_url};
use page::{Page, Told};

#[link(name = "PDFKit", kind = "framework")]
unsafe extern "C" {}

/// The longest side of a page drawn to be read, in pixels: small print is still sharp in it, and models look at no more.
const PICTURE_SIDE: f64 = 1_600.;

/// How many pages are read before the document is opened anew. PDFKit keeps what it made of every page it read, which is a
/// quarter of a megabyte for each.
const AT_ONCE: usize = 100;

/// The words of the whole document at `file`, page by page. A document in which no page holds words has none: it is a scan,
/// or its letters are drawn.
pub(super) fn read(file: &Path, stopped: &AtomicBool) -> Result<Document, String> {
    let pages = Pdf::open(file)?.pages();
    let mut told = Vec::with_capacity(pages);
    each_page(file, pages, stopped, |_, page| told.push(page.told()))?;
    if told.iter().all(|page| page.words.is_empty()) {
        return Ok(Document {
            words: String::new(),
            pages,
        });
    }
    // Nobody would miss what a page shows besides its words, or has instead of them: it is looked at.
    if told.iter().any(|page| page.is_short) {
        each_page(file, pages, stopped, |at, page| {
            if told[at].is_short {
                told[at].shows_more = page.shows_more_than(&told[at]);
            }
        })?;
    }
    Ok(Document {
        words: letters::composed(&joined(&told)),
        pages,
    })
}

/// Goes through the pages of the document at `file`, each with its index.
fn each_page(
    file: &Path,
    pages: usize,
    stopped: &AtomicBool,
    mut take: impl FnMut(usize, &Page),
) -> Result<(), String> {
    for first in (0..pages).step_by(AT_ONCE) {
        // Each is closed before the next is opened: what holds its objects lets go of those made after it as well.
        let document = Pdf::open(file)?;
        for at in first..pages.min(first + AT_ONCE) {
            if stopped.load(Ordering::Relaxed) {
                return Err("It was stopped.".into());
            }
            take(at, &document.page(at + 1)?);
        }
    }
    Ok(())
}

/// An open PDF, used on the thread that opened it.
pub(super) struct Pdf {
    document: id,
    /// Last, so that it holds what the document is made of until the document is done with.
    _pool: Pool,
}

impl Pdf {
    pub(super) fn open(file: &Path) -> Result<Self, String> {
        let pool = Pool::new();
        // SAFETY: PDFKit calls with their documented types, on objects checked for nil, inside the pool above, which lives
        // as long as the document it holds.
        unsafe {
            let document: id = msg_send![class!(PDFDocument), alloc];
            let document: id = msg_send![document, initWithURL: file_url(file)];
            if document == nil {
                return Err("The PDF is broken: it cannot be opened.".into());
            }
            let _: id = msg_send![document, autorelease];
            let locked: BOOL = msg_send![document, isLocked];
            if locked != NO {
                return Err(
                    "The PDF is locked with a password, and cannot be read without it.".into(),
                );
            }
            let opened = Self {
                document,
                _pool: pool,
            };
            if opened.pages() == 0 {
                return Err("The PDF is broken: it has no pages.".into());
            }
            Ok(opened)
        }
    }

    fn pages(&self) -> usize {
        // SAFETY: a live `PDFDocument`.
        let count: NSUInteger = unsafe { msg_send![self.document, pageCount] };
        count as usize
    }

    /// One page as a PNG, upright as it is shown.
    pub(super) fn draw(&self, number: usize) -> Result<Vec<u8>, String> {
        let pages = self.pages();
        if number == 0 || number > pages {
            let has = if pages == 1 {
                "1 page".into()
            } else {
                format!("{pages} pages")
            };
            return Err(format!("There is no page {number}: the PDF has {has}."));
        }
        self.page(number)?.drawn(PICTURE_SIDE)?.png()
    }

    /// The page with this number, counted from 1.
    fn page(&self, number: usize) -> Result<Page, String> {
        // SAFETY: a live document, and the number of one of its pages, whose index begins at 0.
        unsafe { Page::of(self.document, number) }
            .ok_or_else(|| format!("Page {number} of the PDF is broken."))
    }
}

/// The pages of a document as one text, told apart by their numbers, each with what it shows besides its words.
fn joined(pages: &[Told]) -> String {
    const MORE: &str =
        "it shows something that is no words here, such as a scan, a picture or a drawing";
    if let [page] = pages {
        return if page.shows_more {
            format!("{}\n\n[Besides these words {MORE}.]", page.words)
        } else {
            page.words.clone()
        };
    }
    let page = |(at, page): (usize, &Told)| {
        let head = format!("page {} of {}", at + 1, pages.len());
        match (page.words.is_empty(), page.shows_more) {
            (true, true) => format!("[{head}: no words, but {MORE}]"),
            (true, false) => format!("[{head}: empty]"),
            (false, true) => format!("[{head}; besides these words {MORE}]\n{}", page.words),
            (false, false) => format!("[{head}]\n{}", page.words),
        }
    };
    pages
        .iter()
        .enumerate()
        .map(page)
        .collect::<Vec<_>>()
        .join("\n\n")
}
