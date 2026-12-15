//! A picture the person asks for ("draw a cat"): the harness draws it and keeps it as a file
//! (`sid_harness::mission::picture`, docs/agent-core.md H2.3), drawn by whoever the run's clients
//! name (`options::ProviderClients`). What stays here is the picture as the chat shows it, which
//! the run's teller decodes from the file (`event::teller`).

use std::{io::Cursor, path::PathBuf, sync::Arc};

use gpui::RenderImage;
use image::{ImageReader, Limits};

#[derive(Clone)]
pub(crate) struct Picture {
    pub image: Arc<RenderImage>,
    pub path: PathBuf,
}

/// The preview of the run's tab, from the picture of its last look (a data URL, `browse::Preview`), as Full Agent's
/// mission card shows it (docs/full-agent-harness.md §11 W4). Made small on the run's thread.
pub(super) fn preview(picture: &str) -> Option<Arc<RenderImage>> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let (_, data) = picture.split_once(";base64,")?;
    if data.len() > 16 * 1024 * 1024 {
        return None;
    }
    let bytes = STANDARD.decode(data).ok()?;
    let mut pixels = image::load_from_memory(&bytes)
        .ok()?
        .thumbnail(640, 400)
        .to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

/// The picture as the chat shows it: small, and in the order of colours GPUI draws.
pub(super) fn shown(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let mut pixels = reader.decode().ok()?.thumbnail(720, 540).to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    /// A look's picture as the harness sends it: a JPEG data URL of `width` by `height`.
    fn look(width: u32, height: u32) -> String {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image::RgbImage::new(width, height))
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        format!(
            "data:image/jpeg;base64,{}",
            STANDARD.encode(bytes.into_inner())
        )
    }

    #[test]
    fn a_look_s_picture_becomes_a_small_preview_and_anything_else_none() {
        let preview = super::preview(&look(1440, 900)).expect("a preview");
        let size = preview.size(0);
        assert!(size.width.0 <= 640 && size.height.0 <= 400, "{size:?}");
        assert!(super::preview("data:image/jpeg;base64,not a picture").is_none());
        assert!(super::preview("no data url").is_none());
    }
}
