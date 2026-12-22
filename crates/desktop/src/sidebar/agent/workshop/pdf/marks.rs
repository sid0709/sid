//! What stands on a page and is none of its words: what the fields of a form were filled in with, what was typed or noted
//! onto the page, and the addresses its links lead to.

use cocoa::{
    base::{id, nil},
    foundation::{NSInteger, NSPoint, NSRect, NSSize, NSUInteger},
};
use objc::{msg_send, sel, sel_impl};

use super::{
    super::{layout::Word, letters},
    page::word,
};
use crate::foundation::{nsstring, string};

/// `kPDFWidgetPushButtonControl`, and `kPDFWidgetOnState`, the state of a box that is ticked.
const PUSHED: NSInteger = 0;
const TICKED: NSInteger = 1;
/// The flags of a mark that is not shown: hidden, and not for the screen.
const UNSEEN: NSInteger = 1 << 1 | 1 << 5;

/// The marks on a page, each with its place. The address a link leads to is put behind the last of the page's words it is
/// on.
///
/// # Safety
/// `page` is a live `PDFPage`, and an autorelease pool is in place.
pub(super) unsafe fn read(page: id, words: &mut [Word]) -> Vec<Word> {
    let mut marks = Vec::new();
    let mut links: Vec<(NSRect, String)> = Vec::new();
    // SAFETY: PDFKit calls with their documented types on a live page; objects are checked for nil, and the indexes are
    // below the count.
    unsafe {
        let key = nsstring("/F");
        let all: id = msg_send![page, annotations];
        let count: NSUInteger = if all == nil { 0 } else { msg_send![all, count] };
        for at in 0..count {
            let mark: id = msg_send![all, objectAtIndex: at];
            let flags: id = msg_send![mark, valueForAnnotationKey: key];
            let flags: NSInteger = if flags == nil {
                0
            } else {
                msg_send![flags, integerValue]
            };
            if flags & UNSEEN != 0 {
                continue;
            }
            let place: NSRect = msg_send![mark, bounds];
            let kind = text(msg_send![mark, type]).unwrap_or_default();
            if kind == "Link" {
                links.extend(address(mark).map(|address| (place, address)));
            } else if let Some(said) = said(mark, &kind) {
                marks.push(word(said, place, 0));
            }
        }
    }
    for (at, (place, address)) in links.iter().enumerate() {
        // A link over several lines is one for each of them, and is told of once.
        if links.get(at + 1).is_none_or(|(_, next)| next != address) {
            tell(words, place, address);
        }
    }
    marks
}

/// A place for what has none.
pub(super) fn nowhere() -> NSRect {
    NSRect::new(NSPoint::new(0., 0.), NSSize::new(0., 0.))
}

/// The address a link leads to; none for a link within the document.
///
/// # Safety
/// `mark` is a live `PDFAnnotation`, and an autorelease pool is in place.
unsafe fn address(mark: id) -> Option<String> {
    // SAFETY: as the caller says; the address is checked for nil.
    unsafe {
        let address: id = msg_send![mark, URL];
        if address == nil {
            None
        } else {
            text(msg_send![address, absoluteString])
        }
    }
}

/// What a mark says: what was put into a field, whether a box is ticked, what was typed or noted.
///
/// # Safety
/// `mark` is a live `PDFAnnotation`, and an autorelease pool is in place.
unsafe fn said(mark: id, kind: &str) -> Option<String> {
    // SAFETY: as the caller says; every string is checked for nil.
    unsafe {
        match kind {
            "Widget" if text(msg_send![mark, widgetFieldType]).as_deref() == Some("/Btn") => {
                let control: NSInteger = msg_send![mark, widgetControlType];
                let state: NSInteger = msg_send![mark, buttonWidgetState];
                (control != PUSHED).then(|| if state == TICKED { "[x]" } else { "[ ]" }.into())
            }
            "Widget" => text(msg_send![mark, widgetStringValue]),
            "FreeText" => text(msg_send![mark, contents]),
            // What opens the note of another mark says the same as that one.
            "Popup" => None,
            _ => text(msg_send![mark, contents]).map(|note| format!("[note: {note}]")),
        }
    }
}

/// The words of a string that has any.
///
/// # Safety
/// `value` is nil or a live `NSString`, and an autorelease pool is in place.
unsafe fn text(value: id) -> Option<String> {
    // SAFETY: as the caller says.
    let words = if value == nil {
        String::new()
    } else {
        unsafe { string(value) }
    };
    Some(words.trim().to_owned()).filter(|words| !words.is_empty())
}

/// Puts the address of a link behind the last word it is on, unless the words are the address.
fn tell(words: &mut [Word], place: &NSRect, address: &str) {
    let on = |word: &Word| {
        let (x, y) = ((word.left + word.right) / 2., (word.bottom + word.top) / 2.);
        let (across, up) = (x - place.origin.x, y - place.origin.y);
        (0. ..=place.size.width).contains(&across) && (0. ..=place.size.height).contains(&up)
    };
    let covered: Vec<usize> = (0..words.len()).filter(|at| on(&words[*at])).collect();
    let said: String = covered.iter().map(|at| words[*at].text.as_str()).collect();
    if let Some(last) = covered
        .last()
        .filter(|_| !letters::is_same_address(&said, address))
    {
        words[*last].text.push_str(&format!(" ({address})"));
    }
}
