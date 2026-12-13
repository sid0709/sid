use account::ErrorKind;

use crate::app::account::{Failure, View};

use super::{PageSnapshot, controls::*};

pub(super) const BACK: &str = "account";

pub(super) fn page(snapshot: &PageSnapshot) -> String {
    if snapshot.guest {
        return group(
            "Sid Account",
            "Accounts are available in regular profile windows.",
            "",
        );
    }
    if !snapshot.policy.policy.allows_sync() {
        return group(
            "Sid Account",
            "Your organization has turned off account and sync.",
            "",
        );
    }
    let view = snapshot.account.as_ref();
    let mut page = String::new();
    if let Some(error) = view.and_then(|view| view.error.as_ref()) {
        page.push_str(&group("Account status", "", &row(failure(error), "", "")));
    }
    if view.is_some_and(|view| view.loading) {
        page.push_str(&group(
            "Account status",
            "",
            &row("Contacting the account service…", "", ""),
        ));
    }
    if let Some(view) = view.filter(|view| view.email.is_some()) {
        page.push_str(&super::account_google::deletion(view));
        page.push_str(&super::account_google::requests(view));
        page.push_str(&signed_in(view));
        page.push_str(&received(view));
        page.push_str(&sync_controls(view, &snapshot.preferences.account));
    } else if let Some(pending) = view.and_then(|view| view.pending.as_ref()) {
        page.push_str(&super::account_google::pending(
            pending,
            view.is_some_and(|view| view.password),
        ));
    } else if let Some(signup) = view.and_then(|view| view.signup.as_ref()) {
        page.push_str(&super::account_google::signup(signup));
    } else {
        page.push_str(&signed_out(snapshot.preferences.account.server.as_str()));
    }
    page
}

fn signed_out(saved: &str) -> String {
    let server = if saved.is_empty() {
        option_env!("SID_SERVER_URL").unwrap_or_default()
    } else {
        saved
    };
    let sign_in = auth_fields(server, "current-password");
    let register = auth_fields(server, "new-password")
        + &account_field(
            "invite",
            "Invite code (only if the server asks for one)",
            "text",
            "off",
            "",
            "",
            128,
        );
    let recovery = auth_fields(server, "new-password") + &secret("recovery", "Recovery key", "off");
    let register = authentication_sheet(
        "Create account",
        "Keep the recovery key somewhere safe. It is needed if you forget your password.",
        "account-register",
        &register,
    );
    let recovery = authentication_sheet(
        "Recover account",
        "Enter your recovery key and choose a new password.",
        "account-recover",
        &recovery,
    );
    group(
        "Sign in to Sid",
        "Use an account to connect your devices and choose which data to sync.",
        &(super::account_google::sign_in_row(server)
            + &row(
                "Account credentials",
                "",
                &form("account-login", BACK, &sign_in, "Sign in"),
            )
            + &row("New to Sid?", "", &register)
            + &row("Forgot your password?", "", &recovery)),
    )
}

fn auth_fields(server: &str, password_type: &str) -> String {
    account_field(
        "server",
        "Account server address",
        "url",
        "url",
        server,
        "https://",
        400,
    ) + &account_field("email", "Email address", "email", "username", "", "", 254)
        + &secret("password", "Password", password_type)
        + &account_field(
            "device-name",
            "Device name (optional)",
            "text",
            "off",
            "",
            "",
            60,
        )
}

