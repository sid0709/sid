//! A picture the person asks for ("draw a cat"), as the reference runner draws it: one call to
//! the image model chosen in Settings (OpenRouter's chat with an image output, or OpenAI's
//! images API with an OpenAI key or a server of the person's own), saved in the person's
//! download folder and shown in the chat. No page is opened.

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

use crate::agent_settings::{KeyProvider, ProviderConfig};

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
    let provider = drawing_provider(provider)?;
    let drawn = if provider.provider == KeyProvider::OpenAi {
        // OpenAI names its models without the vendor OpenRouter puts first.
        let model = model.strip_prefix("openai/").unwrap_or(model);
        let mut body = json!({"model": model, "prompt": request.trim(), "n": 1});
        if model.starts_with("dall-e") {
            body["response_format"] = json!("b64_json");
        }
        read_images(&ask(provider, "images/generations", &body)?)?
    } else {
        let body = json!({
            "model": model,
            "messages": [{"role": "user", "content": request.trim()}],
            "modalities": ["image", "text"],
            "usage": {"include": true},
        });
        read(&ask(provider, "chat/completions", &body)?)?
    };
    if cancelled.load(Ordering::Acquire) {
        return Err("Stopped.".into());
    }
    let path = save(&drawn, folder)?;
    let saved = crate::locale::phrase("The picture is saved as {}.", &[&path.display()]);
    let answer = match drawn.words.as_str() {
        "" => saved,
        words => format!("{words}\n\n{saved}"),
    };
    let picture = shown(&drawn.bytes).map(|image| Picture { image, path });
    Ok(Drawing { answer, picture })
}

/// Who draws: the provider itself, or, while the agent runs on a plan, the key the person keeps
/// beside it (the Settings page offers any picture model for that reason). A plan alone draws none.
fn drawing_provider(provider: &ProviderConfig) -> Result<&ProviderConfig, String> {
    match provider.subscription() {
        None => Ok(provider),
        Some(_) => provider.keyed().ok_or_else(|| {
            "A plan draws no pictures. Pictures need an OpenRouter or OpenAI key, or a model server of your own."
                .into()
        }),
    }
}

/// One call to the provider's `path`, and its answer.
fn ask(provider: &ProviderConfig, path: &str, body: &Value) -> Result<Value, String> {
    let http = UreqTransport::default()
        .post(
            &format!("{}/{path}", provider.endpoint()),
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
    serde_json::from_str(&http.body)
        .map_err(|error| format!("the image model's answer is not JSON: {error}"))
}

/// The picture of an answer from OpenAI's images API, with the prompt it was drawn from when
/// the model rewrote it.
fn read_images(answer: &Value) -> Result<Drawn, String> {
    let first = &answer["data"][0];
    let data = first["b64_json"]
        .as_str()
        .ok_or("the image model answered with no picture")?;
    let bytes = STANDARD
        .decode(data.trim())
        .map_err(|error| format!("the picture could not be read: {error}"))?;
    let extension = match answer["output_format"].as_str() {
        Some("jpeg") => "jpg",
        Some("webp") => "webp",
        _ => "png",
    };
    Ok(Drawn {
        bytes,
        extension,
        words: first["revised_prompt"]
            .as_str()
            .map(|prompt| crate::locale::phrase("Drawn from: {}", &[&prompt.trim()]))
            .unwrap_or_default(),
    })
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
    fn on_a_plan_the_key_kept_beside_it_draws_and_a_plan_alone_draws_nothing() {
        use crate::agent_settings::Subscription;
        let folder = tempfile::tempdir().unwrap();
        let env = folder.path().join(".env");
        std::fs::write(&env, "OPENROUTER_API_KEY=sk-or-test\n").unwrap();
        let keyed = ProviderConfig::find(&env).unwrap();
        let plan = ProviderConfig::plan(Subscription::Claude).with_key(Some(keyed));
        let drawer = drawing_provider(&plan).unwrap();
        assert!(drawer.subscription().is_none());
        let alone = ProviderConfig::plan(Subscription::Claude);
        assert!(
            drawing_provider(&alone)
                .err()
                .is_some_and(|why| why.contains("A plan draws no pictures"))
        );
        let server = ProviderConfig::local("http://localhost:11434/v1").unwrap();
        assert!(drawing_provider(&server).is_ok());
    }

    #[test]
    fn a_picture_is_read_from_either_shape_of_the_answer() {
        let data = STANDARD.encode([137u8, 80, 78, 71]);
        let images =
            json!({"created": 1, "data": [{"b64_json": data, "revised_prompt": "A grey cat"}]});
        let drawn = read_images(&images).unwrap();
        assert_eq!(
            (drawn.extension, drawn.words.as_str()),
            ("png", "Drawn from: A grey cat")
        );
        assert!(!drawn.bytes.is_empty());
        assert!(read_images(&json!({"data": []})).is_err());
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
