//! The mark of a file: a picture's own look, else the sign of its kind on a tile.

use design_tokens::Tokens;
use gpui::{App, Div, ObjectFit, Pixels, Window, div, img, prelude::*};

use super::look::Sight;
use crate::assets::sf_icon;

/// The sign of a kind of file. The kinds are the harness's, by their media type.
fn sign(media: &str) -> &'static str {
    let (family, kind) = media.split_once('/').unwrap_or((media, ""));
    match (family, kind) {
        ("image", _) => "picture",
        ("audio", _) => "sound",
        ("video", _) => "film",
        (_, "html") => "browser",
        (_, "calendar") => "cal",
        (_, "json" | "xml" | "yaml" | "x-python" | "javascript" | "css") => "code",
        (_, "zip" | "gzip" | "x-7z-compressed" | "vnd.rar" | "x-tar") => "archive",
        (_, "csv" | "tab-separated-values" | "vnd.ms-excel") => "table",
        (_, kind) if kind.contains("spreadsheet") => "table",
        (_, "vnd.ms-powerpoint") => "slides",
        (_, kind) if kind.contains("presentation") => "slides",
        (_, "octet-stream" | "") => "file",
        _ => "doc",
    }
}

/// The tile, `size` across, with a picture's look in it when the file is one.
pub(super) fn mark(
    media: &str,
    sight: Option<Sight>,
    (size, radius, sign_size): (Pixels, Pixels, f32),
    dark: bool,
) -> Div {
    let t = Tokens::of(dark);
    let sign = sign(media);
    let sign = move || {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(sf_icon(sign, sign_size, t.ink_icon))
    };
    let tile = div()
        .flex_none()
        .size(size)
        .rounded(radius)
        .overflow_hidden()
        .bg(t.fill_chip);
    match sight {
        Some(sight) => tile.child(
            img(move |window: &mut Window, cx: &mut App| sight.look(window, cx))
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover)
                .with_fallback(move || sign().into_any_element()),
        ),
        None => tile.child(sign()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sid_harness::{mission::MadeFile, work::Handed};

    use super::sign;

    /// The sign of a file with these bytes in it, as the harness tells what it is.
    fn of(name: &str, bytes: &[u8]) -> &'static str {
        let file = Handed::Bytes {
            name: name.into(),
            bytes: Arc::from(bytes),
        };
        sign(&MadeFile::seen(&file).expect("what the file is").media)
    }

    #[test]
    fn a_file_has_the_sign_of_its_kind() {
        for (name, bytes, wanted) in [
            ("lamp.png", &b"\x89PNG\r\n\x1a\n...."[..], "picture"),
            ("mark.svg", b"<svg xmlns='http://www.w3.org/2000/svg'/>", "picture"),
            ("memo.mp3", b"ID3\x04....", "sound"),
            ("clip.mp4", b"\0\0\0\x18ftypisom....", "film"),
            ("page.html", b"<!doctype html><p>Lamps", "browser"),
            ("days.ics", b"BEGIN:VCALENDAR", "cal"),
            ("sum.py", b"print(1)", "code"),
            ("data.json", b"{}", "code"),
            ("all.zip", b"PK\x03\x04", "archive"),
            ("all.gz", b"\x1f\x8b\x08", "archive"),
            ("prices.csv", b"lamp,price", "table"),
            ("old.xls", b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", "table"),
            ("old.ppt", b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", "slides"),
            ("bill.pdf", b"%PDF-1.7", "doc"),
            ("notes.txt", b"Three lamps", "doc"),
            ("letter.eml", b"To: someone", "doc"),
            ("blob", &[0, 1, 2, 3, 0, 9, 8, 255], "file"),
        ] {
            assert_eq!(of(name, bytes), wanted, "{name}");
        }
        for (media, wanted) in [
            (
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                "table",
            ),
            ("application/vnd.oasis.opendocument.spreadsheet", "table"),
            (
                "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                "slides",
            ),
            ("application/vnd.oasis.opendocument.presentation", "slides"),
            (
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                "doc",
            ),
            ("application/epub+zip", "doc"),
            ("", "file"),
        ] {
            assert_eq!(sign(media), wanted, "{media}");
        }
    }
}
