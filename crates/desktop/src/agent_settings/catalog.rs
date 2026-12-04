//! Every model OpenRouter offers, from its public list (no key needed). The last list fetched is
//! kept on disk, so the picker works offline and opens with it while a fresh one loads.

use std::{fs, io::Write as _, path::Path, sync::Arc, time::Duration};

use serde::Serialize;
use serde_json::Value;

const LIST: &str = "https://openrouter.ai/api/v1/models";
const UNREADABLE: &str = "OpenRouter's model list could not be read";

/// One model as the list describes it, in the words the picker shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CatalogModel {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub context: String,
    pub max_output: String,
    pub reasoning: String,
    pub tools: bool,
    pub json: bool,
    /// Each price as its label and its text.
    pub prices: Vec<(&'static str, String)>,
    /// Dearer prices above a prompt length, as "Above 272K prompt tokens" and its prices.
    pub tiers: Vec<(String, Vec<(&'static str, String)>)>,
    /// Input and output per million tokens, for one line.
    pub short_price: String,
}

impl CatalogModel {
    pub(crate) fn sees_images(&self) -> bool {
        self.inputs.iter().any(|input| input == "image")
    }

    /// Whether the id or the name holds every one of the words, which are in lower case.
    pub(crate) fn matches(&self, words: &[&str]) -> bool {
        let text = format!("{} {}", self.id, self.name).to_lowercase();
        words.iter().all(|word| text.contains(word))
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Tokens,
    Each(&'static str),
}

/// The price fields OpenRouter sends, in the order shown, with how each is counted.
const PRICES: [(&str, &str, Unit); 13] = [
    ("prompt", "Input", Unit::Tokens),
    ("completion", "Output", Unit::Tokens),
    ("internal_reasoning", "Reasoning", Unit::Tokens),
    ("input_cache_read", "Cache read", Unit::Tokens),
    ("input_cache_write", "Cache write", Unit::Tokens),
    ("input_cache_write_1h", "Cache write (1 h)", Unit::Tokens),
    ("audio", "Audio input", Unit::Tokens),
    ("input_audio_cache", "Audio cache", Unit::Tokens),
    ("audio_output", "Audio output", Unit::Tokens),
    ("image", "Image input", Unit::Each("image")),
    ("image_output", "Image output", Unit::Tokens),
    ("web_search", "Web search", Unit::Each("search")),
    ("request", "Request", Unit::Each("request")),
];

#[derive(Default)]
pub(super) struct Catalog {
    pub models: Arc<Vec<CatalogModel>>,
    pub loading: bool,
    pub failure: Option<String>,
    pub fetched: bool,
    /// Counts the lists taken, so that a page fetches the list again only when it changed.
    pub version: u64,
}

impl Catalog {
    pub(super) fn read(cache: &Path) -> Self {
        let models = fs::read(cache).ok().and_then(|data| parse(&data));
        Self {
            version: u64::from(models.is_some()),
            models: Arc::new(models.unwrap_or_default()),
            ..Self::default()
        }
    }
}

/// Fetches the list, and keeps what was read in `cache`.
pub(super) fn fetch(cache: &Path) -> Result<Vec<CatalogModel>, String> {
    let http: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = http.get(LIST).call().map_err(|error| error.to_string())?;
    if response.status() != 200 {
        return Err(format!(
            "OpenRouter answered {}",
            response.status().as_u16()
        ));
    }
    let data = response
        .body_mut()
        .with_config()
        .limit(16 * 1024 * 1024)
        .read_to_vec()
        .map_err(|error| error.to_string())?;
    let models = parse(&data)
        .filter(|models| !models.is_empty())
        .ok_or(UNREADABLE)?;
    if let Err(error) = store(cache, &data) {
        eprintln!("Sid: could not keep the model list: {error}");
    }
    Ok(models)
}

fn store(cache: &Path, data: &[u8]) -> std::io::Result<()> {
    let folder = cache.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(data)?;
    file.persist(cache)?;
    Ok(())
}

fn parse(data: &[u8]) -> Option<Vec<CatalogModel>> {
    let root: Value = serde_json::from_slice(data).ok()?;
    let mut models: Vec<_> = root["data"].as_array()?.iter().filter_map(model).collect();
    models.sort_by_cached_key(|model| model.name.to_lowercase());
    Some(models)
}

fn model(value: &Value) -> Option<CatalogModel> {
    let id = value["id"].as_str()?.to_owned();
    let strings = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect()
    };
    let architecture = &value["architecture"];
    let top = &value["top_provider"];
    let context = value["context_length"]
        .as_u64()
        .or_else(|| top["context_length"].as_u64())
        .unwrap_or(0);
    let max_output = top["max_completion_tokens"].as_u64().unwrap_or(0);
    let size = |count: u64| match count {
        0 => "unknown".to_owned(),
        count => format!("{} tokens", tokens(count)),
    };
    let pricing = &value["pricing"];
    let prices = price_list(pricing, true);
    let tiers = pricing["overrides"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tier| {
            let from = tier["min_prompt_tokens"].as_u64()?;
            Some((
                format!("Above {} prompt tokens", tokens(from)),
                price_list(tier, false),
            ))
        })
        .collect();
    let parameters = strings(&value["supported_parameters"]);
    let has = |name: &str| parameters.iter().any(|parameter| parameter == name);
    let efforts = strings(&value["reasoning"]["supported_efforts"]);
    let reasoning = if !efforts.is_empty() {
        efforts.join(", ")
    } else if has("reasoning") {
        "yes".into()
    } else {
        "no".into()
    };
    let short = |label: &str| {
        prices
            .iter()
            .find(|(name, _)| *name == label)
            .map_or("?", |(_, text)| text.as_str())
    };
    let short_price = format!("{} in · {} out", short("Input"), short("Output"));
    Some(CatalogModel {
        name: value["name"].as_str().unwrap_or(&id).to_owned(),
        summary: value["description"].as_str().unwrap_or_default().to_owned(),
        inputs: strings(&architecture["input_modalities"]),
        outputs: strings(&architecture["output_modalities"]),
        context: size(context),
        max_output: size(max_output),
        reasoning,
        tools: has("tools"),
        json: has("structured_outputs") || has("response_format"),
        short_price,
        prices,
        tiers,
        id,
    })
}

/// The prices present in one pricing object. Input and output are always shown, as "free" when
/// zero; the rest only when they cost something.
fn price_list(pricing: &Value, keep_zero: bool) -> Vec<(&'static str, String)> {
    PRICES
        .iter()
        .filter_map(|&(key, label, unit)| {
            let value: f64 = pricing[key].as_str()?.trim().parse().ok()?;
            let always = keep_zero && (key == "prompt" || key == "completion");
            let text = if value == 0.0 && !always {
                return None;
            } else if value < 0.0 {
                "varies".to_owned()
            } else if value == 0.0 {
                "free".to_owned()
            } else {
                match unit {
                    Unit::Tokens => format!("{} / 1M", dollars(value * 1_000_000.0)),
                    Unit::Each(what) => format!("{} / {what}", dollars(value)),
                }
            };
            Some((label, text))
        })
        .collect()
}

fn dollars(value: f64) -> String {
    if value >= 100.0 {
        return format!("${value:.0}");
    }
    // Cents as cents ("$0.10"), and a price between cents ("$0.125") whole.
    if value >= 0.01 && (value * 100.0 - (value * 100.0).round()).abs() < 1e-9 {
        return format!("${value:.2}");
    }
    format!("${}", general(value, 4))
}

fn tokens(count: u64) -> String {
    if count >= 1_000_000 {
        return format!("{}M", general((count as f64 / 10_000.0).round() / 100.0, 6));
    }
    if count >= 1_000 {
        return format!("{}K", count / 1_000);
    }
    count.to_string()
}

/// A number as C's `%g` writes it, to `precision` significant digits.
fn general(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let scientific = format!("{value:.*e}", precision - 1);
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let trim = |digits: &str| {
        if digits.contains('.') {
            digits
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        } else {
            digits.to_owned()
        }
    };
    if exponent < -4 || exponent >= precision as i32 {
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", trim(mantissa), exponent.abs());
    }
    let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
    trim(&format!("{value:.decimals$}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_and_sizes_read_as_the_picker_shows_them() {
        assert_eq!(dollars(150.0), "$150");
        assert_eq!(dollars(0.1), "$0.10");
        assert_eq!(dollars(3.0), "$3.00");
        assert_eq!(dollars(0.125), "$0.125");
        assert_eq!(dollars(0.000012), "$1.2e-05");
        assert_eq!(dollars(0.001234567), "$0.001235");
        assert_eq!(tokens(999), "999");
        assert_eq!(tokens(272_000), "272K");
        assert_eq!(tokens(1_048_576), "1.05M");
        assert_eq!(tokens(2_000_000), "2M");
    }

    #[test]
    fn a_listed_model_is_described() {
        let data = br#"{"data":[
            {"id":"b/second","name":"zeta"},
            {"id":"a/first","name":"Alpha","description":"d","context_length":200000,
             "architecture":{"input_modalities":["text","image"],"output_modalities":["text"]},
             "top_provider":{"max_completion_tokens":64000},
             "pricing":{"prompt":"0.000001","completion":"0","image":"0","web_search":"0.01",
                "request":"-1","overrides":[{"min_prompt_tokens":272000,"prompt":"0.000002"}]},
             "supported_parameters":["tools","response_format","reasoning"]}]}"#;
        let models = parse(data).unwrap();
        assert_eq!(models.len(), 2);
        let first = &models[0];
        assert_eq!(first.id, "a/first");
        assert_eq!(first.context, "200K tokens");
        assert_eq!(first.max_output, "64K tokens");
        assert_eq!(first.reasoning, "yes");
        assert!(first.tools && first.json);
        assert_eq!(
            first.prices,
            [
                ("Input", "$1.00 / 1M".to_owned()),
                ("Output", "free".to_owned()),
                ("Web search", "$0.01 / search".to_owned()),
                ("Request", "varies".to_owned()),
            ]
        );
        assert_eq!(
            first.tiers,
            [(
                "Above 272K prompt tokens".to_owned(),
                vec![("Input", "$2.00 / 1M".to_owned())]
            )]
        );
        assert_eq!(first.short_price, "$1.00 / 1M in · free out");
        assert_eq!(models[1].context, "unknown");
        assert_eq!(models[1].short_price, "? in · ? out");
    }
}
