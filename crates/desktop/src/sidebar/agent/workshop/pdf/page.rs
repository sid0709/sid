//! One page of a PDF: its words with the places they stand at, and its picture.

use std::ops::Range;

use cocoa::{
    base::{id, nil},
    foundation::{NSInteger, NSRange, NSRect, NSUInteger},
};
use objc::{msg_send, sel, sel_impl};

use super::{
    super::{
        canvas::Canvas,
        layout::{self, Word},
        letters,
    },
    marks,
};
use crate::foundation::Pool;

/// `kPDFDisplayBoxCropBox`: the part of a page that is shown and printed.
const SHOWN: NSInteger = 1;
/// The longest side of a page drawn only to see whether anything is on it besides its words.
const GLANCE_SIDE: f64 = 400.;
/// How much of a page, out of 1, a picture on it fills at least. A rule, a frame or a small mark fills less.
const PICTURE: f64 = 0.005;
/// A page with fewer words than this is looked at: a scan may have a line of words under its picture.
const FEW_WORDS: usize = 40;

/// A page of an open document. What is made while it is read goes with it.
pub(super) struct Page {
    page: id,
    _pool: Pool,
}

/// What a page says.
pub(super) struct Told {
    pub(super) words: String,
    /// It says so little that it has to be looked at.
    pub(super) is_short: bool,
    /// It shows something that is none of its words.
    pub(super) shows_more: bool,
    /// Where on the page as it is shown its words are, as parts of its sides.
    places: Vec<[f64; 4]>,
}

impl Page {
    /// # Safety
    /// `document` is a live `PDFDocument` that outlives the page, and has a page with this number, counted from 1.
    pub(super) unsafe fn of(document: id, number: usize) -> Option<Self> {
        let pool = Pool::new();
        // SAFETY: as the caller says; the page belongs to the document.
        let page: id = unsafe { msg_send![document, pageAtIndex: (number - 1) as NSUInteger] };
        (page != nil).then_some(Self { page, _pool: pool })
    }

    pub(super) fn told(&self) -> Told {
        let mut words = self.placed();
        // A font that does not say which letters its signs are gives signs of nothing: such a page has to be looked at.
        if !letters::are_words(words.iter().map(|word| word.text.as_str())) {
            words.clear();
        }
        // SAFETY: a live `PDFPage`.
        let marks = unsafe { marks::read(self.page, &mut words) };
        let quarters = self.quarters();
        let is_short = words.len() < FEW_WORDS;
        let shown = self.shown();
        let placed = words.iter().chain(&marks).filter(|_| is_short);
        Told {
            is_short,
            shows_more: false,
            places: placed
                .map(|word| shown_at(word, &shown, quarters))
                .collect(),
            words: layout::lines(&words, &marks, quarters),
        }
    }

    /// Whether the page shows something where none of its words stand: a scan, a picture, a drawing.
    pub(super) fn shows_more_than(&self, told: &Told) -> bool {
        let drawn = self.drawn(GLANCE_SIDE);
        drawn.is_ok_and(|canvas| canvas.inked_outside(&told.places) > PICTURE)
    }

    /// The page drawn on white, its longer side this many pixels long.
    pub(super) fn drawn(&self, side: f64) -> Result<Canvas, String> {
        let shown = self.shown().size;
        let (width, height) = if self.quarters() % 2 == 0 {
            (shown.width, shown.height)
        } else {
            (shown.height, shown.width)
        };
        let scale = side / width.max(height);
        if !(width > 0. && height > 0. && scale.is_finite()) {
            return Err("The page has no size.".into());
        }
        let pixels = |length: f64| (length * scale).round().max(1.) as usize;
        let canvas = Canvas::paper(pixels(width), pixels(height))?;
        canvas.scale(scale);
        // SAFETY: a live page and a live context. PDFKit turns the page as it is to be shown.
        unsafe {
            let _: () = msg_send![self.page, drawWithBox: SHOWN toContext: canvas.context()];
        }
        Ok(canvas)
    }

    fn shown(&self) -> NSRect {
        // SAFETY: a live `PDFPage`.
        unsafe { msg_send![self.page, boundsForBox: SHOWN] }
    }

    /// How many quarters the page is turned to the right by to be shown.
    fn quarters(&self) -> usize {
        // SAFETY: a live `PDFPage`.
        let turned: NSInteger = unsafe { msg_send![self.page, rotation] };
        turned.rem_euclid(360) as usize / 90
    }

