use super::{Field, Operation, State};

impl State {
    pub(super) fn clear_data(&mut self, field: Field<'_>) -> bool {
        let Ok(since) = crate::pages::data_range::cutoff(field("range")) else {
            return false;
        };
        if !range_allows(since, field) {
            return false;
        }
        let mut selected = false;
        if field("history") == "on" {
            if since.is_none() {
                self.snapshot.history.clear();
            }
            self.operations.push(Operation::ClearHistory(since));
            selected = true;
        }
        for (field_name, operation) in [
            ("downloads", Operation::ClearDownloads(since)),
            ("cookies", Operation::ClearCookies(since)),
            ("cache", Operation::ClearCache),
        ] {
            if field(field_name) == "on" {
                self.operations.push(operation);
                selected = true;
            }
        }
        if !self.snapshot.guest {
            if field("site-permissions") == "on" {
                self.snapshot.site.rules.clear();
                self.snapshot.site.cookie_exceptions.clear();
                self.snapshot.preferences.web.site_zoom.clear();
                selected = true;
            }
            use crate::private_data::{Change, RecordKind};
            let kinds: Vec<_> = [
                ("saved-logins", RecordKind::Login),
                ("saved-cards", RecordKind::Card),
                ("saved-addresses", RecordKind::Address),
            ]
            .into_iter()
            .filter(|(name, _)| field(name) == "on")
            .map(|(_, kind)| kind)
            .collect();
            if !kinds.is_empty() {
                self.operations
                    .push(Operation::Private(Change::Clear(kinds)));
                selected = true;
            }
        }
        if selected && self.operations.is_empty() {
            self.snapshot.status = Some((
                crate::locale::t("Selected browser data cleared.").into(),
                false,
            ));
        }
        selected
    }
}

/// Recent ranges can clear the entire HTTP cache. Permissions and saved data wait for All time.
fn range_allows(since: Option<u64>, field: Field<'_>) -> bool {
    since.is_none()
        || ![
            "site-permissions",
            "saved-logins",
            "saved-cards",
            "saved-addresses",
        ]
        .iter()
        .any(|name| field(name) == "on")
}

#[cfg(test)]
mod tests {
    use super::range_allows;

    fn allows(since: Option<u64>, chosen: &[&str]) -> bool {
        range_allows(since, &|name| {
            if chosen.contains(&name) { "on" } else { "" }
        })
    }

    #[test]
    fn a_recent_range_clears_history_downloads_cookies_and_the_cache() {
        let recent = Some(1_800_000_000);
        assert!(allows(
            recent,
            &["history", "downloads", "cookies", "cache"]
        ));
        assert!(allows(recent, &["cache"]));
        assert!(allows(recent, &[]));
    }

    #[test]
    fn what_has_no_time_to_go_by_waits_for_all_time() {
        let recent = Some(1_800_000_000);
        for name in [
            "site-permissions",
            "saved-logins",
            "saved-cards",
            "saved-addresses",
        ] {
            assert!(!allows(recent, &["history", "cookies", name]), "{name}");
            assert!(allows(None, &["history", "cookies", name]), "{name}");
        }
    }
}
