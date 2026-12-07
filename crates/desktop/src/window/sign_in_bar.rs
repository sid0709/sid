//! The sign-in bar under the toolbar: it offers to save or update a sign-in a page sent, and a
//! strong password for a page's new password field. It waits for the person and never blocks
//! the page; private and guest windows get none.

use std::time::Duration;

use browser_core::TabId;
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{AppContext as _, Context, Div, Timer, Window, div, prelude::*, px, rgb};

use super::{BrowserWindow, page_interaction::PageInteraction};
use crate::{
    lively::Palette,
    locale::t,
    private_data::{Change, Login, Record, RecordKind, Store, strong_password},
};

/// How long a note that something was done stays.
const NOTE: Duration = Duration::from_secs(6);

pub(crate) enum SignInOffer {
    /// Save a sign-in the page sent, or update the saved one with this id.
    Save {
        tab: TabId,
        origin: String,
        user: String,
        password: String,
        update: Option<String>,
    },
    /// Fill a strong password into the page's new password field, and save it.
    Generate { tab: TabId, origin: String },
    /// What was done, said for a moment.
    Note { tab: TabId, text: String },
}

impl SignInOffer {
    fn tab(&self) -> TabId {
        match self {
            Self::Save { tab, .. } | Self::Generate { tab, .. } | Self::Note { tab, .. } => *tab,
        }
    }
}

/// What to offer for a sign-in sent with `user` and `password`, given the site's saved
/// sign-ins as (id, user, password): nothing when it is saved as it is, an update of the saved
/// entry for the same user (or of one saved without a user, as a strong password is), or a
/// new entry.
fn offer_for(
    saved: &[(String, String, String)],
    user: &str,
    password: &str,
) -> Option<Option<String>> {
    if saved
        .iter()
        .any(|(_, name, secret)| name == user && secret == password)
    {
        return None;
    }
    let same_user = saved.iter().find(|(_, name, _)| name == user);
    let unnamed = saved
        .iter()
        .find(|(_, name, secret)| name.is_empty() && secret == password);
    Some(same_user.or(unnamed).map(|(id, _, _)| id.clone()))
}

/// The bar's question about a sign-in on `site`, and its button's verb.
fn save_question(site: &str, user: &str, update: bool) -> (String, &'static str) {
    let korean = crate::locale::is_korean();
    let question = match (update, user.is_empty(), korean) {
        (false, true, false) => format!("Save the password on {site}?"),
        (false, false, false) => format!("Save the password for {user} on {site}?"),
        (true, true, false) => format!("Update the saved password on {site}?"),
        (true, false, false) => format!("Update the saved password for {user} on {site}?"),
        (false, true, true) => format!("{site}의 비밀번호를 저장할까요?"),
        (false, false, true) => format!("{site}의 {user} 비밀번호를 저장할까요?"),
        (true, true, true) => format!("{site}의 저장된 비밀번호를 업데이트할까요?"),
        (true, false, true) => format!("{site}의 {user} 비밀번호를 업데이트할까요?"),
    };
    (question, if update { "Update" } else { "Save" })
}

/// The site's saved sign-ins, as (id, user, password).
fn saved_sign_ins(store: &Store, origin: &str) -> Result<Vec<(String, String, String)>, String> {
    let mut saved = Vec::new();
    for summary in store.update(Change::Refresh)? {
        if summary.kind != RecordKind::Login || summary.title != origin {
            continue;
        }
        if let Some(Record::Login(login)) = store.entry(&summary.id)? {
            saved.push((summary.id, login.username.clone(), login.password.clone()));
        }
    }
    Ok(saved)
}

impl BrowserWindow {
    fn offers_sign_ins(&self, origin: &str) -> bool {
        !self.kind.is_private()
            && self.profile_id.is_some()
            && self.profile.preferences.autofill.offers_saving(origin)
            && crate::app::policy::current().password_manager_enabled != Some(false)
    }

