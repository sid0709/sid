use std::time::Duration;

use serde_json::Value;
use ureq::Agent;

pub(super) fn agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .build()
        .into()
}

pub(super) fn get_json(url: &str, access_token: &str) -> Result<Value, String> {
    let mut response = agent()
        .get(url)
        .header("Authorization", &format!("Bearer {access_token}"))
        .header("Accept", "application/json")
        .call()
        .map_err(network)?;
    json_body(&mut response, 2 * 1024 * 1024)
}

pub(super) fn post_form(url: &str, fields: &[(&str, &str)]) -> Result<Value, String> {
    let body = zeroize::Zeroizing::new(
        url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(fields)
            .finish(),
    );
    let mut response = agent()
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .send(body.as_bytes())
        .map_err(network)?;
    if response.status().as_u16() == 204 {
        return Ok(Value::Null);
    }
    json_body(&mut response, 512 * 1024)
}

pub(super) fn network(error: ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(code) => format!("The service returned HTTP {code}."),
        _ => "Could not complete the request to the service.".into(),
    }
}

pub(super) fn json_body(
    response: &mut ureq::http::Response<ureq::Body>,
    limit: u64,
) -> Result<Value, String> {
    let body = response.body_mut().with_config().limit(limit).reader();
    serde_json::from_reader(body)
        .map_err(|_| "The service returned an invalid JSON response.".into())
}
