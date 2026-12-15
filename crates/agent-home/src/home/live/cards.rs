//! Full Agent's cards of the questions that offer answers: one in the chat for each, and the prompt as the field for the
//! person's own words for the card they chose it for.

use gpui::{Context, Window};

use super::super::AgentHome;
use crate::model::*;

impl AgentHome {
    /// A question that offers answers, as a card of them.
    pub(super) fn live_card(
        &mut self,
        prompt: String,
        why: String,
        cards: Vec<crate::CardChoice>,
    ) -> usize {
        let id = self.fresh_id();
        self.messages.push(ChatMessage {
            id,
            born_ms: self.now_ms(),
            kind: ChatKind::Question {
                num: "",
                prompt,
                choices: cards
                    .iter()
                    .map(|choice| choice.label.to_string())
                    .collect(),
                active: true,
                selected: None,
                why,
                cards,
            },
        });
        id
    }

    /// The person answers a card in their own words: the prompt takes them, for that card.
    pub(crate) fn answer_in_own_words(
        &mut self,
        message: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(mission) = self.live.as_mut().and_then(|live| live.active.as_mut())
            && mission.questions.iter().any(|(id, _)| *id == message)
        {
            mission.answering = Some(message);
        }
        self.focus_prompt(window, cx);
    }

    /// The card whose answer the person types in the prompt now.
    pub(crate) fn answering_card(&self) -> Option<usize> {
        let mission = self.live.as_ref()?.active.as_ref()?;
        mission
            .answering
            .filter(|card| mission.questions.iter().any(|(id, _)| id == card))
    }
}
