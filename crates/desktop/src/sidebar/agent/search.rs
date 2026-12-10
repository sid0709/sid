//! The web search asked while the run gets ready (`sid_harness::lookup`), as the reference runner
//! asks it: through OpenRouter, on the run's own key, for a request the router lets it see. For a
//! fact it drafts the answer, which is shown at once as unconfirmed and checked on the page.

use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use sid_harness::{
    lookup::{self, Online},
    openrouter::OpenRouter,
    page::squeeze,
    ports::Hit,
    recipes,
};

use super::{DraftNote, Event, decisions::Decisions};

/// How long a run waits for the search before it starts, when what it found is needed to start.
pub(super) const SEARCH_WAIT: Duration = Duration::from_secs(8);
/// How long the first look waits for a draft that is still being written.
pub(super) const DRAFT_WAIT: Duration = Duration::from_secs(8);
/// The least time between two showings of the answer as it is written.
const STREAM_EVERY: Duration = Duration::from_millis(100);
/// The search engines a run may begin on, as how their addresses take a query.
const ENGINES: &[(&str, &str)] = &[
    ("google.", "/search"),
    ("bing.com", "/search"),
    ("duckduckgo.com", "/"),
    ("search.brave.com", "/search"),
];

/// Asks the search on a thread of its own, and shows the person the draft as it is written.
/// `writer` writes again an answer that leaves out some of what its lines say.
pub(super) fn start(
    sonar: OpenRouter,
    writer: OpenRouter,
    judge: Decisions,
    goal: String,
    drafts: bool,
    events: Sender<Event>,
) -> Receiver<Online> {
    let (sent, got) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("sid-web-search".into())
        .spawn(move || {
            let mut shown_at = None::<Instant>;
            let mut streamed = false;
            let mut show = |answer: &str| {
                if drafts && shown_at.is_none_or(|at| at.elapsed() >= STREAM_EVERY) {
                    shown_at = Some(Instant::now());
                    streamed = true;
                    let _ = events.send(Event::Draft(DraftNote::Writing(answer.into())));
                }
            };
            let online = match lookup::draft_online(&sonar, &goal, &mut show) {
                Ok(mut online) => {
                    if !drafts {
                        online.draft = None;
                    }
                    if let Some(draft) = online.draft.as_mut()
                        && !lookup::is_complete(Some(&judge), &goal, draft)
                    {
                        match lookup::write_answer(&writer, Some(&judge), &goal, draft) {
                            Ok(Some(answer)) => draft.answer = answer,
                            Ok(None) => eprintln!(
                                "Sid: the answer written for the person held a figure its lines do not; the search's answer stays."
                            ),
                            Err(error) => eprintln!("Sid: could not write the answer: {error}"),
                        }
                    }
                    online
                }
                Err(error) => {
                    eprintln!("Sid: the web search failed: {error}");
                    Online::default()
                }
            };
            let pages = online
                .hits
                .iter()
                .map(|hit| (hit.title.clone(), hit.url.clone()))
                .collect();
            let _ = events.send(Event::Note(searched(pages)));
            match &online.draft {
                Some(draft) => {
                    let _ = events.send(Event::Draft(DraftNote::Checking {
                        answer: draft.answer.clone(),
                        url: draft.url.clone(),
                        title: draft.title.clone(),
                    }));
                }
                // Shown as it was written, and not kept: taken back.
                None if streamed => {
                    let _ = events.send(Event::Draft(DraftNote::Withdrawn));
                }
                None => {}
            }
            let _ = sent.send(online);
        });
    if let Err(error) = spawned {
        eprintln!("Sid: could not search the web: {error}");
    }
    got
}

/// The search as the chat tells it, with the first pages it found.
fn searched(pages: Vec<(String, String)>) -> super::Note {
    let text = if pages.is_empty() {
        crate::locale::t("Searched the web: nothing found").into()
    } else {
        crate::locale::phrase("Searched the web: {} pages", &[&pages.len()])
    };
    let detail = pages
        .iter()
        .take(3)
        .map(|(title, url)| match title.trim() {
            "" => format!("• {url}"),
            title => format!("• {title}: {url}"),
        })
        .collect::<Vec<_>>()
        .join("\n");
    super::Note { text, detail }
}

/// One page the search found, as the model is told of it: the text the search took from the page, whole (a line kept the first 300
/// characters of it, which left out what the search had found there).
pub(super) fn result_line(hit: &Hit) -> String {
    let words = squeeze(&hit.text);
    let title = match hit.title.trim() {
        "" => "(no title)",
        title => title,
    };
    format!("{title} ({}): {words}", hit.url.trim())
}

/// The page a fact's run starts on when it was given only a site's home, or nothing: the first
/// page the search found on that site, or, with no site, the first page it found.
pub(super) fn search_start(start: Option<&str>, hits: &[Hit]) -> Option<String> {
    if start.is_some_and(|url| !is_home(url)) {
        return None;
    }
    let site = start.map(recipes::site_of).unwrap_or_default();
    let found = if site.is_empty() {
        hits.first()
    } else {
        hits.iter().find(|hit| recipes::site_of(&hit.url) == site)
    };
    found.map(|hit| hit.url.clone())
}

