//! One request from the chat is carried out by the harness (`sid_harness::conduct`,
//! docs/agent-core.md H2.4.4): the window answers it through its host (`host.rs`), its browser
//! (`browser::tab_browser`) and its tools. What stays here is a question about something picked on a page,
//! which reads the person's settings.

use std::time::Instant;

use browser_core::{AnswerDepth, model_id};
use sid_harness::{conduct::run_folder, thread::Via};

#[cfg(test)]
pub(super) use sid_harness::conduct::Journey;
pub(super) use sid_harness::conduct::{Job, Lines, conduct, conduct_unattended, prepare_folder};

use super::{Chat, Picked, chat::Ending};
use crate::{agent_settings::AgentHub, locale::phrase};

/// Answers a question about something picked on a page, in one call and with no page opened,
/// and keeps it in the chat, as the reference runner does (`content.rs`). Words are answered by
/// the model that answers in words (the quick one, or the deep one when the person chose it), a
/// picture by the driving model, which reads pictures.
pub(super) fn ask_picked(
    hub: &AgentHub,
    chat: &Chat,
    picked: &Picked,
    prompt: &str,
    language: &str,
) -> Result<String, String> {
    let started = Instant::now();
    let provider = hub.provider()?;
    let settings = hub.settings();
    let words = match settings.depth {
        AnswerDepth::Deep => model_id(&settings.deep),
        AnswerDepth::Quick | AnswerDepth::Auto => model_id(&settings.quick),
    };
    let model = match words {
        Some(model) if picked.image.is_none() => model,
        _ => settings.driving_model(),
    };
    let (_, run) = run_folder(&hub.runs_folder(), prompt)?;
    let told = chat.render();
    chat.said(&run, Via::Chat, prompt);
    let (args, digest) = picked.record();
    chat.tool(&run, "page.selection", args, digest);
    let answer = picked
        .answer(&provider.model(model), prompt, &told.full, language)
        .map_err(|why| phrase("The answer could not be written: {}", &[&why]));
    chat.ended(
        &run,
        Ending {
            route: Some("content".into()),
            by: "content",
            status: if answer.is_ok() { "done" } else { "failed" },
            text: answer.clone().unwrap_or_else(|why| why),
            seconds: started.elapsed().as_secs_f64(),
            ..Ending::default()
        },
    );
    answer
}
