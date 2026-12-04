//! Without the Mac's readers, text files and pictures are read; PDFs and office documents are not.

use std::{fs::File, io::BufWriter, path::Path};

use image::{DynamicImage, ImageDecoder as _, ImageReader, codecs::jpeg::JpegEncoder};
use memory_vault::{Reading, names::random_id};

use super::{PICTURE_SIDE, nothing};

pub(super) fn pdf(_file: &Path, _folder: &Path, _reads_images: bool) -> Reading {
    nothing("this kind of file is not read")
}

pub(super) fn document(_file: &Path) -> Reading {
    nothing("this kind of file is not read")
}

pub(super) fn picture(file: &Path, folder: &Path) -> Reading {
    let Some(picture) = open(file) else {
        return nothing("the picture could not be opened");
    };
    let picture = if picture.width().max(picture.height()) > PICTURE_SIDE {
        picture.thumbnail(PICTURE_SIDE, PICTURE_SIDE)
    } else {
        picture
    };
    let path = folder.join(format!("{}.jpg", random_id("", 32)));
    let written = File::create(&path).ok().and_then(|file| {
        JpegEncoder::new_with_quality(BufWriter::new(file), 70)
            .encode_image(&picture.to_rgb8())
            .ok()
    });
    match written {
        Some(()) => Reading::Image(path),
        None => nothing("the picture could not be shrunk"),
    }
}

/// The picture, turned the way its camera says.
fn open(file: &Path) -> Option<DynamicImage> {
    let mut decoder = ImageReader::open(file)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    Some(picture)
}
