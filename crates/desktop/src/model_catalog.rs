use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub(crate) struct Model {
    id: String,
    name: String,
    #[serde(default)]
    architecture: Architecture,
    #[serde(default)]
    context_length: Option<u64>,
    #[serde(default)]
    pricing: Prices,
}

#[derive(Default, Deserialize, Serialize)]
struct Architecture {
    #[serde(default)]
    input_modalities: Vec<String>,
    #[serde(default)]
    output_modalities: Vec<String>,
}

#[derive(Default, Deserialize, Serialize)]
struct Prices {
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    completion: Option<String>,
}

#[derive(Deserialize)]
struct Catalog {
    data: Vec<Model>,
}

pub(crate) fn fetch() -> Result<Vec<Model>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let failure = |_| "Could not load OpenRouter’s model catalog.".to_owned();
    let mut response = agent
        .get("https://openrouter.ai/api/v1/models")
        .call()
        .map_err(failure)?;
    let data = response
        .body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| "The model catalog response could not be read.".to_owned())?;
    let mut models = serde_json::from_slice::<Catalog>(&data)
        .map_err(|_| "The model catalog response was invalid.".to_owned())?
        .data;
    models.retain(|model| !model.id.is_empty() && model.id.len() <= 150);
    models.sort_unstable_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    if models.is_empty() {
        return Err("OpenRouter returned an empty model catalog.".into());
    }
    Ok(models)
}
