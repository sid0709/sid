//! Made-up documents for the tests: PDFs written by Quartz, with real fonts, and by hand where something odd is wanted.

use std::{ffi::c_void, path::Path, ptr};

use cocoa::{
    base::{id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{class, msg_send, sel, sel_impl};

use crate::foundation::{Pool, dictionary, file_url, nsstring};

/// An A4 page, in points.
pub(super) const WIDTH: f64 = 595.;
pub(super) const HEIGHT: f64 = 842.;

/// Words at a place on a page: how far from its left edge, how far under its top, and how large.
pub(super) type Line<'a> = (f64, f64, f64, &'a str);

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPDFContextCreateWithURL(url: id, page: *const NSRect, about: *const c_void)
    -> *mut c_void;
    fn CGPDFContextBeginPage(context: *mut c_void, about: *const c_void);
    fn CGPDFContextEndPage(context: *mut c_void);
    fn CGPDFContextClose(context: *mut c_void);
    fn CGContextRelease(context: *mut c_void);
    fn CGContextSetRGBFillColor(context: *mut c_void, red: f64, green: f64, blue: f64, alpha: f64);
    fn CGContextFillRect(context: *mut c_void, place: NSRect);
}

/// Writes a PDF with these lines on its pages, in this order. A page without any gets a dark picture, as a scan is one.
pub(super) fn written(file: &Path, pages: &[Vec<Line>]) {
    let _pool = Pool::new();
    let page = NSRect::new(NSPoint::new(0., 0.), NSSize::new(WIDTH, HEIGHT));
    // SAFETY: Quartz and AppKit calls with their documented types; the context is checked, and released once.
    unsafe {
        let context = CGPDFContextCreateWithURL(file_url(file), &page, ptr::null());
        assert!(!context.is_null());
        for lines in pages {
            CGPDFContextBeginPage(context, ptr::null());
            if lines.is_empty() {
                CGContextSetRGBFillColor(context, 0.2, 0.2, 0.3, 1.);
                CGContextFillRect(
                    context,
                    NSRect::new(NSPoint::new(80., 200.), NSSize::new(400., 500.)),
                );
            }
            let drawing: id = msg_send![class!(NSGraphicsContext), graphicsContextWithCGContext: context flipped: false];
            let _: () = msg_send![class!(NSGraphicsContext), saveGraphicsState];
            let _: () = msg_send![class!(NSGraphicsContext), setCurrentContext: drawing];
            for (left, down, size, words) in lines {
                let font: id =
                    msg_send![class!(NSFont), fontWithName: nsstring("Arial") size: *size];
                let name = nsstring("NSFont");
                let words = nsstring(words);
                let place = NSPoint::new(*left, HEIGHT - down - size);
                let _: () = msg_send![words, drawAtPoint: place withAttributes: dictionary(&[(name, font)])];
            }
            let _: () = msg_send![class!(NSGraphicsContext), restoreGraphicsState];
            CGPDFContextEndPage(context);
        }
        CGPDFContextClose(context);
        CGContextRelease(context);
    }
}

/// The same PDF, shut with a password.
pub(super) fn locked(file: &Path, shut: &Path) {
    let _pool = Pool::new();
    // SAFETY: PDFKit calls with their documented types, on a document that was just written.
    unsafe {
        let document: id = msg_send![class!(PDFDocument), alloc];
        let document: id = msg_send![document, initWithURL: file_url(file)];
        assert!(document != nil);
        let word = nsstring("open sesame");
        let options = dictionary(&[
            (nsstring("kCGPDFContextUserPassword"), word),
            (nsstring("kCGPDFContextOwnerPassword"), word),
        ]);
        let written: bool = msg_send![document, writeToURL: file_url(shut) withOptions: options];
        assert!(written);
    }
}

/// A PDF of one page written by hand: what draws it, and what else is said of the page.
pub(super) fn by_hand(drawing: &str, page: &str) -> Vec<u8> {
    made_of(drawing, page, None)
}

/// The same with a font that says of its signs from the space on that they are the letters from `first` on.
pub(super) fn in_letters_from(first: char, drawing: &str) -> Vec<u8> {
    made_of(drawing, "", Some(first))
}

fn made_of(drawing: &str, page: &str, letters: Option<char>) -> Vec<u8> {
    let said = letters.map_or("", |_| "/ToUnicode 6 0 R");
    let letters = letters.map(|first| {
        format!(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CMapName /Own def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\n\
             endcodespacerange\n1 beginbfrange\n<20> <7E> <{:04X}>\nendbfrange\nendcmap\nend\nend",
            u32::from(first)
        )
    });
    let mut objects = vec![
        "<</Type/Catalog/Pages 2 0 R/AcroForm<</Fields[]>>>>".to_owned(),
        "<</Type/Pages/Count 1/Kids[4 0 R]>>".to_owned(),
        format!("<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding{said}>>"),
        format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {WIDTH} {HEIGHT}]/Resources<</Font<</F 3 0 R>>>>/Contents 5 0 R{page}>>"
        ),
        format!("<</Length {}>>stream\n{drawing}\nendstream", drawing.len()),
    ];
    objects.extend(letters.map(|map| format!("<</Length {}>>stream\n{map}\nendstream", map.len())));
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut starts = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        starts.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", at + 1).bytes());
    }
    let table = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for start in starts {
        out.extend(format!("{start:010} 00000 n \n").bytes());
    }
    let count = objects.len() + 1;
    out.extend(format!("trailer<</Size {count}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF\n").bytes());
    out
}

/// What draws words at a place, counted from the foot of the page as a PDF does.
pub(super) fn words(left: f64, bottom: f64, words: &str) -> String {
    format!("BT /F 11 Tf 1 0 0 1 {left} {bottom} Tm ({words}) Tj ET\n")
}
