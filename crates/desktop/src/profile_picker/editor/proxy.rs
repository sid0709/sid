//! The proxy's part of the profile sheet, while Use a proxy is on: its kind, where it is, its login,
//! a paste of all four, and Check, which says the address the profile's pages go out from.

use browser_core::ProxyKind;
use gpui::{Context, Div, Entity, FontWeight, SharedString, Window, div, prelude::*, px, rgb};

use crate::{address_bar::AddressBar, chrome::plain, icons::icon};

use super::super::{
    look::{Look, shadow},
    parts::{Kind, button, label},
};
use super::{ProfilePicker, sheet::input_field};

#[cfg(target_os = "macos")]
const PROXY_FAILS: &str =
    "If the proxy fails, the profile’s pages fail too. The password is kept in the Keychain.";
#[cfg(not(target_os = "macos"))]
const PROXY_FAILS: &str = "If the proxy fails, the profile’s pages fail too. The password is kept in the system’s credential store.";

impl ProfilePicker {
    /// The proxy's kind, where it is, its login, a paste of all four, and Check with what it found.
    pub(super) fn proxy_form(&self, window: &Window, look: Look, cx: &Context<Self>) -> Div {
        let editor = &self.editor;
        let kinds = div()
            .flex()
            .gap(px(2.))
            .p(px(3.))
            .rounded(px(10.))
            .bg(look.grey)
            .children(ProxyKind::ALL.into_iter().enumerate().map(|(index, kind)| {
                let on = kind == editor.kind;
                div()
                    .id(("proxy-kind", index))
                    .h(px(28.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .rounded(px(7.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .when(on, |kind| {
                        kind.bg(look.card)
                            .shadow(vec![shadow(
                                gpui::Rgba {
                                    a: 0.1,
                                    ..rgb(0x000000)
                                },
                                1.,
                                2.,
                            )])
                            .text_color(look.tk.ink)
                    })
                    .when(!on, |kind| kind.text_color(look.tk.ink_secondary))
                    .child(kind.title())
                    .on_click(cx.listener(move |picker, _, _, cx| {
                        picker.editor.kind = kind;
                        cx.notify();
                    }))
            }));
        let labelled = |id: &'static str, title: &'static str, input: &Entity<AddressBar>| {
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(label(title))
                .child(input_field(id, input, window, look, cx))
        };
        let complete = self.typed_proxy(cx).is_complete();
        let ready = complete && !editor.checking;
        let (said, ink, ok) = match (&editor.answer, editor.checking) {
            (_, true) => (
                "Reaching the proxy…".to_owned(),
                look.tk.ink_secondary,
                false,
            ),
            (Some(Ok(exit)), _) => (
                format!(
                    "{} Pages go out from {}, in {} · {} ms",
                    exit.flag(),
                    exit.seen.ip,
                    exit.place(),
                    exit.seen.ms
                ),
                look.open_ink,
                true,
            ),
            (Some(Err(problem)), _) => (problem.clone(), look.danger, false),
            (None, false) if !complete => (
                "Add a host and a port first".to_owned(),
                look.tk.ink_secondary,
                false,
            ),
            (None, false) => ("Not checked yet".to_owned(), look.tk.ink_secondary, false),
        };
        div()
            .pt(px(2.))
            .px(px(16.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().flex().child(kinds))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        labelled("proxy-host", "Host", &editor.host)
                            .flex_grow()
                            .flex_basis(px(0.))
                            .flex_shrink(),
                    )
                    .child(
                        labelled("proxy-port", "Port", &editor.port)
                            .w(px(140.))
                            .flex_none(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        labelled("proxy-user", "User name", &editor.user)
                            .w(px(140.))
                            .flex_none(),
                    )
                    .child(
                        labelled("proxy-password", "Password", &editor.password)
                            .flex_grow()
                            .flex_basis(px(0.))
                            .flex_shrink(),
                    ),
            )
            .child(labelled(
                "proxy-paste",
                "Or paste host:port:user:pass",
                &editor.paste,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        button(
                            "check-proxy",
                            None,
                            if editor.checking {
                                "Checking…"
                            } else {
                                "Check"
                            },
                            Kind::Outline,
                            34.,
                            ready,
                            look,
                        )
                        .when(!ready, |button| button.opacity(0.5))
                        .when(ready, |button| {
                            button.on_click(
                                cx.listener(|picker, _, _, cx| picker.check_typed_proxy(cx)),
                            )
                        }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(ink)
                            .when(ok, |line| line.child(icon("check", 14., plain(ink))))
                            .child(
                                div()
                                    .min_w_0()
                                    .line_clamp(2)
                                    .child(SharedString::from(said)),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.tk.ink_secondary)
                    .child(PROXY_FAILS),
            )
    }
}