    /// The words of the page with the boxes they stand in. PDFKit gives the page as one string and the place of any piece
    /// of it; its lines are the pieces of that string whose words follow each other.
    fn placed(&self) -> Vec<Word> {
        // SAFETY: PDFKit and Foundation calls with their documented types; the string is checked for nil, and every range
        // is held within it before it is used.
        unsafe {
            let text: id = msg_send![self.page, string];
            let length: NSUInteger = if text == nil {
                0
            } else {
                msg_send![text, length]
            };
            if length == 0 {
                return Vec::new();
            }
            let mut units = vec![0_u16; length as usize];
            let all = NSRange::new(0, length);
            let _: () = msg_send![text, getCharacters: units.as_mut_ptr() range: all];
            let mut placed = vec![false; units.len()];
            let mut words = Vec::new();
            let mut number = 0;
            for line in self.lines(all) {
                let line = clamped(line, units.len());
                placed[line.clone()].fill(true);
                self.place(&units, line, number, &mut words);
                number += 1;
            }
            // What stands in no line of PDFKit's is kept all the same, at the end.
            let mut from = 0;
            while let Some(start) = (from..units.len()).find(|at| !placed[*at]) {
                let end = (start..units.len())
                    .find(|at| placed[*at])
                    .unwrap_or(units.len());
                self.place(&units, start..end, number, &mut words);
                (from, number) = (end, number + 1);
            }
            words
        }
    }

    /// Where each line PDFKit finds stands in the page's string.
    ///
    /// # Safety
    /// `all` is the range of the page's string.
    unsafe fn lines(&self, all: NSRange) -> Vec<NSRange> {
        let mut found = Vec::new();
        // SAFETY: as the caller says; objects are checked for nil, and the indexes are below the counts.
        unsafe {
            let whole: id = msg_send![self.page, selectionForRange: all];
            let lines: id = if whole == nil {
                nil
            } else {
                msg_send![whole, selectionsByLine]
            };
            let count: NSUInteger = if lines == nil {
                0
            } else {
                msg_send![lines, count]
            };
            for at in 0..count {
                let line: id = msg_send![lines, objectAtIndex: at];
                let ranges: NSUInteger = msg_send![line, numberOfTextRangesOnPage: self.page];
                for range in 0..ranges {
                    found.push(msg_send![line, rangeAtIndex: range onPage: self.page]);
                }
            }
        }
        found
    }

    /// Adds the words of a line, each with its box.
    ///
    /// # Safety
    /// `line` is within `units`, the page's string.
    unsafe fn place(
        &self,
        units: &[u16],
        line: Range<usize>,
        number: usize,
        words: &mut Vec<Word>,
    ) {
        let mut at = line.start;
        while at < line.end {
            if letters::is_gap(units[at]) {
                at += 1;
                continue;
            }
            let end = (at..line.end)
                .find(|at| letters::is_gap(units[*at]))
                .unwrap_or(line.end);
            let range = NSRange::new(at as NSUInteger, (end - at) as NSUInteger);
            // SAFETY: the range is within the string, as the caller says of the line.
            let place: NSRect = unsafe {
                let word: id = msg_send![self.page, selectionForRange: range];
                if word == nil {
                    marks::nowhere()
                } else {
                    msg_send![word, boundsForPage: self.page]
                }
            };
            let text = letters::plain(&String::from_utf16_lossy(&units[at..end]));
            words.push(word(text, place, number));
            at = end;
        }
    }
}

pub(super) fn word(text: String, place: NSRect, line: usize) -> Word {
    Word {
        text,
        left: place.origin.x,
        bottom: place.origin.y,
        right: place.origin.x + place.size.width,
        top: place.origin.y + place.size.height,
        line,
    }
}

/// A range PDFKit gave, held within the string it is of.
fn clamped(range: NSRange, length: usize) -> Range<usize> {
    let start = (range.location as usize).min(length);
    start..start.saturating_add(range.length as usize).min(length)
}

/// Where a word stands on the page as it is shown: the left, top, right and bottom of its box as parts of the page's sides.
fn shown_at(word: &Word, shown: &NSRect, quarters: usize) -> [f64; 4] {
    let (width, height) = (shown.size.width, shown.size.height);
    let (left, right) = (
        (word.left - shown.origin.x) / width,
        (word.right - shown.origin.x) / width,
    );
    let (bottom, top) = (
        (word.bottom - shown.origin.y) / height,
        (word.top - shown.origin.y) / height,
    );
    match quarters {
        1 => [bottom, left, top, right],
        2 => [1. - right, bottom, 1. - left, top],
        3 => [1. - top, 1. - right, 1. - bottom, 1. - left],
        _ => [left, 1. - top, right, 1. - bottom],
    }
}