/// Whether the run may go to a page the web search found: a run begun on no page, or on a search
/// engine, may go anywhere; one begun on a site stays on it.
pub(super) fn on_task_site(start: Option<&str>, url: &str) -> bool {
    let Some(start) = start else { return true };
    if is_engine(start) {
        return true;
    }
    let site = recipes::site_of(start);
    site.is_empty() || site == recipes::site_of(url)
}

/// Whether an address is a site's home: no path, or only a language (`/en`, `/en-us`).
pub(super) fn is_home(url: &str) -> bool {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let path = rest.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<&str> = path
        .split('/')
        .skip(1)
        .filter(|part| !part.is_empty())
        .collect();
    match parts.as_slice() {
        [] => true,
        [one] => {
            let chars: Vec<char> = one.chars().collect();
            chars.len() == 2 && chars.iter().all(char::is_ascii_alphabetic)
                || chars.len() == 5
                    && matches!(chars[2], '-' | '_')
                    && chars
                        .iter()
                        .enumerate()
                        .all(|(at, c)| at == 2 || c.is_ascii_alphabetic())
        }
        _ => false,
    }
}

/// Whether an address is a search engine's home or a page of its results.
fn is_engine(url: &str) -> bool {
    let Some((_, rest)) = url.trim().split_once("://") else {
        return false;
    };
    let (host, path) = match rest.find(['/', '?', '#']) {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    let host = host.to_ascii_lowercase();
    let name = host.strip_prefix("www.").unwrap_or(&host);
    let route = path.split(['?', '#']).next().unwrap_or("");
    ENGINES.iter().any(|(engine, results)| {
        let matches = if engine.ends_with('.') {
            name.starts_with(engine)
        } else {
            name == *engine
        };
        matches && (route.is_empty() || route == "/" || route == *results)
    })
}

/// Whether two addresses are the same page: scheme and host without case, a trailing slash and the
/// fragment aside.
pub(super) fn same_page(a: &str, b: &str) -> bool {
    fn key(url: &str) -> String {
        let url = url.trim().split('#').next().unwrap_or("");
        let Some((scheme, rest)) = url.split_once("://") else {
            return url.to_owned();
        };
        let (authority, tail) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        let (path, query) = match tail.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (tail, None),
        };
        let mut key = format!(
            "{}://{}{}",
            scheme.to_ascii_lowercase(),
            authority.to_ascii_lowercase(),
            path.strip_suffix('/').unwrap_or(path)
        );
        if let Some(query) = query {
            key.push('?');
            key.push_str(query);
        }
        key
    }
    let (a, b) = (key(a), key(b));
    !a.is_empty() && a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(url: &str) -> Hit {
        Hit {
            title: "t".into(),
            url: url.into(),
            text: "  some\n words ".into(),
            date: String::new(),
        }
    }

    #[test]
    fn a_fact_starts_on_the_first_page_found_on_its_site() {
        let hits = [
            hit("https://reviews.example/library"),
            hit("https://www.library.example/en-gb/visit/hours.html"),
        ];
        assert_eq!(
            search_start(Some("https://www.library.example/en"), &hits).as_deref(),
            Some("https://www.library.example/en-gb/visit/hours.html")
        );
        assert_eq!(
            search_start(None, &hits).as_deref(),
            Some("https://reviews.example/library")
        );
        assert_eq!(search_start(Some("https://other.example/a/b"), &hits), None);
        assert_eq!(
            result_line(&hits[0]),
            "t (https://reviews.example/library): some words"
        );
    }

    #[test]
    fn what_the_search_found_in_a_page_is_told_whole() {
        let long = hit("https://a.example/page");
        let words = "price 1299 ".repeat(400);
        let long = Hit {
            text: format!("  {words}\n\n end "),
            ..long
        };
        let told = result_line(&long);
        assert!(
            told.starts_with("t (https://a.example/page): price 1299"),
            "{told}"
        );
        assert!(
            told.ends_with("price 1299 end"),
            "{}",
            &told[told.len() - 40..]
        );
        assert!(told.chars().count() > 4000);
    }

    #[test]
    fn homes_sites_and_pages_are_told_apart() {
        assert!(is_home("https://example.com") && is_home("https://example.com/en-us/"));
        assert!(!is_home("https://example.com/shop"));
        assert!(on_task_site(None, "https://a.example/x"));
        assert!(on_task_site(
            Some("https://www.google.com/search?q=a"),
            "https://a.example/x"
        ));
        assert!(on_task_site(
            Some("https://shop.example.com/"),
            "https://www.example.com/p"
        ));
        assert!(!on_task_site(
            Some("https://example.com/"),
            "https://other.org/p"
        ));
        assert!(same_page(
            "HTTPS://Example.com/a/#top",
            "https://example.com/a"
        ));
        assert!(!same_page(
            "https://example.com/a?x=1",
            "https://example.com/a"
        ));
    }
}
