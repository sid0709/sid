use std::time::Duration;

use zeroize::Zeroizing;

use super::Provider;

pub(super) fn verify(provider: Provider, key: &str) -> Result<(), String> {
    let endpoint = match provider {
        Provider::OpenRouter => "https://openrouter.ai/api/v1/key",
        Provider::OpenAi => "https://api.openai.com/v1/models",
    };
    let http: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into();
    let authorization = Zeroizing::new(format!("Bearer {key}"));
    let name = provider.name();
    match http
        .get(endpoint)
        .header("Authorization", authorization.as_str())
        .call()
    {
        Ok(response) if response.status().is_success() => Ok(()),
        Err(ureq::Error::StatusCode(401 | 403)) => Err(format!("{name} rejected this API key.")),
        _ => Err(format!(
            "Could not check the API key with {name}. Try again."
        )),
    }
}
