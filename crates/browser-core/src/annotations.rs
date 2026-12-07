//! Highlights and notes on web pages, kept in the profile and found again on the page by the
//! text they cover. An annotation is a W3C-style text-quote selector: the exact text, and some of
//! the text before and after it. The page script reads the text of the page in a fixed way and
//! the matching happens here, on that text, in UTF-16 units: the units the script counts in, so an
//! offset found here is an offset in the page. The text is found as it was written; when the page
//! has changed since, a bounded fuzzy search finds the nearest text that is still close.

use serde::{Deserialize, Serialize};
use url::Url;

/// Annotations on one page, and on all pages.
pub const MAX_PER_PAGE: usize = 200;
pub const MAX_PAGES: usize = 2_000;
/// The text kept before and after a highlight, in UTF-16 units.
pub const CONTEXT: usize = 32;
/// The longest a highlight and a note may be, in characters.
pub const LONGEST_EXACT: usize = 2_000;
pub const LONGEST_NOTE: usize = 4_000;
const LONGEST_TITLE: usize = 400;

/// The shortest and longest highlight the fuzzy search looks for, in UTF-16 units.
const FUZZY_SHORTEST: usize = 12;
const FUZZY_LONGEST: usize = 500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HighlightColor {
    #[default]
    Yellow,
    Green,
    Blue,
    Pink,
}