fn signed_in(view: &View) -> String {
    let sign_out = confirm(
        "account-sign-out",
        "confirm",
        BACK,
        "Sign out",
        "Sign out of Sid on this device?",
    );
    let all = confirm(
        "account-sign-out-everywhere",
        "confirm",
        BACK,
        "Sign out everywhere",
        "Sign out of Sid on all devices?",
    );
    let change = authentication_sheet(
        "Change password",
        "Choose a new password for your Sid account.",
        "account-change-password",
        &(secret("password", "Current password", "current-password")
            + &secret("new-password", "New password", "new-password")),
    );
    let delete = authentication_sheet(
        "Delete account",
        "This permanently deletes your account and its synced data from the server.",
        "account-delete",
        &(hidden("value", "confirm") + &secret("password", "Password", "current-password")),
    );
    // An account made with Google may have no address.
    let name = match view.email.as_deref().filter(|email| !email.is_empty()) {
        Some(email) => data(email),
        None => Text::Words("Sid account"),
    };
    let mut rows = row(name, &view.server, &sign_out);
    if view.pending_recovery {
        rows.push_str(&row(
            "Recovery key",
            "Save this key before closing Sid.",
            &submit("account-show-recovery", "show", BACK, "Show recovery key"),
        ));
    }
    if view.password {
        rows.push_str(&row("Account password", "", &change));
    }
    rows.push_str(&row("All signed-in devices", "", &all));
    rows.push_str(&super::account_google::signed_in_rows(view));
    if view.password {
        rows.push_str(&row("Permanently delete your Sid account", "", &delete));
    }

    let mut devices = row(
        "Device list",
        "",
        &submit("account-refresh-devices", "refresh", BACK, "Refresh"),
    );
    if view.devices.is_empty() {
        devices.push_str(&row("No devices to show yet.", "", ""));
    }
    for device in &view.devices {
        let device_time = device_time(device.last_seen_at);
        let detail = phrase("Last active {} · {}", &[&device_time, &device.platform]);
        let control = if device.current {
            "This device".into_text().html()
        } else {
            confirm(
                "account-remove-device",
                &device.id,
                BACK,
                "Remove device",
                "Sign this device out and remove its synced tabs?",
            )
        };
        devices.push_str(&row(data(&device.name), detail, &control));
    }
    group("Signed in to Sid", "", &rows) + &group("Devices", "", &devices)
}

fn sync_controls(view: &View, choices: &browser_core::AccountPreferences) -> String {
    if view.email.is_none() {
        return String::new();
    }
    // Chrome's "Manage what you sync": while everything syncs, the switches only show it.
    let mode = if choices.sync_everything {
        "everything"
    } else {
        "customize"
    };
    let modes = [
        ("everything", "Sync everything"),
        ("customize", "Customize sync"),
    ];
    let manage = "Manage what you sync";
    let mut rows = row(
        manage,
        "",
        &segment("account-sync-mode", BACK, manage, &modes, mode, false),
    );
    for &(collection, label) in crate::app::account::sync::CHOICES {
        let key = format!("account-sync-{}", collection.name());
        let enabled = choices.syncs(collection.name());
        let detail = if collection == account::Collection::Passwords {
            "When enabled, saved passwords and their verification codes sync to your signed-in devices."
        } else {
            ""
        };
        let control = if choices.sync_everything {
            locked_switch(label, enabled)
        } else {
            switch(&key, BACK, label, enabled)
        };
        rows.push_str(&row(label, detail, &control));
    }
    let status = if view.syncing {
        Text::Words("Syncing…")
    } else if let Some(time) = view.last_sync {
        phrase("Last synced {}", &[&device_time(time)])
    } else {
        Text::Words("No sync has completed yet.")
    };
    let sync_now = if !choices.syncs_anything() || view.syncing {
        String::new()
    } else {
        submit("account-sync-now", "sync", BACK, "Sync now")
    };
    rows.push_str(&row("Sync status", status, &sync_now));
    if let Some(error) = view.sync_error.as_ref() {
        rows.push_str(&row("Last sync error", failure(error), ""));
    }
    if choices.syncs("extensions") {
        for id in &view.extensions_to_install {
            let href = format!("https://chromewebstore.google.com/detail/{id}");
            rows.push_str(&row_link(
                "Install extension on this device",
                data(id),
                &href,
            ));
        }
    }
    if choices.syncs("tabs") && !view.other_tabs.is_empty() {
        let mut devices = String::new();
        for device in &view.other_tabs {
            let mut items = row(
                "Open tabs",
                "",
                &submit("account-open-device-tabs", &device.id, BACK, "Open all"),
            );
            for (index, window) in device.windows.iter().enumerate() {
                let mut pages = String::new();
                for tab in &window.tabs {
                    let host = browser_core::shield_host(&tab.url).unwrap_or_default();
                    let url = super::esc(&tab.url);
                    pages.push_str(&format!(
                        r#"<a class="row row-link" href="{url}" target="_blank" rel="noopener">{}</a>"#,
                        description(data(&tab.title), data(&host))
                    ));
                }
                if device.windows.len() > 1 || !window.name.is_empty() {
                    let label = if window.name.is_empty() {
                        phrase("Window {}", &[&(index + 1)])
                    } else {
                        data(&window.name)
                    };
                    items.push_str(&group(label, "", &pages));
                } else {
                    items.push_str(&pages);
                }
            }
            devices.push_str(&group(data(&device.name), "", &items));
        }
        rows.push_str(&group("Tabs from other devices", "", &devices));
    }
    group(
        "Encrypted sync",
        "Choose what Sid shares with your signed-in devices. It is encrypted on this device before it syncs.",
        &rows,
    )
}

