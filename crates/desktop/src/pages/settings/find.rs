use std::{fmt::Write as _, sync::OnceLock};

use browser_core::{InternalUrl, Profile};

use super::{esc, icons::icon, navigation::GROUPS, sections::section};

// Search can see the labels and descriptions of factory settings. Profile data
// is rendered only in the section the person opens.
pub(super) fn index() -> &'static str {
    // One for each language: Sid's language is chosen at launch, so only one is ever made.
    static INDEX: [OnceLock<String>; 2] = [OnceLock::new(), OnceLock::new()];
    INDEX[usize::from(crate::locale::is_korean())].get_or_init(default_index)
}

fn default_index() -> String {
    let snap = super::super::snapshot(&Profile::default(), false, "", "", false, true);
    let mut index = String::new();
    for entry in GROUPS.iter().flat_map(|(_, entries)| *entries) {
        let href = entry.href();
        let Ok(address) = url::Url::parse(&href) else {
            continue;
        };
        let url = InternalUrl {
            host: "settings".into(),
            path: address.path().trim_start_matches('/').into(),
            query: String::new(),
            fragment: String::new(),
        };
        let body = section(entry.id, &url, &snap);
        let title = crate::locale::t(entry.title);
        // What a person types to find a page, in English and, in Korean, in Korean too.
        let terms = match crate::locale::search_terms(entry.id) {
            Some(korean) => format!("{} {korean}", entry.terms),
            None => entry.terms.to_owned(),
        };
        write!(
            index,
            r#"<section data-href="{href}" data-title="{}" data-terms="{}"><div class="found-head">{}<span>{}</span></div><div class="card">{}</div></section>"#,
            esc(title),
            esc(&terms),
            icon(entry.icon, 14, 2.0),
            esc(title),
            indexed_rows(&body),
        )
        .unwrap();
    }
    index
}

fn indexed_rows(body: &str) -> String {
    let mut rows = String::new();
    for text in body.split("<div class=\"texts\">").skip(1) {
        if let Some((label, _)) = text.split_once("</div>") {
            write!(
                rows,
                r#"<a class="row row-link"><div class="texts">{label}</div></a>"#
            )
            .unwrap();
        }
    }
    rows
}
