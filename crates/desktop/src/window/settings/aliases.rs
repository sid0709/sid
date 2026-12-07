use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use account::Account;
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{AppContext as _, ClipboardItem, Context, PromptLevel, Window};

use crate::{
    locale::{phrase, t},
    services::alias::{self, Action, Client, List},
    window::{BrowserWindow, page_interaction::PageInteraction},
};

#[derive(Clone, Default)]
pub(crate) struct View {
    pub(crate) endpoint: String,
    pub(crate) signed_in: bool,
    pub(crate) busy: bool,
    pub(crate) list: Option<List>,
}

pub(in crate::window) struct AliasSession {
    account: Weak<Account>,
    endpoint: String,
    client: Arc<Client>,
    list: Option<List>,
    busy: bool,
}

impl AliasSession {
    fn matches(&self, account: &Arc<Account>, endpoint: &str) -> bool {
        self.account.ptr_eq(&Arc::downgrade(account)) && self.endpoint == endpoint
    }
}

impl BrowserWindow {
    fn alias_endpoint(&self) -> Option<String> {
        alias::effective_endpoint(&self.profile.preferences.account.alias_server)
    }

    pub(super) fn alias_view(&self) -> View {
        let account = self.signed_in_account();
        let endpoint = self.alias_endpoint().unwrap_or_default();
        let session = self.aliases.as_ref().filter(|session| {
            account
                .as_ref()
                .is_some_and(|account| session.matches(account, &endpoint))
        });
        View {
            endpoint,
            signed_in: account.is_some(),
            busy: session.is_some_and(|session| session.busy),
            list: session.and_then(|session| session.list.clone()),
        }
    }

    pub(super) fn account_changed_for_aliases(&mut self) {
        if self.aliases.is_some() && self.signed_in_account().is_none() {
            self.aliases = None;
        }
        self.internal_pages.set_aliases(self.alias_view());
    }

    pub(crate) fn can_make_alias(&self) -> bool {
        !self.kind.is_private()
            && !self.full_agent
            && self.signed_in_account().is_some()
            && self.alias_endpoint().is_some()
    }

    fn alias_session(&mut self) -> Option<&mut AliasSession> {
        let account = self.signed_in_account()?;
        let endpoint = self.alias_endpoint()?;
        if self
            .aliases
            .as_ref()
            .is_none_or(|session| !session.matches(&account, &endpoint))
        {
            self.aliases = Some(AliasSession {
                account: Arc::downgrade(&account),
                client: Arc::new(Client::new(endpoint.clone(), account)),
                endpoint,
                list: None,
                busy: false,
            });
        }
        self.aliases.as_mut()
    }

    fn refresh_aliases(&self) {
        self.internal_pages.set_aliases(self.alias_view());
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.address.starts_with("sid://settings/privacy"))
        {
            self.refresh_settings_page();
        }
    }

    pub(super) fn run_alias(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        if let Action::Configure(address) = action {
            let address = address.trim();
            let value = if address.is_empty() {
                Some(String::new())
            } else {
                alias::effective_endpoint(address)
            };
            if let Some(address) = value {
                self.profile.preferences.account.alias_server = address;
                self.aliases = None;
                self.save_profile();
            } else {
                self.internal_pages
                    .status("Enter an HTTPS email alias server address.", true);
            }
            self.refresh_aliases();
            return;
        }
        let Some(session) = self.alias_session() else {
            self.internal_pages
                .status("Set up an email alias server and sign in first.", true);
            self.refresh_aliases();
            return;
        };
        if let Action::Copy(id) = action {
            if let Some(alias) = session
                .list
                .as_ref()
                .and_then(|list| list.aliases.iter().find(|alias| alias.id == id))
            {
                cx.write_to_clipboard(ClipboardItem::new_string(alias.address.clone()));
                self.internal_pages.status("Email alias copied.", false);
                self.refresh_aliases();
            }
            return;
        }
        if session.busy {
            return;
        }
        session.busy = true;
        let client = Arc::clone(&session.client);
        self.refresh_aliases();
        let work_client = Arc::clone(&client);
        let result = cx.background_spawn(async move { work_client.perform(action) });
        cx.spawn_in(window, async move |view, cx| {
            let result = result.await;
            let _ = view.update_in(cx, |browser, _, _| browser.finish_alias(&client, result));
        })
        .detach();
    }

    fn finish_alias(&mut self, client: &Arc<Client>, result: Result<List, alias::Error>) {
        let Some(session) = self
            .aliases
            .as_mut()
            .filter(|session| Arc::ptr_eq(&session.client, client))
        else {
            return;
        };
        session.busy = false;
        match result {
            Ok(list) => session.list = Some(list),
            Err(error) => self.internal_pages.status(error.message(), true),
        }
        self.refresh_aliases();
    }

    pub(crate) fn create_and_fill_alias(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_make_alias() {
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(origin) = crate::private_data::secure_origin(&tab.address) else {
            return;
        };
        let Some(host) = url::Url::parse(&origin)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
        else {
            return;
        };
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab: tab.id,
            address: tab.address.clone(),
        };
        let Some(session) = self.alias_session().filter(|session| !session.busy) else {
            return;
        };
        session.busy = true;
        let client = Arc::clone(&session.client);
        self.close_popup(window, cx);
        let label: String = host.chars().take(64).collect();
        cx.spawn_in(window, async move |_, cx| {
            let result = create_for_page(&page, &client, origin, label, cx).await;
            let _ = page.view.update_in(cx, |browser, window, cx| {
                if let Some(session) = browser
                    .aliases
                    .as_mut()
                    .filter(|session| Arc::ptr_eq(&session.client, &client))
                {
                    session.busy = false;
                    // The next Settings visit refreshes the alias count and returned list.
                    if result.is_ok() {
                        session.list = None;
                    }
                }
                browser.refresh_aliases();
                if let Err(error) = result {
                    let _ = window.prompt(
                        PromptLevel::Warning,
                        t("Email aliases"),
                        Some(t(error)),
                        &[t("OK")],
                        cx,
                    );
                }
            });
        })
        .detach();
    }
}

pub(in crate::window) fn create_label(origin: &str) -> String {
    url::Url::parse(origin)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| phrase("Create a new email alias for {}", &[&host]))
        })
        .unwrap_or_else(|| t("Create a new email alias").to_owned())
}

async fn create_for_page(
    page: &PageInteraction,
    client: &Arc<Client>,
    origin: String,
    label: String,
    cx: &mut gpui::AsyncWindowContext,
) -> Result<(), &'static str> {
    let world = page
        .world(cx)
        .await
        .map_err(|_| "Focus an email field to use an alias.")?;
    let probe = page
        .request(
            PageRequest::Interact(Request::EmailAlias {
                world,
                origin: origin.clone(),
                address: None,
            }),
            Duration::from_secs(4),
            cx,
        )
        .await
        .map_err(|_| "Focus an email field to use an alias.")?;
    if probe
        .pointer("/result/value")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err("Focus an email field to use an alias.");
    }
    let work = Arc::clone(client);
    let alias = cx
        .background_spawn(async move { work.create(&label) })
        .await
        .map_err(alias::Error::message)?;
    let filled = page
        .request(
            PageRequest::Interact(Request::EmailAlias {
                world,
                origin,
                address: Some(alias.address),
            }),
            Duration::from_secs(4),
            cx,
        )
        .await
        .ok();
    if filled
        .as_ref()
        .and_then(|value| value.pointer("/result/value"))
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err("The email field changed. Your new alias is in Settings.");
    }
    Ok(())
}
