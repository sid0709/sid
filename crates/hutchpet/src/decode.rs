//! A clip's frames as pictures.

use std::io::Cursor;

use image::{AnimationDecoder, Frame, ImageResult, Rgba, codecs::webp::WebPDecoder};

/// The frames of one clip in order, each the whole canvas, in straight RGBA.
pub type Frames = Vec<Frame>;

/// Decodes a clip's animated WebP into whole frames (each one composed over the frames before it, on a clear
/// canvas).
pub fn decode(bytes: &[u8]) -> ImageResult<Frames> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes))?;
    decoder.set_background_color(Rgba([0, 0, 0, 0]))?;
    decoder.into_frames().collect_frames()
}
