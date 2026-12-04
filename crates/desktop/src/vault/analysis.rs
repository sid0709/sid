//! The model that writes the memos: the app's default model, whatever the person drives the page
//! with, so that what a file costs to describe does not follow the model picked for hard tasks.
//! What OpenRouter's list says of it decides whether it is sent pictures, and what it costs.

use browser_core::DEFAULT_AGENT_MODEL;
use memory_vault::{Analysis, AnalysisModel, analyze::input_price};
use sid_harness::ports::Model;

use crate::agent_settings::{AgentHub, CatalogModel};

const UNLISTED: &str = "a price the model list does not show";

pub(super) struct DefaultModel(pub(super) Option<AgentHub>);

impl Analysis for DefaultModel {
    fn model(&self) -> AnalysisModel {
        let list = self.0.as_ref().map(|hub| hub.catalog().models);
        let listed = list
            .as_deref()
            .and_then(|models| models.iter().find(|model| model.id == DEFAULT_AGENT_MODEL));
        described(DEFAULT_AGENT_MODEL, listed)
    }

    fn client(&self, model: &AnalysisModel) -> Result<Box<dyn Model + Send + Sync>, String> {
        let hub = self
            .0
            .as_ref()
            .ok_or("The app's model settings could not be opened.")?;
        Ok(Box::new(hub.provider()?.model(&model.id)))
    }
}

/// What the vault needs to know of a model, from what the model list says of it.
fn described(id: &str, listed: Option<&CatalogModel>) -> AnalysisModel {
    let input = listed.and_then(|model| {
        model
            .prices
            .iter()
            .find(|(label, _)| *label == "Input")
            .and_then(|(_, text)| input_price(text))
    });
    AnalysisModel {
        id: id.to_owned(),
        reads_images: listed.is_some_and(|model| model.inputs.iter().any(|kind| kind == "image")),
        input_dollars_per_million: input,
        price_text: listed
            .map(|model| model.short_price.clone())
            .filter(|price| !price.is_empty())
            .unwrap_or_else(|| UNLISTED.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_says_what_the_model_reads_and_costs() {
        let unlisted = described("a/model", None);
        assert!(!unlisted.reads_images);
        assert_eq!(unlisted.input_dollars_per_million, None);
        assert_eq!(unlisted.price_text, UNLISTED);
        let listed = CatalogModel {
            id: "a/model".into(),
            name: "A model".into(),
            summary: String::new(),
            inputs: vec!["text".into(), "image".into()],
            outputs: vec!["text".into()],
            context: String::new(),
            max_output: String::new(),
            reasoning: String::new(),
            tools: true,
            json: true,
            prices: vec![
                ("Input", "$0.30 / 1M".into()),
                ("Output", "$1.20 / 1M".into()),
            ],
            tiers: Vec::new(),
            short_price: "$0.30 / 1M in · $1.20 / 1M out".into(),
        };
        let model = described("a/model", Some(&listed));
        assert!(model.reads_images);
        assert_eq!(model.input_dollars_per_million, Some(0.3));
        assert_eq!(model.price_text, "$0.30 / 1M in · $1.20 / 1M out");
    }
}
