//! A picture the person asks for ("draw a cat"): the harness draws it and keeps it as a file
//! (`sid_harness::mission::picture`, docs/agent-core.md H2.3). What stays here is the app's: who
//! draws on the person's settings, and the picture as the chat shows it.

use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use gpui::RenderImage;
use image::{ImageReader, Limits};
use sid_harness::mission::picture::{self, Drawer};

use crate::agent_settings::{KeyProvider, ProviderConfig};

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

/// Draws the picture on the person's settings, and makes it ready for the chat.
pub(super) fn draw(
    provider: &ProviderConfig,
    model: &str,
    request: &str,
    folder: &Path,
    cancelled: &AtomicBool,
) -> Result<Drawing, String> {
    let provider = drawing_provider(provider)?;
    let drawer = Drawer {
        endpoint: provider.endpoint().to_owned(),
        openai: provider.provider == KeyProvider::OpenAi,
        bearer: provider.bearer(),
    };
    let drawn = picture::draw(&drawer, model, request, folder, cancelled)?;
    let picture = shown(&drawn.bytes).map(|image| Picture {
        image,
        path: drawn.path,
    });
    Ok(Drawing {
        answer: drawn.answer,
        picture,
    })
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
}