    /// A page sent a sign-in: offers to save it, or to update the saved one.
    pub(super) fn offer_login(
        &mut self,
        tab: TabId,
        origin: String,
        user: String,
        password: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.offers_sign_ins(&origin) {
            return;
        }
        let Some(store) = self.private_store() else {
            return;
        };
        let site = origin.clone();
        let (name, secret) = (user.clone(), password.clone());
        let lookup = cx.background_spawn(async move {
            saved_sign_ins(&store, &site).map(|saved| offer_for(&saved, &name, &secret))
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Some(update)) = lookup.await else {
                return;
            };
            let _ = view.update(cx, |browser, cx| {
                if browser.tabs.iter().any(|item| item.id == tab) {
                    browser.sign_in_offer = Some(SignInOffer::Save {
                        tab,
                        origin,
                        user,
                        password,
                        update,
                    });
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// A page's new password field took the keyboard: offers a strong password.
    pub(super) fn offer_strong_password(
        &mut self,
        tab: TabId,
        origin: String,
        cx: &mut Context<Self>,
    ) {
        if !self.offers_sign_ins(&origin)
            || matches!(self.sign_in_offer, Some(SignInOffer::Save { .. }))
        {
            return;
        }
        self.sign_in_offer = Some(SignInOffer::Generate { tab, origin });
        cx.notify();
    }

    /// The tab of the offer closed: the offer goes with it.
    pub(super) fn forget_sign_in_offer(&mut self, tab: TabId) {
        if self
            .sign_in_offer
            .as_ref()
            .is_some_and(|offer| offer.tab() == tab)
        {
            self.sign_in_offer = None;
        }
    }

    fn save_offered_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(SignInOffer::Save {
            tab,
            origin,
            user,
            password,
            update,
        }) = self.sign_in_offer.take()
        else {
            return;
        };
        let Some(store) = self.private_store() else {
            return;
        };
        let saving = cx.background_spawn(async move {
            // An updated password keeps the verification codes the sign-in makes.
            let totp = match update.as_deref().map(|id| store.entry(id)) {
                Some(Ok(Some(Record::Login(saved)))) => saved.totp.clone(),
                _ => None,
            };
            store.update(Change::Save {
                id: update,
                record: Record::Login(Login {
                    origin,
                    username: user,
                    password,
                    totp,
                    older_sync_version: false,
                }),
            })
        });
        self.after_saving(tab, saving, t("Password saved."), window, cx);
    }

    fn never_save_offered(&mut self, cx: &mut Context<Self>) {
        if let Some(SignInOffer::Save { origin, .. }) = self.sign_in_offer.take() {
            self.profile.preferences.autofill.never_save_on(&origin);
            self.save_profile();
        }
        cx.notify();
    }

    /// Fills a strong password into the page's focused new password field (and its repeat),
    /// and saves it at once, with the user name the form holds, so that it is never lost.
    fn use_strong_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(SignInOffer::Generate { tab, origin }) = self.sign_in_offer.take() else {
            return;
        };
        let (Some(store), Some(address)) = (
            self.private_store(),
            self.tabs
                .iter()
                .find(|item| item.id == tab)
                .map(|item| item.address.clone()),
        ) else {
            return;
        };
        let password = match strong_password() {
            Ok(password) => password,
            Err(error) => {
                self.sign_in_offer = Some(SignInOffer::Note { tab, text: error });
                cx.notify();
                return;
            }
        };
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view: view.clone(),
                tab,
                address,
            };
            let filled = match page.world(cx).await {
                Ok(world) => page
                    .request(
                        PageRequest::Interact(Request::NewPassword {
                            world,
                            origin: origin.clone(),
                            password: password.clone(),
                        }),
                        Duration::from_secs(4),
                        cx,
                    )
                    .await
                    .ok(),
                Err(_) => None,
            };
            let value = filled.and_then(|reply| reply.pointer("/result/value").cloned());
            let count = value
                .as_ref()
                .and_then(|value| value["count"].as_u64())
                .unwrap_or(0);
            if count == 0 {
                let _ = view.update(cx, |browser, cx| {
                    browser.sign_in_offer = Some(SignInOffer::Note {
                        tab,
                        text: t("Click into the new password field, then try again.").into(),
                    });
                    cx.notify();
                });
                return;
            }
            let user = value
                .as_ref()
                .and_then(|value| value["user"].as_str())
                .unwrap_or_default()
                .to_owned();
            let saving = cx.background_spawn(async move {
                store.update(Change::Save {
                    id: None,
                    record: Record::Login(Login {
                        origin,
                        username: user,
                        password,
                        totp: None,
                        older_sync_version: false,
                    }),
                })
            });
            let _ = view.update_in(cx, |browser, window, cx| {
                browser.after_saving(
                    tab,
                    saving,
                    t("Strong password filled and saved."),
                    window,
                    cx,
                );
            });
        })
        .detach();
    }

