//! Autofill suggestions: when a sign-in, card or address field of an HTTPS page takes the
//! keyboard, a bar under the toolbar offers the saved entries that fit, and fills the one the
//! person picks into the focused form. The page says only what kind of field it is; the
//! entries' labels stay in Sid. Cards still ask for Touch ID or the Mac password.

use browser_core::TabId;
use engine_cef::FillField;
use gpui::{AppContext as _, Context, Div, Window, div, prelude::*, px, rgb};

use super::fill::{fill_code, fill_entry, label};
use crate::{
    lively::Palette,
    locale::t,
    private_data::{Change, RecordKind, Summary},
    window::{BrowserWindow, page_interaction::PageInteraction},
};

/// Entries the bar offers at most; the page menu's Autofill… lists them all.
const SHOWN: usize = 3;

pub(crate) struct FillOffer {
    tab: TabId,
    origin: String,
    field: FillField,
    /// Entry ids, their kind and their labels.
    entries: Vec<(String, RecordKind, String)>,
}

/// The saved entries that fit a field of `field`'s kind on `origin`.
fn fitting(
    mut entries: Vec<Summary>,
    origin: &str,
    field: FillField,
) -> Vec<(String, RecordKind, String)> {
    entries.sort_by_key(|entry| entry.older_sync_version);
    entries
        .into_iter()
        .filter(|entry| match field {
            FillField::Login | FillField::Email => {
                entry.kind == RecordKind::Login && entry.title == origin
            }
            FillField::Card => entry.kind == RecordKind::Card,
            FillField::Address => entry.kind == RecordKind::Address,
            FillField::Code => {
                entry.kind == RecordKind::Login && entry.title == origin && entry.code
            }
        })
        .take(SHOWN)
        .map(|entry| {
            let label = if field == FillField::Code {
                format!("Code for {}", entry.detail)
            } else {
                label(&entry)
            };
            (entry.id, entry.kind, label)
        })
        .collect()
}

