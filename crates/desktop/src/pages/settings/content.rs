mod inventory;

use browser_core::{InternalUrl, SitePermission, site_origin};

use super::{PageSnapshot, controls::*};

pub(super) fn site_settings(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let origin = url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "origin")
        .and_then(|(_, value)| site_origin(&value));
    if url.path == "content/site"
        && let Some(origin) = origin
    {
        return inventory::site(snap, &origin);
    }
    let profile = card(&row("Choices of this profile", &snap.profile_name, ""));
    let devices = card(
        &[
            row(
                "Camera",
                "Sites can choose a device when they ask for access.",
                "System default",
            ),
            row(
                "Microphone",
                "Sites can choose a device when they ask for access.",
                "System default",
            ),
        ]
        .concat(),
    );
    let mut defaults: String = [
        ("JavaScript", "javascript", snap.site.javascript),
        ("Images", "images", snap.site.images),
        ("Pop-ups and redirects", "popups", snap.site.popups),
    ]
    .into_iter()
    .map(|(label, key, enabled)| {
        row(
            label,
            "",
            &segment(
                key,
                "content",
                label,
                &[("on", "Allow"), ("off", "Don’t allow")],
                on(enabled),
                snap.guest,
            ),
        )
    })
    .collect();
    defaults.push_str(&row(
        "PDF documents",
        "",
        &segment(
            "pdf",
            "content",
            "PDF documents",
            &[("off", "Open in Sid"), ("on", "Download")],
            on(snap.site.download_pdf),
            false,
        ),
    ));
    let permissions = if snap.guest {
        card(&row(
            "Guest permissions",
            "Browser-wide permission defaults use Chromium’s guest settings.",
            "",
        ))
    } else {
        group("When a site asks", "", &permission_defaults(snap))
    };
    [
        profile,
        devices,
        group("On every page", "", &defaults),
        permissions,
        inventory::exceptions(snap),
        inventory::zoom(snap),
        inventory::all_sites(snap),
    ]
    .concat()
}

fn permission_defaults(snap: &PageSnapshot) -> String {
    SitePermission::ALL.into_iter().map(|(kind, key, label)| {
        let allow = if kind == SitePermission::Sound { "Allow" } else { "Ask" };
        let blocked = snap.site.blocked.contains(&kind);
        let buttons = format!(
            r#"<form class="segment" aria-label="{label}" method="post" action="{}"><!--sid-form-token-->{}<button name="value" value="on" aria-pressed="{}">{allow}</button><button name="value" value="off" aria-pressed="{blocked}">Don’t allow</button></form>"#,
            action("site-default", "content"), hidden("kind", key), !blocked,
        );
        row(label, "", &buttons)
    }).collect()
}
