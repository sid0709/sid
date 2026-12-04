//! Reads a file the way this system reads it best, for the model that writes its memo: the text of
//! a PDF, of a Word, OpenDocument or rich-text file, or a picture shrunk to a JPEG of about a
//! thousand pixels (a scan of a PDF, or a photograph, when the model reads pictures). Never more
//! than the first 6,000 characters, and nothing that is not in the file: a file that has nothing to
//! read says why.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod portable;

#[cfg(target_os = "macos")]
use macos as system;
#[cfg(not(target_os = "macos"))]
use portable as system;

use std::{fs::File, io::Read as _, path::Path};

use memory_vault::{Reader, Reading, analyze::MAX_TEXT_CHARS};
use unicode_segmentation::UnicodeSegmentation as _;

/// The longest a picture is, in pixels: enough to read a page, a few hundred KB as a JPEG.
const PICTURE_SIDE: u32 = 1024;

pub(super) struct SystemReader;

impl Reader for SystemReader {
    fn read(&self, file: &Path, name: &str, folder: &Path, reads_images: bool) -> Reading {
        let extension = Path::new(name)
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "pdf" => system::pdf(file, folder, reads_images),
            "docx" | "doc" | "rtf" | "odt" => system::document(file),
            "txt" | "md" => plain(file),
            "png" | "jpg" | "jpeg" | "heic" | "gif" | "webp" | "tif" | "tiff" | "bmp" => {
                if reads_images {
                    system::picture(file, folder)
                } else {
                    nothing("the model does not read pictures")
                }
            }
            _ => nothing("this kind of file is not read"),
        }
    }
}

fn nothing(why: &str) -> Reading {
    Reading::Nothing(why.to_owned())
}

/// The first characters of a text the model is sent, or why there is none.
fn words(text: &str, empty: &str) -> Reading {
    let text = text.trim();
    if text.is_empty() {
        nothing(empty)
    } else {
        Reading::Text(beginning(text).to_owned())
    }
}

fn beginning(text: &str) -> &str {
    text.grapheme_indices(true)
        .nth(MAX_TEXT_CHARS)
        .map_or(text, |(end, _)| &text[..end])
}

fn plain(file: &Path) -> Reading {
    let Ok(file) = File::open(file) else {
        return nothing("the file could not be opened");
    };
    let mut data = Vec::new();
    // What can be read of the file is kept: a read that fails leaves the beginning.
    let _ = file.take(20_000).read_to_end(&mut data);
    words(
        &String::from_utf8_lossy(&data),
        "there is no text in the file",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str, contents: &[u8], reads_images: bool) -> Reading {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        std::fs::write(&file, contents).unwrap();
        SystemReader.read(&file, name, folder.path(), reads_images)
    }

    #[test]
    fn a_text_file_gives_its_first_words() {
        assert_eq!(
            read("Notes.TXT", b"  Backend engineer\n", false),
            Reading::Text("Backend engineer".into())
        );
        let long = "é".repeat(MAX_TEXT_CHARS + 50);
        let Reading::Text(text) = read("long.md", long.as_bytes(), false) else {
            panic!("a long file is read");
        };
        assert_eq!(text.chars().count(), MAX_TEXT_CHARS);
        assert_eq!(
            read("blank.txt", b" \n ", false),
            nothing("there is no text in the file")
        );
    }

    #[test]
    fn what_cannot_be_read_says_why() {
        assert_eq!(
            read("photo.png", b"not a picture", false),
            nothing("the model does not read pictures")
        );
        assert_eq!(
            read("archive.zip", b"PK", true),
            nothing("this kind of file is not read")
        );
        assert_eq!(
            read("photo.png", b"not a picture", true),
            nothing("the picture could not be shrunk")
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_picture_is_shrunk_to_a_jpeg() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("wide.png");
        image::RgbImage::from_pixel(3000, 1500, image::Rgb([200, 40, 40]))
            .save(&file)
            .unwrap();
        let Reading::Image(shrunk) = SystemReader.read(&file, "wide.png", folder.path(), true)
        else {
            panic!("a picture is read");
        };
        assert_eq!(
            image::ImageReader::open(&shrunk)
                .unwrap()
                .with_guessed_format()
                .unwrap()
                .format(),
            Some(image::ImageFormat::Jpeg)
        );
        let (width, height) = image::image_dimensions(&shrunk).unwrap();
        assert_eq!((width, height), (PICTURE_SIDE, PICTURE_SIDE / 2));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_rich_text_file_and_a_pdf_give_their_words() {
        let text = "Senior backend engineer with eight years of Go and Rust experience.";
        assert_eq!(
            read(
                "resume.rtf",
                format!("{{\\rtf1\\ansi {text}}}").as_bytes(),
                false
            ),
            Reading::Text(text.into())
        );
        let Reading::Text(found) = read("resume.pdf", &pdf(text), false) else {
            panic!("a PDF with text is read");
        };
        assert!(found.contains("eight years of Go"), "{found}");
        assert_eq!(
            read("broken.pdf", b"not a PDF", false),
            nothing("the PDF could not be opened")
        );
        assert_eq!(
            read("short.pdf", &pdf("hi"), false),
            nothing("the PDF has no text in it (a scan?), and the model does not read pictures")
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_pdf_without_text_is_sent_as_a_picture_of_its_first_page() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("scan.pdf");
        std::fs::write(&file, pdf("")).unwrap();
        let Reading::Image(picture) = SystemReader.read(&file, "scan.pdf", folder.path(), true)
        else {
            panic!("a scan is sent as a picture");
        };
        let (width, height) = image::image_dimensions(&picture).unwrap();
        assert!(width.max(height) >= PICTURE_SIDE, "{width}x{height}");
    }

    /// A one-page PDF that draws `text`.
    #[cfg(target_os = "macos")]
    fn pdf(text: &str) -> Vec<u8> {
        let content = format!("BT /F1 12 Tf 20 100 Td ({text}) Tj ET");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_owned(),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        ];
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
        }
        let table = out.len();
        out.push_str(&format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len() + 1
        ));
        for offset in offsets {
            out.push_str(&format!("{offset:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            objects.len() + 1
        ));
        out.into_bytes()
    }
}
