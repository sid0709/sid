mod fill;
mod fill_bar;
mod passwords;

pub(crate) use fill_bar::FillOffer;
pub(crate) use passwords::PasswordAction;

use gpui::{AppContext as _, Context, Window};

use crate::{
    private_data::{Change, Store},
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(super) fn update_private_data(
        &self,
        change: Change,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.private_store() else {
            return;
        };
        let refresh = matches!(change, Change::Refresh);
        let clearing = matches!(change, Change::Clear(_));
        let work = cx.background_spawn(async move { store.update(change) });
        cx.spawn_in(window, async move |view, cx| {
            let result = work.await;
            let _ = view.update_in(cx, |browser, _, _| {
                match result {
                    Ok(rows) => {
                        browser.internal_pages.update_private_rows(rows);
                        if !refresh {
                            if let Some(account) = &browser.account
                                && (browser
                                    .profile
                                    .preferences
                                    .account
                                    .sync
                                    .contains("passwords")
                                    || browser
                                        .profile
                                        .preferences
                                        .account
                                        .sync
                                        .contains("autofill"))
                            {
                                account.nudge_sync();
                            }
                            browser.internal_pages.status(
                                if clearing {
                                    "Selected saved entries cleared."
                                } else {
                                    "Saved entries updated."
                                },
                                false,
                            );
                        }
                    }
                    Err(error) => browser.internal_pages.status(error, true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    pub(crate) fn private_store(&self) -> Option<Store> {
        Some(Store::new(self.session_file.as_ref()?.parent()?))
    }
}
