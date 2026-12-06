use browser_core::ProfileIdentity;

use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            phrase("{} session", &[&snap.profile_name]),
            "This window’s browsing data is temporary.",
            "",
        ));
    }
    let mut profiles: String = snap
        .profiles
        .iter()
        .map(|profile| profile_row(profile, snap.profile_id))
        .collect();
    profiles.push_str(&row(
        "Add a profile",
        "A profile starts empty with its own history, bookmarks and sign-ins.",
        &submit("profile-add", "open", "profiles", "Add…"),
    ));
    let manage = [
        row(
            "Manage profiles",
            "The Profiles window can open, rename, recolor and delete profiles.",
            &submit("profiles", "open", "profiles", "Open the Profiles window"),
        ),
        row(
            "Import from Chrome, Edge, Safari or Firefox",
            "Bring browsing data from another browser into a Sid profile.",
            &submit("import-profile", "open", "profiles", "Import…"),
        ),
    ]
    .concat();
    super::transfer::page() + &card(&profiles) + &card(&manage)
}

fn profile_row(profile: &ProfileIdentity, current: Option<u64>) -> String {
    let palette = crate::chrome::popup::toolbar::PROFILE_COLORS;
    let index = profile.color.map_or(profile.id as usize, usize::from);
    let color = palette[index % palette.len()];
    let mut parts = Vec::new();
    if profile.id == 0 {
        parts.push("The agent works in this profile".to_owned());
    }
    if current == Some(profile.id) {
        parts.push("This window".to_owned());
    }
    if let Some(proxy) = &profile.proxy {
        parts.push(format!("Through {}", proxy.summary()));
    }
    let detail = parts.join(" · ");
    let id = profile.id.to_string();
    row(
        &profile.name,
        &detail,
        &format!(
            r#"<div class="form-controls"><span class="profile-mark" style="--profile-color:#{color:06x}"></span>{}{}</div>"#,
            submit("profile-open", &id, "profiles", "Open"),
            submit("profile-edit", &id, "profiles", "Edit…"),
        ),
    )
}
