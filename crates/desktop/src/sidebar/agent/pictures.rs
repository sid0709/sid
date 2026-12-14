//! A picture the person asks for ("draw a cat"): the harness draws it and keeps it as a file
//! (`sid_harness::mission::picture`, docs/agent-core.md H2.3), drawn by whoever the run's clients
//! name (`options::ProviderClients`). What stays here is the picture as the chat shows it.

use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use gpui::RenderImage;
use image::{ImageReader, Limits};
use sid_harness::mission::picture::{self, Drawer};

#[derive(Clone)]
pub(crate) struct Picture {
    pub image: Arc<RenderImage>,
    pub path: PathBuf,
}

/// What came of asking for a picture: the words of the answer, and the picture when it can be
/// shown.
pub(super) struct Drawing {
    pub answer: String,
    pub picture: Option<Picture>,
}

/// Draws the picture by `drawer` (`Clients::drawer`), and makes it ready for the chat.
pub(super) fn draw(
    drawer: &Drawer,
    model: &str,
    request: &str,
    folder: &Path,
    cancelled: &AtomicBool,
) -> Result<Drawing, String> {
    let drawn = picture::draw(drawer, model, request, folder, cancelled)?;
    let picture = shown(&drawn.bytes).map(|image| Picture {
        image,
        path: drawn.path,
    });
    Ok(Drawing {
        answer: drawn.answer,
        picture,
    })
}

/// The picture as the chat shows it: small, and in the order of colours GPUI draws.
fn shown(bytes: &[u8]) -> Option<Arc<RenderImage>> {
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
