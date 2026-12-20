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

/// The run's tab as Full Agent draws it (docs/full-agent-harness.md §11 W4, §12.4): small for a mission's card in the
/// dock, and as large as the page in the middle of the screen needs, so that a Retina screen draws it smaller than it
/// is, never larger (blurred).
#[derive(Clone)]
pub(crate) struct Preview {
    pub card: Arc<RenderImage>,
    pub page: Arc<RenderImage>,
    /// How large the page the pictures show is, in its CSS pixels, where the run counts its cursor's place.
    pub css: (f32, f32),
}

impl Preview {
    /// Both pictures, for the window to take out of the GPU's atlas once they are replaced: GPUI keeps an image
    /// there until it is told to let it go.
    pub(crate) fn images(&self) -> [Arc<RenderImage>; 2] {
        [self.card.clone(), self.page.clone()]
    }
}

/// The largest picture for a mission's card in the dock.
const CARD: (u32, u32) = (640, 400);
/// The largest picture for the page in the middle of the screen, some 800 points wide: 1600 pixels on a Retina screen.
const PAGE: (u32, u32) = (1920, 1440);

/// The preview of the run's tab, from a picture of it (a data URL): its last look's (`browse::Preview`), or one the
/// window takes while the Full Agent shows it (`full_view/live.rs`), `scale` of its pixels to a CSS pixel (a look's
/// picture is the page's size in CSS pixels; the window's is the screen's). Made on the run's thread or in the
/// background.
pub(crate) fn preview(picture: &str, scale: f32) -> Option<Preview> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let (_, data) = picture.split_once(";base64,")?;
    if data.len() > 16 * 1024 * 1024 {
        return None;
    }
    let bytes = STANDARD.decode(data).ok()?;
    let picture = image::load_from_memory(&bytes).ok()?;
    let scale = scale.max(1.);
    let css = (
        picture.width() as f32 / scale,
        picture.height() as f32 / scale,
    );
    let card = drawn(picture.thumbnail(CARD.0, CARD.1));
    let page = if picture.width() > PAGE.0 || picture.height() > PAGE.1 {
        picture.resize(PAGE.0, PAGE.1, image::imageops::FilterType::CatmullRom)
    } else {
        picture
    };
    Some(Preview {
        card,
        page: drawn(page),
        css,
    })
}

/// A picture in the order of colours GPUI draws.
fn drawn(picture: image::DynamicImage) -> Arc<RenderImage> {
    let mut pixels = picture.to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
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
    fn a_look_s_picture_becomes_a_small_card_and_a_sharp_page_and_anything_else_none() {
        let preview = super::preview(&look(1440, 900), 1.).expect("a preview");
        assert_eq!(preview.css, (1440., 900.));
        let card = preview.card.size(0);
        assert!(card.width.0 <= 640 && card.height.0 <= 400, "{card:?}");
        // The page in the middle keeps the picture as it is: a Retina screen draws it smaller, never larger.
        let page = preview.page.size(0);
        assert_eq!((page.width.0, page.height.0), (1440, 900));
        // A HiDPI picture of the tab is made as large as the page needs, its shape kept.
        // The window's picture of the tab on a Retina screen: the page's CSS pixels are half its pixels.
        let large = super::preview(&look(2400, 1500), 2.).expect("a preview");
        assert_eq!(large.css, (1200., 750.));
        let page = large.page.size(0);
        assert_eq!((page.width.0, page.height.0), (1920, 1200));
        assert!(super::preview("data:image/jpeg;base64,not a picture", 1.).is_none());
        assert!(super::preview("no data url", 1.).is_none());
    }
}