impl BrowserWindow {
    /// A page's field that saved entries could fill took the keyboard.
    pub(crate) fn suggest_fill(
        &mut self,
        tab: TabId,
        origin: String,
        field: FillField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preferences = self.managed_autofill();
        let enabled = match field {
            FillField::Login | FillField::Email | FillField::Code => preferences.logins,
            FillField::Card => preferences.cards,
            FillField::Address => preferences.addresses,
        };
        let declined = self
            .fill_declined
            .iter()
            .any(|(declined, site)| *declined == tab && *site == origin);
        let current = self.tabs.iter().any(|item| {
            item.id == tab
                && crate::private_data::secure_origin(&item.address).as_deref() == Some(&origin)
        });
        let alias = field == FillField::Email && self.can_make_alias();
        if (!enabled && !alias)
            || declined
            || !current
            || self.kind.is_private()
            || self.profile_id.is_none()
        {
            return;
        }
        let store = enabled.then(|| self.private_store()).flatten();
        cx.spawn_in(window, async move |view, cx| {
            let entries = if let Some(store) = store {
                cx.background_spawn(async move { store.update(Change::Refresh) })
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let entries = fitting(entries, &origin, field);
            if entries.is_empty() && !alias {
                return;
            }
            let _ = view.update(cx, |browser, cx| {
                browser.fill_offer = Some(FillOffer {
                    tab,
                    origin,
                    field,
                    entries,
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Drops the suggestion of a tab that closed, or went to another site.
    pub(crate) fn forget_fill_offer(&mut self, tab: TabId, address: Option<&str>) {
        let origin = address.and_then(crate::private_data::secure_origin);
        let stays = |site: &str| address.is_some() && origin.as_deref() == Some(site);
        self.fill_declined
            .retain(|(declined, site)| *declined != tab || stays(site));
        if self
            .fill_offer
            .as_ref()
            .is_some_and(|offer| offer.tab == tab && !stays(&offer.origin))
        {
            self.fill_offer = None;
        }
    }

    fn fill_offered(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.fill_offer.take() else {
            return;
        };
        let (Some((id, kind, _)), Some(store), Some(tab)) = (
            offer.entries.get(index).cloned(),
            self.private_store(),
            self.tabs.iter().find(|tab| tab.id == offer.tab),
        ) else {
            return;
        };
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab: tab.id,
            address: tab.address.clone(),
        };
        let origin = offer.origin;
        let code = offer.field == FillField::Code;
        cx.notify();
        cx.spawn_in(window, async move |_, cx| {
            let filled = if code {
                fill_code(&page, store, origin, id, cx).await
            } else {
                fill_entry(&page, store, origin, id, kind, cx).await
            };
            if let Err(error) = filled {
                let _ = page.view.update_in(cx, |browser, _, cx| {
                    browser.internal_pages.status(error, true);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn decline_fill(&mut self, cx: &mut Context<Self>) {
        if let Some(offer) = self.fill_offer.take() {
            self.fill_declined.push((offer.tab, offer.origin));
        }
        cx.notify();
    }

    pub(crate) fn alias_for_focused_email(&self, tab: TabId) -> bool {
        self.can_make_alias()
            && self
                .fill_offer
                .as_ref()
                .is_some_and(|offer| offer.tab == tab && offer.field == FillField::Email)
    }

    pub(crate) fn fill_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        let offer = self.fill_offer.as_ref()?;
        if self.full_agent || self.tabs.active().is_none_or(|tab| tab.id != offer.tab) {
            return None;
        }
        let question = t(match offer.field {
            FillField::Login => "Fill a saved sign-in?",
            FillField::Email => "Fill an email address?",
            FillField::Card => "Fill a saved card?",
            FillField::Address => "Fill a saved address?",
            FillField::Code => "Fill a verification code?",
        });
        let choices = offer
            .entries
            .iter()
            .enumerate()
            .map(|(index, (_, _, label))| {
                crate::toolbar::round_button("fill-entry", 24., palette, true)
                    .id(("fill-entry", index))
                    .px(px(12.))
                    .w_auto()
                    .max_w(px(220.))
                    .child(div().truncate().child(label.clone()))
                    .on_click(cx.listener(move |browser, _, window, cx| {
                        browser.fill_offered(index, window, cx)
                    }))
            });
        let alias = self.alias_for_focused_email(offer.tab).then(|| {
            crate::toolbar::round_button("fill-email-alias", 24., palette, true)
                .px(px(12.))
                .w_auto()
                .max_w(px(270.))
                .child(
                    div()
                        .truncate()
                        .child(super::super::aliases::create_label(&offer.origin)),
                )
                .on_click(
                    cx.listener(|browser, _, window, cx| browser.create_and_fill_alias(window, cx)),
                )
        });
        let close = crate::toolbar::round_button("fill-close", 24., palette, true)
            .px(px(12.))
            .w_auto()
            .child(t("Not Now"))
            .on_click(cx.listener(|browser, _, _, cx| browser.decline_fill(cx)));
        Some(
            div()
                .mx(px(8.))
                .mb(px(4.))
                .rounded(px(8.))
                .h(px(36.))
                .px(px(12.))
                .flex()
                .gap(px(8.))
                .items_center()
                .bg(rgb(palette.plate))
                .child(div().flex_1().min_w_0().truncate().child(question))
                .children(choices)
                .children(alias)
                .child(close),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, kind: RecordKind, title: &str, detail: &str) -> Summary {
        Summary {
            id: id.into(),
            kind,
            title: title.into(),
            detail: detail.into(),
            tools: Vec::new(),
            tool_details: Default::default(),
            enabled: true,
            address: None,
            warning: None,
            older_sync_version: false,
            code: false,
            endpoint: None,
        }
    }

    #[test]
    fn only_entries_that_fit_the_field_are_offered() {
        let saved = vec![
            entry("1", RecordKind::Login, "https://a.example", "ana"),
            entry("2", RecordKind::Login, "https://b.example", "bo"),
            entry("3", RecordKind::Card, "Visa •••• 4242", "12/29"),
            entry("4", RecordKind::Address, "Ana Lee", "1 Main St"),
        ];
        let ids = |field| {
            fitting(saved.clone(), "https://a.example", field)
                .into_iter()
                .map(|(id, _, _)| id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(FillField::Login), ["1"]);
        assert_eq!(ids(FillField::Card), ["3"]);
        assert_eq!(ids(FillField::Address), ["4"]);
    }
}
