use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::RenderImage;
use image::{ImageFormat, ImageReader, Limits};
use serde_json::{Value, json};

use crate::sidebar::settings::ProviderConfig;

#[derive(Clone)]
pub(crate) struct Picture {
    pub image: Arc<RenderImage>,
    pub path: PathBuf,
}

pub(super) fn draw(
    provider: &ProviderConfig,
    model: &str,
    request: &str,
    folder: &Path,
    cancelled: &AtomicBool,
) -> Result<(String, Picture), String> {
    let body = json!({
        "model": model,
        "messages": [{"role":"user","content":request}],
        "modalities": ["image","text"],
    });
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .max_redirects(0)
        .build()
        .into();
    let mut response = agent
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Authorization", provider.bearer().as_str())
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
        .map_err(|error| match error {
            ureq::Error::StatusCode(code) => format!("Image provider returned HTTP {code}."),
            _ => "Could not contact the image provider.".into(),
        })?;
    let value: Value = serde_json::from_reader(
        response
            .body_mut()
            .with_config()
            .limit(35 * 1024 * 1024)
            .reader(),
    )
    .map_err(|_| "The image provider returned an invalid response.")?;
    let message = &value["choices"][0]["message"];
    let listed = message["images"].as_array().into_iter().flatten();
    let content = message["content"].as_array().into_iter().flatten();
    let url = listed
        .chain(content)
        .find_map(|item| item["image_url"]["url"].as_str())
        .ok_or("The selected model returned no picture.")?;
    let image = decode(url)?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("Stopped.".into());
    }
    let path = save(&image, folder)?;
    let mut pixels = image.thumbnail(720, 540).to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
    let words = message["content"].as_str().map_or_else(
        || {
            message["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|part| part["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        },
        str::to_owned,
    );
    let summary = format!("{}\n\nSaved to {}.", words.trim(), path.display())
        .trim()
        .to_owned();
    Ok((summary, Picture { image, path }))
}

fn decode(url: &str) -> Result<image::DynamicImage, String> {
    let (mime, data) = url
        .split_once(',')
        .ok_or("The picture had an invalid format.")?;
    let format = match mime {
        "data:image/png;base64" => ImageFormat::Png,
        "data:image/jpeg;base64" => ImageFormat::Jpeg,
        "data:image/webp;base64" => ImageFormat::WebP,
        _ => return Err("The picture was not a supported image.".into()),
    };
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| "The picture could not be decoded.")?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|_| "The provider’s picture was invalid or too large.".into())
}

fn save(image: &image::DynamicImage, folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("Could not open the Downloads folder. {error}"))?;
    let mut file = tempfile::Builder::new()
        .prefix("Sid-")
        .suffix(".png")
        .tempfile_in(folder)
        .map_err(|error| format!("Could not create the picture. {error}"))?;
    image
        .write_to(file.as_file_mut(), ImageFormat::Png)
        .map_err(|error| format!("Could not save the picture. {error}"))?;
    let (_, path) = file
        .keep()
        .map_err(|error| format!("Could not keep the picture. {error}"))?;
    Ok(path)
}
