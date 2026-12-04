use super::{Field, Operation, State};

impl State {
    pub(super) fn clear_data(&mut self, field: Field<'_>) -> bool {
        let mut selected = false;
        if field("history") == "on" {
            self.snapshot.history.clear();
            self.clear_history = true;
            selected = true;
        }
        for (field_name, operation) in [
            ("downloads", Operation::ClearDownloads),
            ("cookies", Operation::ClearCookies),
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
            self.snapshot.status = Some(("Selected browser data cleared.".into(), false));
        }
        selected
    }
}
