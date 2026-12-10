//! Finding an annotation in the text of a page, exactly or nearly.

use super::*;

/// The shortest and longest highlight the fuzzy search looks for, in UTF-16 units.
const FUZZY_SHORTEST: usize = 12;
const FUZZY_LONGEST: usize = 500;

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
