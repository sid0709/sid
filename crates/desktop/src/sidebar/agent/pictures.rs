//! A picture the person asks for ("draw a cat"), as the reference runner draws it: one call to
//! the image model chosen in Settings, through OpenRouter, saved in the person's download folder
//! and shown in the chat. No page is opened.

use std::{
    fs,
    io::{Cursor, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::RenderImage;
use image::{ImageReader, Limits};
use serde_json::{Value, json};
use sid_harness::{
    model::clip_text,
    openrouter::{Transport, UreqTransport},
};

use crate::agent_settings::ProviderConfig;

/// The most of an error's body told to the person.
const ERROR_CHARS: usize = 300;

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

struct Drawn {
    bytes: Vec<u8>,
    extension: &'static str,
    words: String,
}

pub(super) fn draw(
    provider: &ProviderConfig,
    model: &str,
    request: &str,
    folder: &Path,
    cancelled: &AtomicBool,
) -> Result<Drawing, String> {
    let body = json!({
        "model": model,
        "messages": [{"role": "user", "content": request.trim()}],
        "modalities": ["image", "text"],
        "usage": {"include": true},
    });
    let http = UreqTransport::default()
        .post(
            &format!("{}/chat/completions", provider.endpoint()),
            &provider.bearer(),
            body.to_string().as_bytes(),
        )
        .map_err(|error| format!("the image model could not be asked: {error}"))?;
    if !(200..300).contains(&http.status) {
        return Err(format!(
            "the image model answered {}: {}",
            http.status,
            clip_text(http.body.trim(), ERROR_CHARS)
        ));
    }
    let answer: Value = serde_json::from_str(&http.body)
        .map_err(|error| format!("the image model's answer is not JSON: {error}"))?;
    let drawn = read(&answer)?;
    if cancelled.load(Ordering::Acquire) {
        return Err("Stopped.".into());
    }
    let path = save(&drawn, folder)?;
    let answer = match drawn.words.as_str() {
        "" => format!("The picture is saved as {}.", path.display()),
        words => format!("{words}\n\nThe picture is saved as {}.", path.display()),
    };
    let picture = shown(&drawn.bytes).map(|image| Picture { image, path });
    Ok(Drawing { answer, picture })
}

/// The first picture of an answer, as OpenRouter documents it or as a part of the message, with
/// the words beside it.
fn read(answer: &Value) -> Result<Drawn, String> {
    let message = &answer["choices"][0]["message"];
    let listed = message["images"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|image| image["image_url"]["url"].as_str());
    let parts = message["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["type"] == "image_url")
        .filter_map(|part| part["image_url"]["url"].as_str());
    let url = listed
        .chain(parts)
        .next()
        .ok_or("the image model answered with no picture")?;
    let (bytes, extension) = decode(url)?;
    let words = match &message["content"] {
        Value::String(text) => text.trim().to_owned(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_owned(),
        _ => String::new(),
    };
    Ok(Drawn {
        bytes,
        extension,
        words,
    })
}

fn decode(url: &str) -> Result<(Vec<u8>, &'static str), String> {
    let (head, data) = url
        .split_once(',')
        .ok_or("the picture is not a data address")?;
    let kind = head
        .strip_prefix("data:image/")
        .and_then(|rest| rest.strip_suffix(";base64"))
        .ok_or("the picture is not a picture in base64")?;
    let extension = match kind {
        "jpeg" | "jpg" => "jpg",
        "webp" => "webp",
        "gif" => "gif",
        _ => "png",
    };
    let bytes = STANDARD
        .decode(data.trim())
        .map_err(|error| format!("the picture could not be read: {error}"))?;
    Ok((bytes, extension))
}

/// Saves the picture as "Sid <time>.<ext>" in `folder`.
fn save(drawn: &Drawn, folder: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(folder)
        .map_err(|error| format!("the download folder could not be made: {error}"))?;
    let stamp = sid_harness::trace::rfc3339(SystemTime::now()).replace(':', ".");
    let path = folder.join(format!("Sid {stamp}.{}", drawn.extension));
    fs::File::create_new(&path)
        .and_then(|mut file| file.write_all(&drawn.bytes))
        .map_err(|error| format!("the picture could not be saved: {error}"))?;
    Ok(path)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_read_from_either_shape_of_the_answer() {
        let data = STANDARD.encode([137u8, 80, 78, 71]);
        let documented = json!({"choices": [{"message": {"content": "A cat.", "images": [{"image_url": {"url": format!("data:image/png;base64,{data}")}}]}}]});
        let drawn = read(&documented).unwrap();
        assert_eq!(
            (
                drawn.bytes.as_slice(),
                drawn.extension,
                drawn.words.as_str()
            ),
            (&[137u8, 80, 78, 71][..], "png", "A cat.")
        );
        let parts = json!({"choices": [{"message": {"content": [{"type": "text", "text": "Here"}, {"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{data}")}}]}}]});
        assert_eq!(read(&parts).unwrap().extension, "jpg");
        assert!(read(&json!({"choices": [{"message": {"content": "I cannot draw."}}]})).is_err());
        let temp = tempfile::tempdir().unwrap();
        let path = save(&drawn, temp.path()).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("Sid 2") && name.ends_with(".png") && !name.contains(':'),
            "{name}"
        );
    }
}
