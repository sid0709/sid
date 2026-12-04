use std::{net::IpAddr, time::Duration};

use browser_core::InactiveSearch;
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use ureq::{
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};

pub(super) fn fetch(entry: &InactiveSearch) -> Result<(String, String), &'static str> {
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(6)))
        .max_redirects(0)
        .build();
    let agent = ureq::Agent::with_parts(config, DefaultConnector::default(), PublicResolver);
    let mut response = agent
        .get(&entry.description)
        .call()
        .map_err(|_| "Could not download the site’s search description.")?;
    let xml = response
        .body_mut()
        .with_config()
        .limit(128 * 1024)
        .read_to_string()
        .map_err(|_| "The site’s search description could not be read.")?;
    let (name, template) =
        parse(&xml).ok_or("The site’s description has no supported search address.")?;
    Ok((name.unwrap_or_else(|| entry.name.clone()), template))
}

fn parse(xml: &str) -> Option<(Option<String>, String)> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut name = None;
    let mut open: Option<Option<String>> = None;
    let mut result = None;
    loop {
        match reader.read_event().ok()? {
            Event::Start(element) if element.local_name().as_ref() == b"ShortName" => {
                let value = reader.read_text(element.name()).ok()?;
                name = quick_xml::escape::unescape(&value)
                    .ok()
                    .filter(|value| !value.is_empty() && value.len() <= 80)
                    .map(|value| value.into_owned());
            }
            Event::Start(element) if element.local_name().as_ref() == b"Url" => {
                open = Some(url_template(&reader, &element));
            }
            Event::Empty(element) if element.local_name().as_ref() == b"Url" => {
                result = result.or_else(|| usable(url_template(&reader, &element)));
            }
            Event::Empty(element) if element.local_name().as_ref() == b"Param" => {
                if let Some(Some(template)) = &mut open {
                    append_parameter(template, &reader, &element);
                }
            }
            Event::End(element) if element.local_name().as_ref() == b"Url" => {
                result = result.or_else(|| usable(open.take().flatten()));
                open = None;
            }
            Event::DocType(_) => return None,
            Event::Eof => return Some((name, result?)),
            _ => {}
        }
    }
}

fn url_template(reader: &Reader<&[u8]>, element: &BytesStart<'_>) -> Option<String> {
    let kind = attribute(reader, element, b"type");
    let method = attribute(reader, element, b"method");
    if kind.is_some_and(|kind| kind != "text/html")
        || method.is_some_and(|method| !method.eq_ignore_ascii_case("get"))
    {
        return None;
    }
    attribute(reader, element, b"template")
}

fn append_parameter(template: &mut String, reader: &Reader<&[u8]>, element: &BytesStart<'_>) {
    let (Some(name), Some(value)) = (
        attribute(reader, element, b"name"),
        attribute(reader, element, b"value"),
    ) else {
        return;
    };
    if template.len() > 1000 || template.contains('#') {
        return;
    }
    let encoded = url::form_urlencoded::Serializer::new(String::new())
        .append_pair(&name, &value)
        .finish();
    template.push(if template.contains('?') { '&' } else { '?' });
    template.push_str(&encoded.replace("%7BsearchTerms%7D", "{searchTerms}"));
}

fn usable(template: Option<String>) -> Option<String> {
    let template = template?
        .replace("{searchTerms}", "%s")
        .replace("{inputEncoding}", "UTF-8")
        .replace("{outputEncoding}", "UTF-8")
        .replace("{language}", "*");
    if template.contains(['{', '}']) || !template.starts_with("https://") {
        return None;
    }
    browser_core::SiteSearch::new("Search", "site", &template).map(|entry| entry.template)
}

fn attribute(reader: &Reader<&[u8]>, element: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    let item = element.try_get_attribute(key).ok()??;
    Some(
        item.decode_and_unescape_value(reader.decoder())
            .ok()?
            .into_owned(),
    )
}

#[derive(Debug)]
struct PublicResolver;

impl Resolver for PublicResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut allowed = self.empty();
        for &address in &DefaultResolver::default().resolve(uri, config, timeout)? {
            let public = match address.ip() {
                IpAddr::V4(ip) => {
                    let [a, b, ..] = ip.octets();
                    !ip.is_private()
                        && !ip.is_loopback()
                        && !ip.is_link_local()
                        && a != 0
                        && a < 224
                        && (a != 100 || !(64..128).contains(&b))
                }
                IpAddr::V6(ip) => {
                    matches!(ip.segments(), [first, second, ..] if (0x2000..0x4000).contains(&first)
                        && first != 0x2002 && (first, second) != (0x2001, 0))
                }
            };
            if public {
                allowed.push(address);
            }
        }
        if allowed.is_empty() {
            Err(ureq::Error::HostNotFound)
        } else {
            Ok(allowed)
        }
    }
}