fn received(view: &View) -> String {
    if view.inbox.is_empty() {
        return String::new();
    }
    let mut rows = String::new();
    for message in &view.inbox {
        let tab = &message.tab;
        let host = browser_core::shield_host(&tab.url).unwrap_or_default();
        let mut actions = submit("account-inbox-open", &tab.id, BACK, "Open");
        if !message.acted {
            actions.push_str(&submit("account-inbox-dismiss", &tab.id, BACK, "Dismiss"));
        }
        rows.push_str(&row(data(&tab.title), data(&host), &actions));
    }
    group("Received tabs", "", &rows)
}

fn authentication_sheet(
    title: &'static str,
    description: &'static str,
    operation: &str,
    fields: &str,
) -> String {
    sheet(
        title,
        title,
        description,
        &(form(operation, BACK, fields, title)
            + &format!(r#"<div class="sheet-actions">{}</div>"#, cancel_button())),
        None,
    )
}

pub(super) fn secret(name: &str, label: &'static str, autocomplete: &str) -> String {
    account_field(name, label, "password", autocomplete, "", "", 1024)
}

pub(super) fn account_field(
    name: &str,
    label: &'static str,
    kind: &str,
    autocomplete: &str,
    value: &str,
    placeholder: &str,
    max: usize,
) -> String {
    let label = label.into_text().html();
    // The device name and the invite code may stay empty: the label of each says so.
    let required = if name == "device-name" || name == "invite" {
        ""
    } else {
        " required"
    };
    format!(
        r#"<label class="field-label">{label}<input class="field" type="{kind}" name="{name}" autocomplete="{autocomplete}" value="{}" placeholder="{}" maxlength="{max}"{required} spellcheck="false"></label>"#,
        super::esc(value),
        super::esc(placeholder),
    )
}

pub(super) fn device_time(seconds: u64) -> String {
    let Some(time) = i64::try_from(seconds)
        .ok()
        .and_then(|seconds| time::OffsetDateTime::from_unix_timestamp(seconds).ok())
    else {
        return String::new();
    };
    let local = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let time = time.to_offset(local);
    format!("{} {:02}:{:02}", time.date(), time.hour(), time.minute())
}

fn failure(failure: &Failure) -> Text<'static> {
    let Failure::Account { kind, retry_after } = failure else {
        return Text::Words(match failure {
            Failure::LocalSync => "Sid couldn’t save the local sync state.",
            _ => "Sid couldn’t access the system credential store.",
        });
    };
    let text = match kind {
        ErrorKind::InvalidCredentials => "Check your email and password or recovery key.",
        ErrorKind::Locked | ErrorKind::RateLimited => {
            return if let Some(seconds) = retry_after {
                phrase("Too many attempts. Try again in {} seconds.", &[seconds])
            } else {
                Text::Words("Too many attempts. Try again later.")
            };
        }
        ErrorKind::EmailTaken => "An account already uses that email address.",
        ErrorKind::RegistrationClosed => {
            "This account server is closed to new accounts, or the invite code is wrong."
        }
        ErrorKind::QuotaExceeded => "Your account’s sync storage is full.",
        ErrorKind::SignedOut => "This device was signed out. Sign in again to continue.",
        ErrorKind::EmailUnverified => "Verify your email address to continue.",
        ErrorKind::Offline => "Sid couldn’t reach the account server.",
        ErrorKind::ClockSkew => "Check the date and time on this device.",
        ErrorKind::Invalid => "Check the account details and try again.",
        ErrorKind::Protocol => "This build of Sid couldn’t use the account server’s response.",
        ErrorKind::Store => "Sid couldn’t access the system credential store.",
        ErrorKind::Server => "The account server couldn’t complete the request. Try again later.",
    };
    Text::Words(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockout_time_and_bad_passwords_have_safe_feedback() {
        let failure = |kind, retry_after| Failure::Account { kind, retry_after };
        assert_eq!(
            super::failure(&failure(ErrorKind::Locked, Some(7))).plain(),
            "Too many attempts. Try again in 7 seconds."
        );
        assert_eq!(
            super::failure(&failure(ErrorKind::InvalidCredentials, None)).plain(),
            "Check your email and password or recovery key."
        );
    }

    #[test]
    fn signed_in_account_draws_in_english_and_korean() {
        let mut profile = browser_core::Profile::default();
        profile.preferences.account.sync.insert("passwords".into());
        let mut snap = super::super::super::snapshot(&profile, false, "Profile", "", false, true);
        snap.account = Some(View {
            email: Some("tester@example.org".into()),
            server: "https://sync.example.org".into(),
            devices: vec![account::DeviceEntry {
                id: "d1".into(),
                name: "Laptop".into(),
                platform: "macOS".into(),
                public_key: [0; 32],
                created_at: 0,
                last_seen_at: 1_800_000_000,
                current: false,
                verified: true,
            }],
            pending_recovery: true,
            password: true,
            ..View::default()
        });
        let (english, _) = crate::locale::testing::drawn_in(false, || page(&snap));
        let (korean, missing) = crate::locale::testing::drawn_in(true, || page(&snap));
        assert!(missing.is_empty(), "missing Korean for {missing:?}");
        assert!(english.contains("Encrypted sync") && english.contains("Customize sync"));
        assert!(korean.contains("암호화된 동기화") && korean.contains("동기화할 항목 관리"));
        assert!(korean.contains("tester@example.org") && korean.contains("Laptop"));
    }

    #[test]
    fn sync_everything_locks_every_switch_on_and_customize_frees_them() {
        let view = View {
            email: Some("tester@example.org".into()),
            ..View::default()
        };
        let mut choices = browser_core::AccountPreferences::default();
        crate::app::account::sync::choose_everything(&mut choices, true);
        let html = sync_controls(&view, &choices);
        let count = crate::app::account::sync::CHOICES.len();
        assert!(html.contains(r#"value="everything" aria-pressed="true""#));
        assert_eq!(
            html.matches(r#"aria-checked="true" disabled"#).count(),
            count
        );
        assert!(!html.contains("account-sync-passwords"));

        crate::app::account::sync::choose_everything(&mut choices, false);
        choices.sync.remove("passwords");
        let html = sync_controls(&view, &choices);
        assert!(html.contains(r#"value="customize" aria-pressed="true""#));
        assert_eq!(html.matches(" disabled").count(), 0);
        assert!(html.contains("account-sync-passwords?back=account"));
        assert_eq!(html.matches(r#"aria-checked="true""#).count(), count - 1);
    }

    #[test]
    fn recovery_and_passwords_are_posted_and_absent_from_the_address() {
        let html = signed_out("https://example.org");
        assert!(
            html.contains(
                r#"method="post" action="sid://settings/apply/account-login?back=account""#
            )
        );
        assert!(html.contains(r#"type="password" name="password""#));
        assert!(html.contains("<!--sid-form-token-->"));
    }
}
