//! What the agent is shown to answer a question about the browsing history: the entries that
//! match the question's words best, then the most recent ones, one to a line with its date.
//! Only titles, addresses and days are in it, never the pages' contents.

use crate::Link;

/// Entries chosen for how well they match the question.
const BEST: usize = 40;
/// The latest entries, which a question about "yesterday" or "earlier" depends on.
const RECENT: usize = 25;
const TITLE: usize = 120;
const ADDRESS: usize = 200;

/// Words too common to tell one page from another.
const COMMON: [&str; 24] = [
    "the", "and", "for", "was", "that", "what", "which", "with", "from", "this", "there", "have",
    "about", "page", "site", "pages", "read", "saw", "visited", "last", "week", "day", "article",
    "where",
];

/// The history, newest first as a profile keeps it, as lines for a question about it. `now` and
/// each visit are in seconds since 1970 and `utc_offset` is the local time's difference from UTC
/// in seconds, so that dates are the person's own. Empty when there is no history.
pub fn history_digest(question: &str, history: &[Link], now: u64, utc_offset: i64) -> String {
    if history.is_empty() {
        return String::new();
    }
    let words = words(question);
    let mut matches: Vec<(usize, usize)> = history
        .iter()
        .enumerate()
        .filter_map(|(index, link)| {
            let text = format!("{} {}", link.title, link.url).to_lowercase();
            let score = words
                .iter()
                .filter(|word| text.contains(word.as_str()))
                .count();
            (score > 0).then_some((score, index))
        })
        .collect();
    // The best match first; among equals the newer, which has the smaller index.
    matches.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut chosen: Vec<usize> = matches
        .into_iter()
        .take(BEST)
        .map(|(_, index)| index)
        .collect();
    chosen.extend(0..history.len().min(RECENT));
    chosen.sort_unstable();
    chosen.dedup();
    let mut digest = format!("Today is {}.\n", date(now, utc_offset));
    for index in chosen {
        let link = &history[index];
        let day = link
            .visited_at
            .map_or_else(|| "undated   ".to_owned(), |at| date(at, utc_offset));
        let title: String = link.title.chars().take(TITLE).collect();
        let address: String = link.url.chars().take(ADDRESS).collect();
        digest.push_str(&format!("{day}  {title}  {address}\n"));
    }
    digest
}

/// The words of a question worth matching: lowercase, two letters or more, not too common.
fn words(question: &str) -> Vec<String> {
    let mut words: Vec<String> = question
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|word| word.chars().count() >= 2 && !COMMON.contains(&word.as_str()))
        .collect();
    words.sort();
    words.dedup();
    words
}

/// A day in seconds since 1970, as `2026-12-06`, in the time `utc_offset` seconds from UTC.
fn date(seconds: u64, utc_offset: i64) -> String {
    let days = (seconds as i64 + utc_offset).div_euclid(86_400);
    // Days since 1970 to a civil date, as Howard Hinnant's algorithm has it.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(title: &str, url: &str, at: u64) -> Link {
        Link {
            title: title.into(),
            url: url.into(),
            visited_at: Some(at),
            clip: None,
        }
    }

    #[test]
    fn dates_are_the_persons_own() {
        assert_eq!(date(0, 0), "1970-01-01");
        assert_eq!(date(951_782_400, 0), "2000-02-29");
        assert_eq!(date(1_796_527_728, 0), "2026-12-06");
        assert_eq!(date(1_796_268_528, 9 * 3600), "2026-12-03");
        assert_eq!(date(86_399, 1), "1970-01-02");
        assert_eq!(date(0, -1), "1969-12-31");
    }

    #[test]
    fn the_words_that_matter_are_kept() {
        assert_eq!(
            words("What was that article about Kubernetes operators?"),
            vec!["kubernetes".to_owned(), "operators".to_owned()]
        );
        let korean = words("지난주에 읽은 쿠버네티스 글");
        assert!(korean.contains(&"쿠버네티스".to_owned()));
        assert!(
            !korean.contains(&"글".to_owned()),
            "one letter is too little to match on"
        );
    }

    #[test]
    fn matches_come_first_then_the_most_recent_without_repeats() {
        let mut history: Vec<Link> = (0..60)
            .map(|n| {
                visit(
                    &format!("News {n}"),
                    &format!("https://news.example/{n}"),
                    1_796_000_000 - n * 60,
                )
            })
            .collect();
        history[50] = visit(
            "Kubernetes operators explained",
            "https://blog.example/operators",
            1_795_000_000,
        );
        let digest = history_digest("that Kubernetes post", &history, 1_796_527_728, 0);
        assert!(digest.starts_with("Today is 2026-12-06.\n"));
        let lines: Vec<_> = digest.lines().skip(1).collect();
        // The latest 25, and the one match from deeper in the history, newest first.
        assert_eq!(lines.len(), 26);
        assert!(lines[0].contains("News 0"));
        assert!(lines[25].contains("Kubernetes operators explained"));
        assert!(lines[25].starts_with("2026-11-"), "{}", lines[25]);
    }

    #[test]
    fn long_titles_are_cut_and_no_history_gives_nothing() {
        assert!(history_digest("anything", &[], 0, 0).is_empty());
        let long = visit(
            &"t".repeat(500),
            &format!("https://x.example/{}", "p".repeat(500)),
            0,
        );
        let digest = history_digest("tttt", &[long], 0, 0);
        let line = digest.lines().nth(1).unwrap();
        assert!(line.len() < 10 + TITLE + ADDRESS + 20, "{}", line.len());
    }
}