impl HighlightColor {
    /// Each colour: its value in a form and its name.
    pub const OPTIONS: [(Self, &'static str, &'static str); 4] = [
        (Self::Yellow, "yellow", "Yellow"),
        (Self::Green, "green", "Green"),
        (Self::Blue, "blue", "Blue"),
        (Self::Pink, "pink", "Pink"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .into_iter()
            .find(|(color, _, _)| *color == self)
            .map_or("yellow", |(_, key, _)| key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .into_iter()
            .find(|(_, word, _)| *word == key)
            .map(|(color, _, _)| color)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotation {
    /// Unique among all the annotations of the profile.
    pub id: u64,
    /// The text that was highlighted, as the page script reads the page.
    pub exact: String,
    /// The text just before it and just after it, to tell it from the same words elsewhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub suffix: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default)]
    pub color: HighlightColor,
    /// When it was made, in seconds since 1970.
    #[serde(default)]
    pub created_at: u64,
}

/// What was annotated on one page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageAnnotations {
    /// The page's address without its fragment (`page_key`).
    pub url: String,
    /// Its title when the first annotation was made.
    pub title: String,
    pub items: Vec<Annotation>,
}

/// Every page's annotations, in the profile. Never kept for a private window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Annotations {
    pub pages: Vec<PageAnnotations>,
    next_id: u64,
}

/// A page's address as its annotations are kept under it: the web address without its fragment;
/// none for anything that is not a web page.
pub fn page_key(address: &str) -> Option<String> {
    let mut url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return None;
    }
    url.set_fragment(None);
    Some(url.into())
}

fn clipped(text: &str, longest: usize) -> String {
    text.trim().chars().take(longest).collect()
}

/// The text kept as a quote: a run of white space is one space, as the page script reads it.
fn quote(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Annotations {
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    /// The annotations of a page, in the order they were made.
    pub fn for_page(&self, address: &str) -> &[Annotation] {
        page_key(address)
            .and_then(|key| self.pages.iter().find(|page| page.url == key))
            .map_or(&[], |page| page.items.as_slice())
    }

    /// Whether a page has any.
    pub fn has_page(&self, address: &str) -> bool {
        !self.for_page(address).is_empty()
    }

    pub fn count(&self) -> usize {
        self.pages.iter().map(|page| page.items.len()).sum()
    }

    /// Keeps a highlight of `exact` on a page. The id it has; the id of the one that is there
    /// already when the same words were highlighted in the same place; none when the page is not a
    /// web page, nothing is highlighted, or there are too many.
    pub fn add(
        &mut self,
        address: &str,
        title: &str,
        (exact, prefix, suffix): (&str, &str, &str),
        color: HighlightColor,
        note: &str,
        now: u64,
    ) -> Option<u64> {
        let key = page_key(address)?;
        let exact = clipped(&quote(exact), LONGEST_EXACT);
        if exact.is_empty() {
            return None;
        }
        // The text around it is kept as the page script read it, spaces at the edges included.
        let prefix = tail(prefix, CONTEXT);
        let suffix = head(suffix, CONTEXT);
        let at = match self.pages.iter().position(|page| page.url == key) {
            Some(at) => at,
            None => {
                if self.pages.len() >= MAX_PAGES {
                    return None;
                }
                self.pages.push(PageAnnotations {
                    url: key,
                    title: clipped(title, LONGEST_TITLE),
                    items: Vec::new(),
                });
                self.pages.len() - 1
            }
        };
        if let Some(same) = self.pages[at]
            .items
            .iter()
            .find(|item| item.exact == exact && item.prefix == prefix && item.suffix == suffix)
        {
            return Some(same.id);
        }
        if self.pages[at].items.len() >= MAX_PER_PAGE {
            return None;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.pages[at].items.push(Annotation {
            id,
            exact,
            prefix,
            suffix,
            note: clipped(note, LONGEST_NOTE),
            color,
            created_at: now,
        });
        Some(id)
    }

    fn find_mut(&mut self, id: u64) -> Option<&mut Annotation> {
        self.pages
            .iter_mut()
            .flat_map(|page| page.items.iter_mut())
            .find(|item| item.id == id)
    }

    /// The annotation with an id, and the page it is on.
    pub fn find(&self, id: u64) -> Option<(&PageAnnotations, &Annotation)> {
        self.pages.iter().find_map(|page| {
            page.items
                .iter()
                .find(|item| item.id == id)
                .map(|item| (page, item))
        })
    }

    pub fn set_note(&mut self, id: u64, note: &str) -> bool {
        self.find_mut(id).is_some_and(|item| {
            item.note = clipped(note, LONGEST_NOTE);
            true
        })
    }

    pub fn set_color(&mut self, id: u64, color: HighlightColor) -> bool {
        self.find_mut(id).is_some_and(|item| {
            item.color = color;
            true
        })
    }

    /// Removes one annotation; the page goes with its last.
    pub fn remove(&mut self, id: u64) -> bool {
        let Some(at) = self
            .pages
            .iter()
            .position(|page| page.items.iter().any(|item| item.id == id))
        else {
            return false;
        };
        self.pages[at].items.retain(|item| item.id != id);
        if self.pages[at].items.is_empty() {
            self.pages.remove(at);
        }
        true
    }

    /// Removes every annotation of a page.
    pub fn remove_page(&mut self, address: &str) -> bool {
        let Some(key) = page_key(address) else {
            return false;
        };
        let before = self.pages.len();
        self.pages.retain(|page| page.url != key);
        self.pages.len() != before
    }
}

/// The last `count` characters of a text.
fn tail(text: &str, count: usize) -> String {
    let characters: Vec<char> = text.chars().collect();
    characters[characters.len().saturating_sub(count)..]
        .iter()
        .collect()
}

/// The first `count` characters of a text.
fn head(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}

// --- Matching ---------------------------------------------------------------------------------

/// Where an annotation is in a page's text, in UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    /// Whether the text was found as it was written; not, when it was close to it.
    pub exact: bool,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn occurrences(text: &[u16], needle: &[u16]) -> Vec<usize> {
    const MOST: usize = 1_000;
    if needle.is_empty() || needle.len() > text.len() {
        return Vec::new();
    }
    let first = needle[0];
    let mut found = Vec::new();
    for (at, window) in text.windows(needle.len()).enumerate() {
        if window[0] == first && window == needle {
            found.push(at);
            if found.len() >= MOST {
                break;
            }
        }
    }
    found
}

fn common_suffix(a: &[u16], b: &[u16]) -> usize {
    a.iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count()
}

fn common_prefix(a: &[u16], b: &[u16]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// How much of the text before and after a place is the text that was kept around it.
fn context_score(text: &[u16], start: usize, end: usize, prefix: &[u16], suffix: &[u16]) -> usize {
    common_suffix(&text[..start], prefix) + common_prefix(&text[end..], suffix)
}

/// The nearest substring of `window` to `pattern` by edit distance, as (start, end, distance)
/// in the window's units (Sellers' algorithm, keeping where each match began).
fn nearest(window: &[u16], pattern: &[u16]) -> Option<(usize, usize, usize)> {
    let m = pattern.len();
    if m == 0 || window.is_empty() {
        return None;
    }
    // A column of the table at a time: the cost of matching the first `i` units of the pattern
    // ending at this column, and where in the window that match began.
    let mut cost: Vec<usize> = (0..=m).collect();
    let mut began: Vec<usize> = vec![0; m + 1];
    let mut best: Option<(usize, usize, usize)> = None;
    for (column, &unit) in window.iter().enumerate() {
        let mut next_cost = vec![0; m + 1];
        let mut next_began = vec![0; m + 1];
        // The empty pattern matches anywhere for nothing, beginning right here.
        next_began[0] = column + 1;
        for i in 1..=m {
            let same = usize::from(pattern[i - 1] != unit);
            let diagonal = (cost[i - 1] + same, began[i - 1]);
            let skipped_text = (cost[i] + 1, began[i]);
            let skipped_pattern = (next_cost[i - 1] + 1, next_began[i - 1]);
            let (value, from) = [diagonal, skipped_text, skipped_pattern]
                .into_iter()
                .min_by_key(|(value, _)| *value)
                .unwrap_or(diagonal);
            next_cost[i] = value;
            next_began[i] = from;
        }
        if best.is_none_or(|(distance, _, _)| next_cost[m] < distance) {
            best = Some((next_cost[m], next_began[m], column + 1));
        }
        cost = next_cost;
        began = next_began;
    }
    best.map(|(distance, start, end)| (start, end, distance))
}

/// The place in `text` nearest to the quote, when it is near enough: a few edits in a quarter of
/// its length. Only the places that share some of its words are looked at.
fn fuzzy(text: &[u16], exact: &[u16], prefix: &[u16], suffix: &[u16]) -> Option<Found> {
    const GRAM: usize = 6;
    const SEEDS: usize = 24;
    let m = exact.len();
    if !(FUZZY_SHORTEST..=FUZZY_LONGEST).contains(&m) {
        return None;
    }
    let allowed = (m / 4).min(40);
    let mut windows: Vec<(usize, usize)> = Vec::new();
    for offset in (0..=m - GRAM).step_by(GRAM) {
        for at in occurrences(text, &exact[offset..offset + GRAM])
            .into_iter()
            .take(SEEDS)
        {
            let from = at.saturating_sub(offset + allowed + 2);
            let to = (from + m + 2 * allowed + 4).min(text.len());
            // Seeds of one place make one window.
            if !windows
                .iter()
                .any(|(start, _)| start.abs_diff(from) <= m / 2)
            {
                windows.push((from, to));
            }
            if windows.len() >= SEEDS {
                break;
            }
        }
        if windows.len() >= SEEDS {
            break;
        }
    }
    let mut best: Option<(usize, usize, usize, usize)> = None;
    for (from, to) in windows {
        let Some((start, end, distance)) = nearest(&text[from..to], exact) else {
            continue;
        };
        if distance > allowed || end <= start {
            continue;
        }
        let (start, end) = (from + start, from + end);
        let score = context_score(text, start, end, prefix, suffix);
        let better = best.is_none_or(|(old_distance, old_score, _, _)| {
            distance < old_distance || (distance == old_distance && score > old_score)
        });
        if better {
            best = Some((distance, score, start, end));
        }
    }
    best.map(|(_, _, start, end)| Found {
        start,
        end,
        exact: false,
    })
}

/// Where an annotation is in the text of a page, as the page script reads it: the exact text
/// (the one with most of its prefix and suffix around it when it is there more than once), else
/// the nearest text that is close to it.
pub fn locate(text: &[u16], annotation: &Annotation) -> Option<Found> {
    let exact = units(&annotation.exact);
    if exact.is_empty() {
        return None;
    }
    let (prefix, suffix) = (units(&annotation.prefix), units(&annotation.suffix));
    let places = occurrences(text, &exact);
    let chosen = places.iter().copied().max_by_key(|&start| {
        // The first of equals wins: `max_by_key` keeps the last, so rank earlier places higher.
        (
            context_score(text, start, start + exact.len(), &prefix, &suffix),
            usize::MAX - start,
        )
    });
    match chosen {
        Some(start) => Some(Found {
            start,
            end: start + exact.len(),
            exact: true,
        }),
        None => fuzzy(text, &exact, &prefix, &suffix),
    }
}

/// Every annotation of a page that is in its text, with where.
pub fn locate_all(page_text: &str, annotations: &[Annotation]) -> Vec<(u64, Found)> {
    let text = units(page_text);
    annotations
        .iter()
        .filter_map(|annotation| locate(&text, annotation).map(|found| (annotation.id, found)))
        .collect()
}

// --- Export -----------------------------------------------------------------------------------

fn escape_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>') {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

fn markdown_address(address: &str) -> String {
    address
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
        .replace('<', "%3C")
        .replace('>', "%3E")
}

/// The annotations of some pages as Markdown: each page as a heading that links to it, each
/// highlight as a quote, its note under it.
pub fn markdown(pages: &[PageAnnotations]) -> String {
    let mut out = String::from("# Highlights\n");
    for page in pages.iter().filter(|page| !page.items.is_empty()) {
        let title = if page.title.is_empty() {
            &page.url
        } else {
            &page.title
        };
        out.push_str(&format!(
            "\n## [{}]({})\n",
            escape_markdown(&title.replace('\n', " ")),
            markdown_address(&page.url)
        ));
        for item in &page.items {
            out.push_str(&format!("\n> {}\n", escape_markdown(&item.exact)));
            let note = item.note.trim();
            if !note.is_empty() {
                out.push_str(&format!("\n{}\n", escape_markdown(note)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_796_515_200;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn annotation(exact: &str, prefix: &str, suffix: &str) -> Annotation {
        Annotation {
            id: 1,
            exact: exact.into(),
            prefix: prefix.into(),
            suffix: suffix.into(),
            note: String::new(),
            color: HighlightColor::Yellow,
            created_at: NOW,
        }
    }

    #[test]
    fn a_page_is_kept_under_its_address_without_the_fragment() {
        assert_eq!(
            page_key("https://example.com/a?x=1#part").as_deref(),
            Some("https://example.com/a?x=1")
        );
        assert_eq!(
            page_key("https://example.com").as_deref(),
            Some("https://example.com/")
        );
        assert_eq!(page_key("about:blank"), None);
        assert_eq!(page_key("sid://settings"), None);
        assert_eq!(page_key("file:///etc/passwd"), None);
        assert_eq!(page_key("not an address"), None);
    }

    #[test]
    fn a_highlight_is_kept_with_its_quote_and_not_twice() {
        let mut all = Annotations::default();
        let id = all
            .add(
                "https://example.com/a#x",
                " A page ",
                ("  some   words\nhere ", "before it", "after it"),
                HighlightColor::Green,
                " a note ",
                NOW,
            )
            .unwrap();
        let item = &all.for_page("https://example.com/a")[0];
        assert_eq!(item.exact, "some words here");
        assert_eq!(
            (item.note.as_str(), item.color),
            ("a note", HighlightColor::Green)
        );
        assert_eq!(all.pages[0].title, "A page");
        // The same words in the same place are the same highlight.
        let again = all.add(
            "https://example.com/a",
            "A page",
            ("some words here", "before it", "after it"),
            HighlightColor::Pink,
            "",
            NOW,
        );
        assert_eq!(again, Some(id));
        assert_eq!(all.count(), 1);
        // The same words somewhere else on the page are another.
        let other = all
            .add(
                "https://example.com/a",
                "A page",
                ("some words here", "else", "where"),
                HighlightColor::Yellow,
                "",
                NOW,
            )
            .unwrap();
        assert_ne!(other, id);
        assert_eq!(all.count(), 2);
        // Not a web page, and nothing to highlight.
        assert_eq!(
            all.add(
                "about:blank",
                "",
                ("x", "", ""),
                HighlightColor::Yellow,
                "",
                NOW
            ),
            None
        );
        assert_eq!(
            all.add(
                "https://example.com/a",
                "",
                ("   ", "", ""),
                HighlightColor::Yellow,
                "",
                NOW
            ),
            None
        );
    }

    #[test]
    fn the_context_kept_is_a_few_words_either_side() {
        let mut all = Annotations::default();
        let before = "x".repeat(100);
        let after = "y".repeat(100);
        all.add(
            "https://example.com/",
            "",
            ("quote", &before, &after),
            HighlightColor::Yellow,
            "",
            NOW,
        );
        let item = &all.for_page("https://example.com/")[0];
        assert_eq!(item.prefix.chars().count(), CONTEXT);
        assert_eq!(item.suffix.chars().count(), CONTEXT);
        let long = "z".repeat(LONGEST_EXACT + 10);
        all.add(
            "https://example.com/",
            "",
            (&long, "", ""),
            HighlightColor::Yellow,
            "",
            NOW,
        );
        assert_eq!(
            all.for_page("https://example.com/")[1]
                .exact
                .chars()
                .count(),
            LONGEST_EXACT
        );
    }

    #[test]
    fn there_are_never_too_many() {
        let mut all = Annotations::default();
        for number in 0..MAX_PER_PAGE {
            assert!(
                all.add(
                    "https://example.com/",
                    "",
                    (&format!("quote {number}"), "", ""),
                    HighlightColor::Yellow,
                    "",
                    NOW
                )
                .is_some()
            );
        }
        assert_eq!(
            all.add(
                "https://example.com/",
                "",
                ("one more", "", ""),
                HighlightColor::Yellow,
                "",
                NOW
            ),
            None
        );
        for number in 1..MAX_PAGES {
            assert!(
                all.add(
                    &format!("https://example.com/{number}"),
                    "",
                    ("q", "", ""),
                    HighlightColor::Yellow,
                    "",
                    NOW
                )
                .is_some()
            );
        }
        assert_eq!(
            all.add(
                "https://other.example/",
                "",
                ("q", "", ""),
                HighlightColor::Yellow,
                "",
                NOW
            ),
            None
        );
    }

    #[test]
    fn notes_and_colours_change_and_a_page_goes_with_its_last_highlight() {
        let mut all = Annotations::default();
        let first = all
            .add(
                "https://example.com/a",
                "A",
                ("one", "", ""),
                HighlightColor::Yellow,
                "",
                NOW,
            )
            .unwrap();
        let second = all
            .add(
                "https://example.com/a",
                "A",
                ("two", "", ""),
                HighlightColor::Yellow,
                "",
                NOW,
            )
            .unwrap();
        let third = all
            .add(
                "https://example.com/b",
                "B",
                ("three", "", ""),
                HighlightColor::Yellow,
                "",
                NOW,
            )
            .unwrap();
        assert!(all.set_note(first, "  remember  "));
        assert!(all.set_color(first, HighlightColor::Blue));
        assert!(!all.set_note(99, "x"));
        let (page, item) = all.find(first).unwrap();
        assert_eq!(
            (page.url.as_str(), item.note.as_str(), item.color),
            ("https://example.com/a", "remember", HighlightColor::Blue)
        );
        assert!(all.remove(first));
        assert!(all.has_page("https://example.com/a"));
        assert!(all.remove(second));
        assert!(
            !all.has_page("https://example.com/a"),
            "the page goes with its last"
        );
        assert!(!all.remove(second));
        assert!(all.remove_page("https://example.com/b#frag"));
        assert!(all.is_empty());
        // Ids are never used twice, not even after a removal.
        let again = all
            .add(
                "https://example.com/c",
                "",
                ("four", "", ""),
                HighlightColor::Yellow,
                "",
                NOW,
            )
            .unwrap();
        assert!(again > third);
    }

    #[test]
    fn a_quote_is_found_where_it_is_with_utf16_offsets() {
        let text = utf16("Héllo wörld 😀 and the quick brown fox jumps");
        let found = locate(&text, &annotation("quick brown fox", "and the", "jumps")).unwrap();
        assert!(found.exact);
        let slice = String::from_utf16(&text[found.start..found.end]).unwrap();
        assert_eq!(slice, "quick brown fox");
        // The emoji counts as two units, as it does for the page.
        assert_eq!(
            found.start,
            "Héllo wörld 😀 and the ".encode_utf16().count()
        );
        assert!(locate(&text, &annotation("", "", "")).is_none());
        assert!(locate(&text, &annotation("not on this page at all", "", "")).is_none());
    }

    #[test]
    fn the_same_words_are_told_apart_by_what_is_around_them() {
        let text = utf16("the red car stopped. then the red car left. last the red car came back");
        let at = |prefix: &str, suffix: &str| {
            let found = locate(&text, &annotation("red car", prefix, suffix)).unwrap();
            found.start
        };
        assert_eq!(
            at("then the ", " left"),
            "the red car stopped. then the ".encode_utf16().count()
        );
        assert_eq!(
            at("last the ", " came"),
            "the red car stopped. then the red car left. last the "
                .encode_utf16()
                .count()
        );
        assert_eq!(
            at("", ""),
            "the ".encode_utf16().count(),
            "with no context, the first"
        );
        assert_eq!(at("zzz", "qqq"), "the ".encode_utf16().count());
    }

    #[test]
    fn text_that_changed_a_little_is_still_found_and_text_that_changed_a_lot_is_not() {
        let text =
            utf16("Intro. The quick brown foxes jump over the lazy dogs near the river. Outro.");
        let note = annotation(
            "The quick brown fox jumps over the lazy dog",
            "Intro. ",
            " near the river",
        );
        let found = locate(&text, &note).unwrap();
        assert!(!found.exact);
        let slice = String::from_utf16(&text[found.start..found.end]).unwrap();
        assert!(slice.starts_with("The quick brown fox"), "{slice}");
        assert!(slice.contains("lazy dog"), "{slice}");
        let rewritten =
            utf16("Intro. A fast auburn canine leaps above a sleepy hound near the river. Outro.");
        assert!(locate(&rewritten, &note).is_none());
        // Short quotes are only ever found as they were written.
        let short = annotation("quick fox", "", "");
        assert!(locate(&utf16("the quick brown fox"), &short).is_none());
    }

    #[test]
    fn every_annotation_of_a_page_is_located_in_its_text() {
        let annotations = vec![
            Annotation {
                id: 7,
                ..annotation("second", "first ", " third")
            },
            Annotation {
                id: 8,
                ..annotation("missing words", "", "")
            },
            Annotation {
                id: 9,
                ..annotation("first", "", " second")
            },
        ];
        let found = locate_all("first second third", &annotations);
        assert_eq!(found.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [7, 9]);
        assert_eq!((found[0].1.start, found[0].1.end), (6, 12));
    }

    #[test]
    fn highlights_export_as_quotes_under_the_page_that_has_them() {
        let mut all = Annotations::default();
        all.add(
            "https://example.com/a(1)",
            "A [page]",
            ("worth *keeping*", "", ""),
            HighlightColor::Yellow,
            "mine",
            NOW,
        );
        all.add(
            "https://example.com/b",
            "",
            ("another", "", ""),
            HighlightColor::Pink,
            "",
            NOW,
        );
        let text = markdown(&all.pages);
        assert!(text.starts_with("# Highlights\n"));
        assert!(text.contains("## [A \\[page\\]](https://example.com/a%281%29)"));
        assert!(text.contains("> worth \\*keeping\\*\n\nmine\n"));
        assert!(text.contains("## [https://example.com/b](https://example.com/b)"));
        assert!(text.contains("> another\n"));
    }

    #[test]
    fn colours_have_words_and_a_profile_without_annotations_loads() {
        for (color, word, _) in HighlightColor::OPTIONS {
            assert_eq!(color.key(), word);
            assert_eq!(HighlightColor::from_key(word), Some(color));
        }
        assert_eq!(HighlightColor::from_key("red"), None);
        let older: Annotations = serde_json::from_str("{}").unwrap();
        assert!(older.is_empty());
        let mut all = Annotations::default();
        all.add(
            "https://example.com/",
            "T",
            ("q", "p", "s"),
            HighlightColor::Blue,
            "n",
            NOW,
        );
        let text = serde_json::to_string(&all).unwrap();
        let back: Annotations = serde_json::from_str(&text).unwrap();
        assert_eq!(back, all);
    }
}
