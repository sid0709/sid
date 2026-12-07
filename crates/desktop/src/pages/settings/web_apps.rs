//! Settings > Web Apps: the sites the profile opens as apps, each in a window of its own with no
//! tabs or address bar, with a shortcut on this computer. The list is the profile's
//! (`browser_core::web_apps`); the buttons are `WebAppEdit`s.

use browser_core::WebApp;

use super::{PageSnapshot, controls::*, esc};

const BACK: &str = "webapps";

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Web apps are not kept in a private window",
            "Open Settings in a regular window to add or open them.",
            "",
        ));
    }
    let add = row(
        "Add a site as an app",
        "It opens in a window of its own, with no tabs or address bar, and gets a shortcut on this computer. You can also choose Open Site as App from the page menu.",
        &form(
            "webapp-add",
            BACK,
            &(input("name", "Name", "", "Name")
                + &input("address", "Address", "", "https://example.com")),
            "Add",
        ),
    );
    let mut out = card(&add);
    if snap.web_apps.is_empty() {
        out.push_str(&card(&row("No apps yet", "", "")));
    } else {
        let rows: String = snap.web_apps.iter().map(app_row).collect();
        out.push_str(&group("Your apps", "", &rows));
    }
    out.push_str(&card(&row(
        "Links to other sites",
        "A link in an app that goes to another site opens in the browser window of this profile; the app stays where it was. Pages the app opens itself, such as a sign-in window, open over it.",
        "",
    )));
    out
}

fn app_row(app: &WebApp) -> String {
    let rename = format!(
        r#"<form method="post" action="{}"><!--sid-form-token-->{}{}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("webapp-rename", BACK)),
        hidden("id", &app.id),
        input("name", "Name", &app.name, "Name"),
        cancel_button(),
        esc(crate::locale::t("Save")),
    );
    let controls = format!(
        r#"<div class="form-controls">{}{}{}{}</div>"#,
        submit("webapp-open", &app.id, BACK, "Open"),
        sheet("Rename", "Rename this app", "", &rename, Some("pencil")),
        submit("webapp-launcher", &app.id, BACK, "Create shortcut"),
        confirm(
            "webapp-remove",
            &app.id,
            BACK,
            "Remove",
            "Remove this app and its shortcut? The site and its data stay as they are.",
        ),
    );
    row(data(&app.name), data(&app.url), &controls)
}

#[cfg(test)]
mod tests {
    use browser_core::{Profile, web_apps};

    use super::*;

    fn snap(apps: &[(&str, &str)]) -> PageSnapshot {
        let mut profile = Profile::default();
        for (name, address) in apps {
            web_apps::add(&mut profile.web_apps, name, address).unwrap();
        }
        super::super::super::snapshot(&profile, false, "", "", false, true)
    }

    #[test]
    fn a_profile_with_none_offers_to_add_one() {
        let html = page(&snap(&[]));
        assert!(html.contains("apply/webapp-add?back=webapps"));
        assert!(html.contains("No apps yet"));
        assert!(!html.contains("webapp-open"));
    }

    #[test]
    fn every_app_is_drawn_with_its_buttons_and_its_name_is_never_markup() {
        let html = page(&snap(&[
            ("Mail <b>", "https://mail.example.com/"),
            ("Docs", "https://docs.example.org/"),
        ]));
        assert!(html.contains("Mail &lt;b&gt;") && !html.contains("<b>"));
        assert!(html.contains("https://docs.example.org/"));
        for key in [
            "webapp-open",
            "webapp-rename",
            "webapp-launcher",
            "webapp-remove",
        ] {
            assert_eq!(
                html.matches(&format!("apply/{key}?back=webapps")).count(),
                2,
                "{key}"
            );
        }
    }

    #[test]
    fn a_private_window_has_none_of_it() {
        let mut private = snap(&[("Mail", "https://mail.example.com/")]);
        private.guest = true;
        let html = page(&private);
        assert!(html.contains("not kept in a private window"));
        assert!(!html.contains("mail.example.com"));
    }
}