    /// Says how saving went, for a moment.
    fn after_saving(
        &mut self,
        tab: TabId,
        saving: gpui::Task<Result<Vec<crate::private_data::Summary>, String>>,
        done: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        cx.spawn_in(window, async move |view, cx| {
            let text = match saving.await {
                Ok(_) => done.to_owned(),
                Err(error) => format!("The password could not be saved: {error}"),
            };
            let shown = view
                .update(cx, |browser, cx| {
                    browser.sign_in_offer = Some(SignInOffer::Note {
                        tab,
                        text: text.clone(),
                    });
                    cx.notify();
                })
                .is_ok();
            if shown {
                Timer::after(NOTE).await;
                let _ = view.update(cx, |browser, cx| {
                    if matches!(&browser.sign_in_offer, Some(SignInOffer::Note { text: shown, .. }) if *shown == text)
                    {
                        browser.sign_in_offer = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// The bar, for the tab in front.
    pub(super) fn sign_in_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        let offer = self.sign_in_offer.as_ref()?;
        if self.full_agent || self.tabs.active().is_none_or(|tab| tab.id != offer.tab()) {
            return None;
        }
        let button = |id: &'static str, label: &'static str, primary: bool| {
            let button = crate::toolbar::round_button(id, 24., palette, !primary)
                .px(px(12.))
                .w_auto()
                .child(t(label));
            if primary {
                button
                    .bg(rgb(crate::lively::ACCENT))
                    .text_color(rgb(0xffffff))
            } else {
                button
            }
        };
        let close =
            button("sign-in-close", "Not Now", false).on_click(cx.listener(|browser, _, _, cx| {
                browser.sign_in_offer = None;
                cx.notify();
            }));
        let (text, actions): (String, Vec<gpui::Stateful<Div>>) = match offer {
            SignInOffer::Save {
                origin,
                user,
                update,
                ..
            } => {
                let site = origin.trim_start_matches("https://");
                let (question, verb) = save_question(site, user, update.is_some());
                (
                    question,
                    vec![
                        button("sign-in-save", verb, true).on_click(cx.listener(
                            |browser, _, window, cx| browser.save_offered_login(window, cx),
                        )),
                        button("sign-in-never", "Never for This Site", false).on_click(
                            cx.listener(|browser, _, _, cx| browser.never_save_offered(cx)),
                        ),
                        close,
                    ],
                )
            }
            SignInOffer::Generate { .. } => (
                t("Use a strong password Sid makes and saves for this site?").into(),
                vec![
                    button("sign-in-generate", "Use Strong Password", true).on_click(cx.listener(
                        |browser, _, window, cx| browser.use_strong_password(window, cx),
                    )),
                    close,
                ],
            ),
            SignInOffer::Note { text, .. } => (text.clone(), vec![close]),
        };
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
                .child(div().flex_1().min_w_0().truncate().child(text))
                .children(actions),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::offer_for;

    fn saved() -> Vec<(String, String, String)> {
        vec![
            ("1".into(), "ana".into(), "old".into()),
            ("2".into(), String::new(), "strong".into()),
        ]
    }

    #[test]
    fn a_sign_in_is_saved_updated_or_left_alone() {
        assert_eq!(offer_for(&saved(), "ana", "old"), None);
        assert_eq!(offer_for(&saved(), "ana", "new"), Some(Some("1".into())));
        assert_eq!(
            offer_for(&saved(), "ben", "strong"),
            Some(Some("2".into())),
            "a strong password saved without a user gets one"
        );
        assert_eq!(offer_for(&saved(), "ben", "other"), Some(None));
        assert_eq!(offer_for(&[], "", "secret"), Some(None));
    }
}
