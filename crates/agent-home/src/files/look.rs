//! A picture's own look, small and square, for the tile of its card. It is made once and in the background, when its card
//! is first drawn: a photograph takes a while to read.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io::{BufRead, Cursor, Seek},
    sync::Arc,
};

use gpui::{App, Asset, ImageCacheError, RenderImage, Window};
use image::{DynamicImage, Frame, ImageDecoder as _, ImageReader, Limits, imageops};
use sid_harness::{mission::MadeFile, work::Handed};

type Look = Arc<RenderImage>;

/// How many pixels it is across: enough for the largest tile on a screen with two pixels to a point.
const ACROSS: u32 = 80;
/// The largest picture read for it, in memory. A larger one has the sign of its kind.
const MOST: u64 = 320 * 1024 * 1024;

/// A picture whose look a card shows. The look is kept for as long as the app runs, under where the picture is and how large
/// it is, so that one made anew is read anew.
#[derive(Clone)]
pub(super) struct Sight {
    of: Handed,
    key: u64,
}

impl Sight {
    /// The picture in `file`, wherever it is on the disk. None for a file that is none, or is not there.
    pub(super) fn of_file(file: &MadeFile) -> Option<Self> {
        let there = !file.path.as_os_str().is_empty();
        (there && file.media.starts_with("image/")).then(|| {
            let mut key = DefaultHasher::new();
            (&file.path, file.bytes).hash(&mut key);
            Self {
                of: Handed::File(file.path.clone()),
                key: key.finish(),
            }
        })
    }

    /// The picture in something the person hands over, which may be no file yet: `key` is that of no other.
    pub(super) fn of_handed(handed: &Handed, file: &MadeFile, key: u64) -> Option<Self> {
        match handed {
            Handed::File(_) => Self::of_file(file),
            Handed::Bytes { .. } => file.media.starts_with("image/").then(|| Self {
                of: handed.clone(),
                key,
            }),
        }
    }

    /// The look, for an `img`: nothing while it is made, and an error for a picture that cannot be read.
    pub(super) fn look(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Look, ImageCacheError>> {
        let look = window.use_asset::<Looks>(self, cx)?;
        Some(look.ok_or_else(|| ImageCacheError::Asset("no picture that can be read".into())))
    }
}

impl Hash for Sight {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

/// The looks made so far.
enum Looks {}

impl Asset for Looks {
    type Source = Sight;
    type Output = Option<Look>;

    fn load(sight: Sight, _: &mut App) -> impl Future<Output = Option<Look>> + Send + 'static {
        async move { look(&sight.of) }
    }
}

/// The longest side of a picture shown large: what a screen's graphics take in one piece with room to spare.
const LONGEST: u32 = 8192;
/// Of the sizes a picture is kept in, the smallest is about this large.
const SMALLEST: u32 = 1024;

/// Whether Sid shows a file of this media type large by itself.
pub fn is_shown(media: &str) -> bool {
    image::ImageFormat::from_mime_type(media).is_some_and(|format| format.reading_enabled())
}

/// A picture as large as it is, then each time half as large, and the size it has. None for one that cannot be read.
pub(crate) fn sizes(file: &Handed) -> Option<(Vec<Look>, (f32, f32))> {
    let picture = open(file)?;
    let size = (picture.width() as f32, picture.height() as f32);
    let picture = if picture.width().max(picture.height()) > LONGEST {
        picture.thumbnail(LONGEST, LONGEST)
    } else {
        picture
    };
    let mut pixels = picture.into_rgba8();
    // GPUI draws blue first.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let mut looks = Vec::new();
    while pixels.width().max(pixels.height()) > SMALLEST {
        let half = |side: u32| (side / 2).max(1);
        let smaller = imageops::thumbnail(&pixels, half(pixels.width()), half(pixels.height()));
        looks.push(std::mem::replace(&mut pixels, smaller));
    }
    looks.push(pixels);
    let looks = looks.into_iter();
    let looks = looks.map(|pixels| Arc::new(RenderImage::new([Frame::new(pixels)])));
    Some((looks.collect(), size))
}

fn open(file: &Handed) -> Option<DynamicImage> {
    match file {
        Handed::File(path) => read(ImageReader::open(path).ok()?),
        Handed::Bytes { bytes, .. } => read(ImageReader::new(Cursor::new(&bytes[..]))),
    }
}

/// The look of a picture, turned as its camera was held. None for a file that is no picture, or none that can be read.
fn look(file: &Handed) -> Option<Look> {
    let picture = open(file)?;
    let side = picture.width().min(picture.height());
    let (left, top) = (
        (picture.width() - side) / 2,
        (picture.height() - side) / 2,
    );
    let square = imageops::crop_imm(&picture, left, top, side, side);
    let across = side.min(ACROSS);
    let mut pixels = imageops::thumbnail(&*square, across, across);
    // GPUI draws blue first.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
}

fn read<R: BufRead + Seek>(reader: ImageReader<R>) -> Option<DynamicImage> {
    let mut reader = reader.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    if decoder.total_bytes() > MOST {
        return None;
    }
    let turned = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(turned) = turned {
        picture.apply_orientation(turned);
    }
    Some(picture)
}

#[cfg(test)]
mod tests {
    use image::{ImageFormat, Rgb, RgbImage};

