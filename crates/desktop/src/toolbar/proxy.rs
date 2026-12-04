//! Beside the address, in a window of a profile with a proxy: the flag and the address
//! sites see, amber when the proxy does not answer. Nothing for a profile without one.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, Div, FontWeight, SharedString, Stateful,
    TextRun, Transformation, Window, canvas, div, percentage, prelude::*, px, rgb,
};

use crate::{
    app::{self, proxy::ProxyStore},
    chrome::popup::Popup,
    controls::{self, Tones},
    hint::hint,
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

/// The chip's text gets no wider than this; a longer host is cut short.
const WIDEST_TEXT: f32 = 200.;

pub(super) struct Chip {
    pub(super) width: f32,
    pub(super) element: Stateful<Div>,
}

pub(super) fn chip(
    browser: &BrowserWindow,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Option<Chip> {
    let id = browser.kind.network();
    let proxy = app::directory(cx).get(id)?.proxy.as_ref()?;
    let store = cx.global::<ProxyStore>();
    let tones = Tones::of(palette);
    let exit = store.exit(id);
    let problem = store.problem(id);
    let checking = store.checking(id);
    // The proxy answered this run: pages go out through it.
    let working = problem.is_none() && !checking && store.verified(id);

    let (lead, lead_width): (AnyElement, f32) = if checking {
        (spinner(tones), 12.)
    } else if problem.is_some() {
        (
            icon("warning-fill", 13., tones.amber).into_any_element(),
            13.,
        )
    } else if let Some(exit) = exit {
        (div().flex_none().child(exit.flag()).into_any_element(), 17.)
    } else {
        (
            icon("network", 13., tones.ink_secondary).into_any_element(),
            13.,
        )
    };
    let label: SharedString = exit
        .map_or_else(|| proxy.host.clone(), |exit| exit.seen.ip.clone())
        .into();
    let font = controls::digits(FontWeight::MEDIUM);
    let run = TextRun {
        len: label.len(),
        font: font.clone(),
        color: rgb(tones.ink).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text_width = window
        .text_system()
        .shape_line(label.clone(), px(11.), &[run], None)
        .width
        .to_f64() as f32;
    let text_width = text_width.ceil().min(WIDEST_TEXT);
    let check_width = if working { 15. } else { 0. };
    let width = (12. + lead_width + 4. + text_width + check_width).max(32.);

    let mut tip = problem.map(str::to_owned).unwrap_or_else(|| match exit {
        Some(exit) => format!(
            "{}Through {}: {}, {}",
            if working { "Working. " } else { "" },
            proxy.summary(),
            exit.seen.ip,
            exit.place()
        ),
        None => format!("Through {}", proxy.summary()),
    });
    tip.truncate(tip.trim_end().len());

    let drawn = browser.proxy_chip.clone();
    let element = div()
        .id("proxy-chip")
        .relative()
        .flex_none()
        .h(px(32.))
        .w(px(width))
        .px(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.))
        .rounded_full()
        .text_size(px(13.))
        .line_height(px(16.))
        .text_color(rgb(tones.ink_secondary))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(tones.hover)))
        .active(move |style| style.bg(rgb(tones.pressed)))
        .child(
            canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .inset_0()
                .size_full(),
        )
        .child(lead)
        .child(
            div()
                .w(px(text_width))
                .truncate()
                .font(font)
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(rgb(if problem.is_some() {
                    tones.amber
                } else {
                    tones.ink_secondary
                }))
                .child(label),
        )
        .when(working, |chip| {
            chip.child(icon("check-circle-fill", 11., tones.mint).flex_none())
        })
        .when(browser.popup.is_none(), |chip| {
            chip.tooltip(hint(tip, browser.viewport.overlay_cell(), tones.dark))
        })
        .on_click(cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Proxy, window, cx)));
    Some(Chip { width, element })
}

/// The Mac's mini spinner, turning.
fn spinner(tones: Tones) -> AnyElement {
    icon("spinner", 12., tones.ink_secondary)
        .flex_none()
        .with_animation(
            "proxy-checking",
            Animation::new(Duration::from_secs(1)).repeat(),
            |spinner, turn| spinner.with_transformation(Transformation::rotate(percentage(turn))),
        )
        .into_any_element()
}
