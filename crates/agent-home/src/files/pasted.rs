//! A picture on the clipboard, as a file to hand over.

use std::{io::Cursor, sync::Arc};

use gpui::{ClipboardEntry, Image, ImageFormat};
use sid_harness::work::Handed;

/// The picture on the clipboard, called `name` with the end its kind has. None when there is none, or when there are words
/// too: those are what is pasted then. What comes back makes the file, which takes a while for a large picture.
pub(super) fn picture(
    copied: impl Iterator<Item = ClipboardEntry>,
    name: String,
) -> Option<impl FnOnce() -> Handed + Send + 'static> {
    let mut found = None;
    for entry in copied {
        match entry {
            ClipboardEntry::String(words) if !words.text().is_empty() => return None,
            ClipboardEntry::String(_) => {}
            ClipboardEntry::Image(picture) => {
                found.get_or_insert(picture);
            }
        }
    }
    let picture = found?;
    Some(move || {
        let (bytes, end) = kept(picture);
        Handed::Bytes {
            name: format!("{name}.{end}"),
            bytes: Arc::from(bytes),
        }
    })
}

/// The picture's bytes and the end of its name. The system's own kinds, which few sites and no model take, become PNG.
fn kept(picture: Image) -> (Vec<u8>, &'static str) {
    match picture.format {
        ImageFormat::Png => (picture.bytes, "png"),
        ImageFormat::Jpeg => (picture.bytes, "jpg"),
        ImageFormat::Webp => (picture.bytes, "webp"),
        ImageFormat::Gif => (picture.bytes, "gif"),
        ImageFormat::Svg => (picture.bytes, "svg"),
        ImageFormat::Bmp => png(&picture.bytes).map_or((picture.bytes, "bmp"), |png| (png, "png")),
        ImageFormat::Tiff => {
            png(&picture.bytes).map_or((picture.bytes, "tiff"), |png| (png, "png"))
        }
    }
}

fn png(bytes: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory(bytes).ok()?;
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

#[cfg(test)]
mod tests {
    use gpui::ClipboardItem;
    use image::{Rgb, RgbImage};

    use super::*;

    fn bytes(format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        RgbImage::from_pixel(3, 2, Rgb([200, 10, 20]))
            .write_to(&mut bytes, format)
            .expect("a picture");
        bytes.into_inner()
    }

    fn copied(format: ImageFormat, bytes: Vec<u8>) -> Vec<ClipboardEntry> {
        let picture = Image::from_bytes(format, bytes);
        ClipboardItem::new_image(&picture).into_entries().collect()
    }

    fn words() -> impl Iterator<Item = ClipboardEntry> {
        ClipboardItem::new_string("Three lamps".into()).into_entries()
    }

    fn handed(copied: Vec<ClipboardEntry>) -> Option<(String, Vec<u8>)> {
        match picture(copied.into_iter(), "Pasted picture".into())?() {
            Handed::Bytes { name, bytes } => Some((name, bytes.to_vec())),
            Handed::File(path) => panic!("no file was copied: {path:?}"),
        }
    }

    #[test]
    fn a_picture_is_a_file_with_the_end_of_its_kind() {
        let png = bytes(image::ImageFormat::Png);
        assert_eq!(
            handed(copied(ImageFormat::Png, png.clone())),
            Some(("Pasted picture.png".into(), png))
        );
        let jpeg = bytes(image::ImageFormat::Jpeg);
        assert_eq!(
            handed(copied(ImageFormat::Jpeg, jpeg.clone())),
            Some(("Pasted picture.jpg".into(), jpeg))
        );
    }

    /// What the Mac puts on the clipboard for a picture is often a TIFF alone.
    #[test]
    fn a_picture_of_the_systems_own_kind_becomes_a_png() {
        for (format, kind) in [
            (ImageFormat::Tiff, image::ImageFormat::Tiff),
            (ImageFormat::Bmp, image::ImageFormat::Bmp),
        ] {
            let (name, png) = handed(copied(format, bytes(kind))).expect("a picture");
            assert_eq!(name, "Pasted picture.png");
            let picture = image::load_from_memory(&png).expect("a PNG").to_rgb8();
            assert_eq!(picture.dimensions(), (3, 2));
            assert_eq!(picture.get_pixel(0, 0), &Rgb([200, 10, 20]));
        }
        // One that cannot be read is handed over as it is.
        let (name, broken) = handed(copied(ImageFormat::Tiff, b"II*\0".to_vec())).expect("a file");
        assert_eq!((name.as_str(), &broken[..]), ("Pasted picture.tiff", &b"II*\0"[..]));
    }

    #[test]
    fn words_are_for_the_field() {
        assert!(handed(words().collect()).is_none());
        let mut both = copied(ImageFormat::Png, bytes(image::ImageFormat::Png));
        both.extend(words());
        assert!(handed(both).is_none(), "a table comes with its picture");
    }
}
