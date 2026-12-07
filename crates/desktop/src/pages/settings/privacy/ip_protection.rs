use browser_core::IpProtectionMode;
use proxy_relay::sid::Status;

use super::super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    let view = &snap.ip_protection;
    let settings = &view.settings;
    let mode = row(
        "Protection mode",
        "All browsing traffic is blocked if the relay is unavailable.",
        &segment(
            "ip-protection-mode",
            "privacy",
            "Protection mode",
            &[
                ("off", "Off"),
                ("trackers", "Trackers only"),
                ("all", "All browsing traffic"),
            ],
            settings.mode.key(),
            view.custom_proxy,
        ),
    );
    let requirement = if view.custom_proxy {
        row(
            "Profile proxy is active",
            "Turn off the profile proxy before using IP protection.",
            "",
        )
    } else if !view.signed_in {
        row_link(
            "Sign in to turn on IP protection.",
            "",
            "sid://settings/account",
        )
    } else {
        String::new()
    };
    let fallback = if settings.mode == IpProtectionMode::Trackers {
        row(
            "Connect directly when the relay is unavailable",
            "Known trackers can see your IP address when a direct connection is used.",
            &switch(
                "ip-protection-fallback",
                "privacy",
                "Connect directly when the relay is unavailable",
                settings.direct_on_failure,
            ),
        )
    } else {
        String::new()
    };
    let status = view.status.map_or_else(String::new, |status| {
        let state = match status {
            Status::Idle => "Waiting for a connection",
            Status::NeedToken => "Waiting for a relay token",
            Status::Connected => "Connected to the Sid relay",
            Status::Unavailable => "Could not connect to the Sid relay",
            Status::DirectFallback => "Direct connection in use",
        };
        row(
            "IP protection status",
            state,
            &phrase("{} KB relayed", &[&(view.bytes / 1024)]).html(),
        )
    });
    let address = row(
        "IP protection relay",
        "Use the HTTPS endpoint of the Sid relay.",
        &form(
            "ip-protection-relay",
            "privacy",
            &input("value", "IP protection relay", &view.endpoint, "https://"),
            "Save",
        ),
    );
    group(
        "IP protection",
        "The relay hides your IP address from sites. Its operator can see your IP address and your destination.",
        &[requirement, mode, fallback, status, address].concat(),
    )
}

#[cfg(test)]
mod tests {
    use crate::locale::testing::drawn_in;

    #[test]
    fn tracker_failure_and_relay_usage_are_localized() {
        use browser_core::{IpProtectionMode, Profile};
        use proxy_relay::sid::Status;

        let mut snap =
            crate::pages::snapshot(&Profile::default(), false, "Work", "/tmp/sid", false, false);
        snap.ip_protection.signed_in = true;
        snap.ip_protection.settings.mode = IpProtectionMode::Trackers;
        snap.ip_protection.status = Some(Status::DirectFallback);
        snap.ip_protection.bytes = 2048;
        let (page, words) = drawn_in(true, || super::page(&snap));
        assert!(words.is_empty(), "missing Korean {words:?}");
        assert!(page.contains("2KB 중계됨"));
        assert!(page.contains("직접 연결 사용 중"));
        snap.guest = true;
        assert!(super::page(&snap).is_empty());
    }
}
