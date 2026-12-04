/// Parameters that only record where a link was copied from. Names starting with `utm_` are
/// removed as well.
const TRACKING_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "mc_cid",
    "mc_eid",
    "igshid",
    "igsh",
    "yclid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "vero_id",
    "oly_anon_id",
    "oly_enc_id",
    "ref_src",
    "ref_url",
    "twclid",
    "si",
    "spm",
    "s_kwcid",
    "ttclid",
    "li_fat_id",
];

/// The link without tracking parameters. Anything that is not an http or https link, or has
/// no tracking parameters to remove, comes back exactly as given.
pub fn clean_link(address: &str) -> String {
    let Ok(mut url) = url::Url::parse(address) else {
        return address.to_owned();
    };
    if !matches!(url.scheme(), "http" | "https") {
        return address.to_owned();
    }
    let Some(query) = url.query().and_then(strip_tracking) else {
        return address.to_owned();
    };
    url.set_query((!query.is_empty()).then_some(query.as_str()));
    url.to_string()
}

/// The query without its tracking parameters, or `None` when there are none to remove.
fn strip_tracking(query: &str) -> Option<String> {
    let pairs: Vec<&str> = query.split('&').filter(|pair| !pair.is_empty()).collect();
    if !pairs.iter().any(|pair| is_tracking(pair)) {
        return None;
    }
    let kept: Vec<&str> = pairs
        .into_iter()
        .filter(|pair| !is_tracking(pair))
        .collect();
    Some(kept.join("&"))
}

/// Compares the decoded name, so an encoded `utm%5Fsource` is caught too.
fn is_tracking(pair: &str) -> bool {
    url::form_urlencoded::parse(pair.as_bytes())
        .next()
        .is_some_and(|(name, _)| {
            let name = name.to_ascii_lowercase();
            name.starts_with("utm_") || TRACKING_PARAMS.contains(&name.as_str())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_tracking_parameters_and_keeps_the_rest_in_order() {
        assert_eq!(
            clean_link("https://example.com/a?utm_source=x&id=5#top"),
            "https://example.com/a?id=5#top"
        );
        assert_eq!(
            clean_link("https://example.com/?gclid=1&q=rust+lang"),
            "https://example.com/?q=rust+lang"
        );
        assert_eq!(
            clean_link("https://example.com/?b=2&fbclid=x&a=1"),
            "https://example.com/?b=2&a=1"
        );
    }

    #[test]
    fn drops_the_query_when_nothing_remains() {
        assert_eq!(
            clean_link("https://example.com/a?utm_source=x"),
            "https://example.com/a"
        );
        assert_eq!(
            clean_link("https://example.com/a?utm_source=x&"),
            "https://example.com/a"
        );
    }

    #[test]
    fn matches_names_case_insensitively_and_by_utm_prefix() {
        assert_eq!(
            clean_link("https://example.com/?UTM_Medium=email&FBCLID=1&page=2"),
            "https://example.com/?page=2"
        );
        assert_eq!(
            clean_link("https://example.com/?utm_anything_new=1"),
            "https://example.com/"
        );
        assert_eq!(
            clean_link("https://youtu.be/abc?si=tracker"),
            "https://youtu.be/abc"
        );
    }

    #[test]
    fn returns_the_input_unchanged_when_there_is_nothing_to_remove() {
        for address in [
            "https://example.com/a?id=5",
            "https://example.com/a?",
            "ftp://example.com/?utm_source=x",
            "sid://settings",
            "not a url",
        ] {
            assert_eq!(clean_link(address), address);
        }
    }
}
