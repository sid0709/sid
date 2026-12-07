use browser_core::TintColor;

use super::{PageSnapshot, controls::*};

pub(in crate::pages) const PRESETS: &[(&str, &str, &[TintColor])] = &[
    ("sid", "Sid", &[(620, 300)]),
    ("sunset", "Sunset", &[(39, 850), (911, 700), (700, 650)]),
    ("chestnut", "Chestnut", &[(78, 550)]),
    ("mist", "Mist", &[(569, 600)]),
    ("sage", "Sage", &[(306, 300)]),
    ("lilac", "Lilac", &[(750, 500)]),
    ("rose", "Rose", &[(958, 600)]),
    ("graphite", "Graphite", &[(611, 80)]),
    ("midnight", "Midnight", &[(639, 600), (728, 500)]),
];

pub(super) fn card_for(snap: &PageSnapshot) -> String {
    let colors = snap
        .preferences
        .theme_tint
        .as_ref()
        .map(|tint| tint.colors());
    let active = if snap.accent.is_some() {
        None
    } else {
        Some(colors)
    };
    let current = colors
        .filter(|colors| !colors.is_empty())
        .unwrap_or(PRESETS[0].2);
    let swatches: String = PRESETS
        .iter()
        .map(|(id, name, points)| {
            let fill = swatch_fill(points, matches!(*id, "graphite" | "midnight"));
            let pressed = active.is_some_and(|colors| {
                colors.map_or(*id == "sid", |colors| *id != "sid" && colors == *points)
            });
            let name = crate::locale::t(name);
            format!(
                r#"<button class="theme-swatch" name="value" value="{id}" aria-pressed="{pressed}" aria-label="{name}" title="{name}"><span style="background:{fill}"></span></button>"#,
            )
        })
        .collect();
    let reset = if active == Some(None) {
        String::new()
    } else {
        submit("theme-preset", "sid", "appearance", "Reset to default")
    };
    let title = row(
        "Theme",
        "A tint for every window, and light or dark. Changes show as you make them.",
        &reset,
    );
    let modes = segment(
        "theme",
        "appearance",
        "Theme mode",
        &[("system", "System"), ("light", "Light"), ("dark", "Dark")],
        snap.theme.key(),
        false,
    );
    let preset = action("theme-preset", "appearance");
    card(&format!(
        r#"{title}<div class="theme-body"><form class="theme-swatches" method="post" action="{preset}"><!--sid-form-token-->{swatches}</form>{}<div class="theme-mode">{modes}</div></div>"#,
        tint_pad(current),
    ))
}

fn tint_pad(colors: &[TintColor]) -> String {
    let value = serde_json::to_string(colors).unwrap_or_default();
    let action = action("theme-tint", "appearance");
    format!(
        r#"<form class="tint-editor" action="{action}" method="post" data-colors="{}"><!--sid-form-token-->
<input type="hidden" name="value"><div class="tint-pad" aria-label="{}" data-drawn-by-script></div>
<div class="tint-actions"><button type="button" class="icon-button" data-fewer aria-label="{}">{}</button>
<button type="button" class="icon-button" data-more aria-label="{}">{}</button><button class="button" data-apply-tint hidden>{}</button></div></form>"#,
        super::esc(&value),
        Text::Words("Theme colors").html(),
        Text::Words("Use one color fewer").html(),
        icon("minus", 14),
        Text::Words("Blend in another color").html(),
        icon("plus", 14),
        Text::Words("Apply").html(),
    )
}

fn swatch_fill(colors: &[TintColor], dark: bool) -> String {
    let saturation_scale = if dark { 0.45 } else { 0.55 };
    let lightness = if dark { 25 } else { 77 };
    let stops: Vec<_> = colors
        .iter()
        .map(|&(hue, saturation)| {
            format!(
                "hsl({} {}% {lightness}%)",
                f32::from(hue) * 0.36,
                f32::from(saturation) * 0.1 * saturation_scale,
            )
        })
        .collect();
    if stops.len() == 1 {
        stops[0].clone()
    } else {
        format!("linear-gradient(135deg, {})", stops.join(", "))
    }
}

pub(super) fn canvas(snap: &PageSnapshot) -> Option<String> {
    let stops: Vec<_> = snap.preferences.theme_tint.as_ref()?.colors().iter().map(|&(hue, saturation)| {
        let saturation = f32::from(saturation.clamp(300, 900)) * 0.1;
        let hue = f32::from(hue) * 0.36;
        format!("color-mix(in srgb, var(--bg), hsl({hue} {saturation}% var(--tint-lightness)) var(--tint-strength))")
    }).collect();
    match stops.as_slice() {
        [] => None,
        [stop] => Some(stop.clone()),
        _ => Some(format!(
            "linear-gradient(to bottom right, {})",
            stops.join(", ")
        )),
    }
}