    use super::*;

    const RED: Rgb<u8> = Rgb([200, 10, 20]);
    const BLUE: Rgb<u8> = Rgb([10, 20, 200]);

    fn handed(picture: RgbImage, format: ImageFormat) -> Handed {
        let mut bytes = Cursor::new(Vec::new());
        picture.write_to(&mut bytes, format).expect("a picture");
        Handed::Bytes {
            name: "lamp".into(),
            bytes: bytes.into_inner().into(),
        }
    }

    /// The first colour of the look, as it was in the picture, and how large the look is.
    fn first(look: &RenderImage) -> ([u8; 3], (i32, i32)) {
        let bytes = look.as_bytes(0).expect("a frame");
        let size = look.size(0);
        (
            [bytes[2], bytes[1], bytes[0]],
            (size.width.0, size.height.0),
        )
    }

    #[test]
    fn a_picture_is_made_small_out_of_its_middle() {
        // Red at both sides, and blue in the middle, which is as wide as the picture is high.
        let wide = RgbImage::from_fn(600, 200, |x, _| {
            if (200..400).contains(&x) { BLUE } else { RED }
        });
        let small = look(&handed(wide, ImageFormat::Png)).expect("a look");
        assert_eq!(first(&small), (BLUE.0, (80, 80)));
        // A picture smaller than the look stays as it is: it is not made blurred.
        let icon = RgbImage::from_pixel(16, 24, RED);
        let small = look(&handed(icon, ImageFormat::Png)).expect("a look");
        assert_eq!(first(&small), (RED.0, (16, 16)));
    }

    #[test]
    fn a_large_picture_is_kept_in_the_sizes_it_is_shown_in() {
        let wide = |width, height| handed(RgbImage::from_pixel(width, height, RED), ImageFormat::Png);
        let kept = |file: &Handed| {
            let (looks, size) = sizes(file).expect("a picture");
            let looks: Vec<_> = looks.iter().map(|look| first(look)).collect();
            assert!(looks.iter().all(|(colour, _)| *colour == RED.0));
            (looks.iter().map(|look| look.1).collect::<Vec<_>>(), size)
        };
        let sizes_of_wide = vec![(3000, 300), (1500, 150), (750, 75)];
        assert_eq!(kept(&wide(3000, 300)), (sizes_of_wide, (3000., 300.)));
        assert_eq!(kept(&wide(40, 30)), (vec![(40, 30)], (40., 30.)));
        // One past what is drawn in one piece says its own size all the same.
        let (looks, size) = kept(&wide(10_000, 10));
        assert_eq!((looks[0], size), ((8192, 8), (10_000., 10.)));
        assert!(is_shown("image/png") && is_shown("image/jpeg") && is_shown("image/webp"));
        assert!(!is_shown("image/svg+xml") && !is_shown("image/heic") && !is_shown("text/csv"));
    }

    #[test]
    fn a_picture_on_the_disk_is_read_whatever_its_name_says() {
        let folder = std::env::temp_dir().join(format!("sid-look-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("lamp.txt");
        RgbImage::from_pixel(100, 100, BLUE)
            .save_with_format(&path, ImageFormat::Png)
            .unwrap();
        assert!(look(&Handed::File(path.clone())).is_some());
        std::fs::write(&path, "Three lamps").unwrap();
        assert!(look(&Handed::File(path.clone())).is_none());
        assert!(look(&Handed::File(folder.join("gone.png"))).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// A photograph is kept as the camera's sensor saw it, with how the camera was held beside it.
    #[test]
    fn a_photograph_is_turned_as_the_camera_was_held() {
        // Its left half is red. Held on its side, that half is the top.
        let sensor = RgbImage::from_fn(200, 200, |x, _| if x < 100 { RED } else { BLUE });
        let Handed::Bytes { bytes, .. } = handed(sensor, ImageFormat::Jpeg) else {
            unreachable!("the test makes bytes")
        };
        let turned = with_orientation(&bytes, 6);
        let look = look(&Handed::Bytes {
            name: "lamp.jpg".into(),
            bytes: turned.into(),
        })
        .expect("a look");
        let bytes = look.as_bytes(0).expect("a frame");
        let row = |y: usize| {
            let at = (y * 80 + 40) * 4;
            // Blue comes first.
            bytes[at + 2] > bytes[at]
        };
        assert!(row(10), "red at the top");
        assert!(!row(70), "blue at the foot");
    }

    /// The JPEG with an Exif block that says how the camera was held.
    fn with_orientation(jpeg: &[u8], turned: u8) -> Vec<u8> {
        let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08".to_vec();
        // One entry: the orientation (0x0112), one short.
        exif.extend([0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, turned, 0, 0, 0, 0, 0, 0]);
        let length = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
        let mut out = jpeg[..2].to_vec();
        out.extend([0xFF, 0xE1]);
        out.extend(length);
        out.extend(exif);
        out.extend(&jpeg[2..]);
        out
    }
}
