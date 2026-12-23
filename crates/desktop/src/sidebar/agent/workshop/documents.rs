//! Which of the Mac's readers opens which kind of document, by what is in the file and not by its name.

use std::{path::Path, sync::atomic::AtomicBool};

use sid_harness::work::{Document, Shape, extension, kind_of, words_of_page};

use super::{
    pdf::{self, Pdf},
    picture,
    tool::Bench,
};

/// The kinds of document that `textutil` makes into a web page, and writes from one: all but Word's own of today, which the
/// harness writes itself.
pub(super) const WRITTEN: [&str; 4] = ["docx", "doc", "rtf", "odt"];
/// The longest side of a document drawn as Quick Look shows it, in pixels.
const LOOK_SIDE: usize = 1_600;

pub(super) fn read(document: &Path, stopped: &AtomicBool) -> Result<Document, String> {
    let kind = kind_of(document)?;
    if kind.extension == "pdf" {
        return pdf::read(document, stopped);
    }
    let page = page_of(document, kind.extension, stopped)?;
    Ok(Document {
        words: words_of_page(&page),
        pages: 0,
    })
}

/// The document as a web page. Word files and rich text are opened by `textutil`, which keeps their tables and lists; what
/// it does not open, the old kinds of tables and slides among them, by Quick Look.
fn page_of(document: &Path, end: &str, stopped: &AtomicBool) -> Result<String, String> {
    let bench = Bench::with(document, end)?;
    let page = if WRITTEN.contains(&end) {
        bench.textutil(end, "html", stopped)?
    } else {
        bench.preview(stopped)?
    };
    let page =
        std::fs::read(page).map_err(|error| format!("The document could not be read: {error}"))?;
    Ok(String::from_utf8_lossy(&page).into_owned())
}

pub(super) fn draw(file: &Path, page: usize, stopped: &AtomicBool) -> Result<Vec<u8>, String> {
    let kind = kind_of(file)?;
    if kind.extension == "pdf" {
        return Pdf::open(file)?.draw(page);
    }
    if kind.shape == Shape::Picture {
        return picture::drawn(file, page);
    }
    if page != 1 {
        return Err("Only the first page of such a document is shown.".into());
    }
    let end = if kind.extension.is_empty() {
        extension(&file.to_string_lossy())
    } else {
        kind.extension.to_owned()
    };
    let look = Bench::with(file, &end)?;
    let look = std::fs::read(look.look(LOOK_SIDE, stopped)?);
    look.map_err(|error| format!("The document could not be drawn: {error}"))
}

pub(super) fn rewrite(from: &Path, to: &Path, stopped: &AtomicBool) -> Result<(), String> {
    let (kind, end) = (kind_of(from)?.extension, extension(&to.to_string_lossy()));
    let bench = Bench::with(from, kind)?;
    let written = bench.textutil(kind, &end, stopped)?;
    std::fs::copy(written, to)
        .map_err(|error| format!("The document could not be kept: {error}"))?;
    Ok(())
}
