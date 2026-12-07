mod inventory;

use browser_core::{InternalUrl, SitePermission, site_origin};

use super::{PageSnapshot, controls::*, esc};

pub(super) fn site_settings(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let origin = url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "origin" || key == "site")
        .and_then(|(_, value)| site_origin(&value));
    if let Some(origin) = origin {
        return inventory::site(snap, &origin);
    }
    let profile = card(&row(
        phrase("Choices of the profile {}", &[&snap.profile_name]),
        "Each profile keeps its own site choices.",
        "",
    ));
    // Sites ask before they use a device and choose which one then; whether Sid may use one at
    // all is the system's to say.
    let system = cfg!(any(target_os = "macos", target_os = "windows"));
    let device = |title: &'static str, key: &str| {
        let control = if system {
            submit("system-pane", key, "content", "Open System Settings")
        } else {
            String::new()
        };
        row(
            title,
            "Sites ask before they use it, and choose the device then. Whether Sid may use it at all is set in the system.",
            &control,
        )
    };
    let devices = card(
        &[
            device("Camera", "camera"),
            device("Microphone", "microphone"),
        ]
        .concat(),
    );
    let autoplay = if snap.guest {
        String::new()
    } else {
        card(&row(
            "Block autoplay",
            "Video and sound play only after you click or type on the page. For every profile; applies when Sid starts again.",
            &switch(
                "block-autoplay",
                "content",
                "Block autoplay",
                snap.block_autoplay,
            ),
        ))
    };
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
        "Download saves a PDF to your download folder instead of showing it in the tab.",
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
        card(
            &(row(
                "When a site asks",
                "Ask each time or block without asking. A site with its own choice keeps it.",
                "",
            ) + &permission_defaults(snap)),
        )
    };
    [
        profile,
        devices,
        autoplay,
        card(
            &(row(
                "On every page",
                "What sites may do without asking. A site with its own choice keeps it.",
                "",
            ) + &defaults),
        ),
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
            r#"<form class="segment" aria-label="{}" method="post" action="{}"><!--sid-form-token-->{}<button name="value" value="on" aria-pressed="{}">{}</button><button name="value" value="off" aria-pressed="{blocked}">{}</button></form>"#,
            esc(crate::locale::t(label)), action("site-default", "content"), hidden("kind", key), !blocked,
            esc(crate::locale::t(allow)), esc(crate::locale::t("Don’t allow")),
        );
        row(label, "", &buttons)
    }).collect()
}
