//! Settings > Sid Account > Security: end-to-end encryption, which is off while the server keeps a
//! copy of the account key (`sid-server/docs/federated-sign-in.md` 4.12). The switch opens a sheet
//! that says what changes; turning it on asks for a fresh sign-in, which makes a new recovery key.

use design_ui::Value;
use gpui::{AnyElement, Context, prelude::*};

use super::{
    super::{
        Look,
        parts::{card, group, plain, row, switch},
        wire::open_sheet,
    },
    flows::{END_TO_END_OFF, END_TO_END_ON, provider_named},
};
use crate::{
    app::account::View, locale::t, services::sign_in::Provider, window::BrowserWindow,
};

/// The group, once the server has said whether it keeps a copy.
pub(super) fn security(
    view: &View,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let copy = view.key_copy?;
    let (tk, medium) = (look.tk, look.medium);
    let line = if view.password {
        row(
            tk,
            medium,
            t("End-to-end encryption"),
            Some(t("Always on for accounts with a password.").into()),
            vec![Value::new(plain(tk), t("On")).into_any_element()],
        )
    } else {
        let provider = view
            .providers
            .iter()
            .find_map(|name| provider_named(name))
            .unwrap_or(Provider::Google);
        let (sheet, detail) = if copy {
            (
                format!("{END_TO_END_ON}{}", provider.name()),
                t("Off: signing in is enough on a new device, because Sid keeps a copy of your key."),
            )
        } else {
            (
                END_TO_END_OFF.to_owned(),
                t("Only your devices can read your synced data. A new device needs approval from a device that is already signed in, or your recovery key."),
            )
        };
        row(
            tk,
            medium,
            t("End-to-end encryption"),
            Some(detail.into()),
            vec![switch(tk, "account-end-to-end", !copy, open_sheet(cx, sheet)).into_any_element()],
        )
    };
    Some(group(tk, t("Security"), "", card(tk, vec![line])).into_any_element())
}
