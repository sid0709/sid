use std::time::Duration;

use browser_core::AutofillPreferences;
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{AppContext as _, AsyncWindowContext, Context, PromptLevel, Window};

use crate::{
    private_data::{Change, RecordKind, Store, Summary, secure_origin},
    window::{BrowserWindow, page_interaction::PageInteraction},
};

impl BrowserWindow {
    /// The profile's autofill choices, with what the administrator turned off kept off.
    pub(crate) fn managed_autofill(&self) -> AutofillPreferences {
        let mut managed = self.profile.preferences.clone();
        crate::app::policy::current().apply_profile(&mut managed);
        managed.autofill
    }

    pub(crate) fn can_fill_page(&self) -> bool {
        self.profile_id.is_some()
            && !self.sidebar.has_run()
            && self.full_run.is_none()
            && self
                .tabs
                .active()
                .is_some_and(|tab| secure_origin(&tab.address).is_some())
    }

    pub(crate) fn fill_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.active().filter(|_| self.can_fill_page()) else {
            return;
        };
        let (Some(origin), Some(store)) = (secure_origin(&tab.address), self.private_store())
        else {
            return;
        };
        let id = tab.id;
        let address = tab.address.clone();
        self.close_popup(window, cx);
        let preferences = self.managed_autofill();
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view,
                tab: id,
                address,
            };
            if let Err(error) = fill(&page, store, origin, preferences, cx).await {
                let _ = page.view.update_in(cx, |browser, window, cx| {
                    if page.is_current(browser) {
                        drop(window.prompt(
                            PromptLevel::Info,
                            crate::locale::t("Autofill"),
                            Some(&crate::locale::message(error.clone())),
                            &[crate::locale::t("OK")],
                            cx,
                        ));
                    }
                });
            }
        })
        .detach();
    }
}

async fn fill(
    page: &PageInteraction,
    store: Store,
    origin: String,
    preferences: AutofillPreferences,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let source = store.clone();
    let entries = cx
        .background_spawn(async move { source.update(Change::Refresh) })
        .await?;
    let matching: Vec<_> = entries
        .into_iter()
        .filter(|entry| match entry.kind {
            RecordKind::Login => preferences.logins && entry.title == origin,
            RecordKind::Card => preferences.cards,
            RecordKind::Address => preferences.addresses,
            _ => false,
        })
        .take(12)
        .collect();
    if matching.is_empty() {
        return Err("No enabled saved entries match this page.".into());
    }
    let detail = crate::locale::phrase("Choose what to fill on {}.", &[&origin]);
    let mut buttons = vec![crate::locale::t("Cancel").to_owned()];
    buttons.extend(matching.iter().map(label));
    let buttons: Vec<_> = buttons.iter().map(String::as_str).collect();
    let answer = page
        .view
        .update_in(cx, |browser, window, cx| {
            page.is_current(browser).then(|| {
                window.prompt(
                    PromptLevel::Info,
                    crate::locale::t("Fill a saved entry?"),
                    Some(&detail),
                    &buttons,
                    cx,
                )
            })
        })
        .map_err(|error| error.to_string())?;
    let Some(answer) = answer else {
        return Ok(());
    };
    let Ok(index) = answer.await else {
        return Ok(());
    };
    let Some(entry) = index.checked_sub(1).and_then(|index| matching.get(index)) else {
        return Ok(());
    };
    fill_entry(page, store, origin, entry.id.clone(), entry.kind, cx).await
}

/// Fills the saved entry `id` into the page's focused form; a card only after Touch ID or the
/// Mac password.
pub(super) async fn fill_entry(
    page: &PageInteraction,
    store: Store,
    origin: String,
    id: String,
    kind: RecordKind,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    if matches!(kind, RecordKind::Card) {
        crate::private_data::confirm_card_use().await?;
    }
    let expected = origin.clone();
    let values = cx
        .background_spawn(async move {
            store
                .entry(&id)
                .map(|entry| entry.map(|record| record.form_values(&expected)))
        })
        .await?
        .filter(|values| !values.is_empty())
        .ok_or("This saved entry is no longer available.")?;
    let world = page.world(cx).await?;
    let response = page
        .request(
            PageRequest::Interact(Request::Fill {
                world,
                origin,
                values,
            }),
            Duration::from_secs(4),
            cx,
        )
        .await?;
    if response
        .pointer("/result/value")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0)
        == 0
    {
        return Err("No matching fields were found in the selected form.".into());
    }
    Ok(())
}

/// Fills the code the saved sign-in `id` makes now into the page's focused field, after Touch
/// ID or the Mac password.
pub(super) async fn fill_code(
    page: &PageInteraction,
    store: Store,
    origin: String,
    id: String,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    crate::private_data::confirm_password_access("fill a verification code").await?;
    let expected = origin.clone();
    let code = cx
        .background_spawn(async move {
            let entry: Result<_, String> = store.entry(&id);
            match entry? {
                Some(crate::private_data::Record::Login(login)) if login.origin == expected => {
                    Ok(login
                        .totp
                        .as_deref()
                        .and_then(crate::private_data::CodeGenerator::parse)
                        .map(|generator| generator.code()))
                }
                _ => Ok::<_, String>(None),
            }
        })
        .await?
        .ok_or("This sign-in makes no verification codes.")?;
    let world = page.world(cx).await?;
    let values = std::collections::BTreeMap::from([("one-time-code".to_owned(), code)]);
    let response = page
        .request(
            PageRequest::Interact(Request::Fill {
                world,
                origin,
                values,
            }),
            Duration::from_secs(4),
            cx,
        )
        .await?;
    if response
        .pointer("/result/value")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0)
        == 0
    {
        return Err("No field took the code.".into());
    }
    Ok(())
}

pub(super) fn label(entry: &Summary) -> String {
    match entry.kind {
        RecordKind::Login => format!("Sign in as {}", entry.detail),
        RecordKind::Card => entry.title.clone(),
        RecordKind::Address => format!("Address · {}", entry.title),
        _ => String::new(),
    }
}
