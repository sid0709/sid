use std::time::Duration;

use serde_json::Value;

pub(super) type Batch = Vec<(u32, String)>;

/// How long one batch may take, through a proxy too.
pub(super) const LIMIT: Duration = Duration::from_secs(20);

/// Sends a batch of the page's text to Google Translate with `agent`, which takes the
/// window's route: `proxied` says it goes through the profile's proxy.
pub(super) fn translate(
    agent: &ureq::Agent,
    proxied: bool,
    target: &str,
    batch: Batch,
) -> Result<Batch, String> {
    let url = format!(
        "https://translate.googleapis.com/translate_a/t?client=gtx&sl=auto&tl={target}&format=text"
    );
    let mut body = url::form_urlencoded::Serializer::new(String::new());
    for (_, text) in &batch {
        body.append_pair("q", text);
    }
    let request_failed = |error: ureq::Error| match error {
        ureq::Error::StatusCode(status) => format!("Google Translate returned HTTP {status}."),
        _ if proxied => "Could not reach Google Translate through the profile’s proxy.".to_owned(),
        _ => "Could not reach Google Translate.".to_owned(),
    };
    let mut response = agent
        .post(&url)
        .header(
            "Content-Type",
            "application/x-www-form-urlencoded;charset=utf-8",
        )
        .send(body.finish())
        .map_err(request_failed)?;
    let data = response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_vec()
        .map_err(request_failed)?;
    let parsed: Value = serde_json::from_slice(&data).map_err(|_| invalid_response())?;
    let translated = if batch.len() == 1 {
        vec![
            piece(&parsed)
                .or_else(|| piece(parsed.as_array()?.first()?))
                .ok_or_else(invalid_response)?,
        ]
    } else {
        parsed
            .as_array()
            .ok_or_else(invalid_response)?
            .iter()
            .map(|value| piece(value).ok_or_else(invalid_response))
            .collect::<Result<_, _>>()?
    };
    if batch.len() != translated.len() {
        return Err(invalid_response());
    }
    Ok(batch
        .into_iter()
        .zip(translated)
        .map(|((id, _), text)| (id, text.to_owned()))
        .collect())
}

fn piece(value: &Value) -> Option<&str> {
    value
        .as_str()
        .or_else(|| value.as_array()?.first()?.as_str())
}

fn invalid_response() -> String {
    "Google Translate returned an incomplete response.".to_owned()
}
