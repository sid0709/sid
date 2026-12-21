//! The chip of the panel's header about the OpenRouter key: the money left on it, or what it spent
//! today where the person turned that off (Settings > You and the Agent).

use design_tokens::Fills;
use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::{
    agent_settings::spend::{Credit, Spend, dollars},
    chrome::KeepsPress,
    hint::hint,
    lively::Palette,
    locale::{phrase, t},
    window::BrowserWindow,
};

/// What the chip is drawn from.
#[derive(Clone, Copy)]
pub(super) struct SpendShown {
    pub spend: Option<Spend>,
    pub credit: Credit,
    /// The chip shows the money left, when it is known.
    pub balance: bool,
}

impl SpendShown {
    /// The chip's words, and whether they say the key cannot be used; none while there is
    /// nothing to say.
    pub(super) fn words(&self) -> Option<(String, bool)> {
        if self.balance {
            match self.credit {
                Credit::Empty => return Some((t("Out of credit").to_owned(), true)),
                Credit::Refused => return Some((t("Key refused").to_owned(), true)),
                Credit::Available(Some(left)) => {
                    return Some((phrase("{} left", &[&dollars(left)]), false));
                }
                Credit::Checking | Credit::Available(None) | Credit::Unreachable => {}
            }
        }
        let spend = self.spend?;
        Some((phrase("{} today", &[&dollars(spend.today)]), false))
    }

    /// What the chip's hint says, a line each.
    fn said(&self, chat: f64) -> Vec<String> {
        let mut said = Vec::new();
        if let Some(spend) = self.spend {
            if let Some(balance) = spend.balance {
                said.push(phrase("{} of OpenRouter credit left", &[&dollars(balance)]));
            }
            if let Some(left) = spend.left {
                said.push(phrase("{} left on this key", &[&dollars(left)]));
            }
            said.push(phrase(
                "Spent on OpenRouter today: {}",
                &[&dollars(spend.today)],
            ));
            said.push(phrase(
                "This week {} · This month {}",
                &[&dollars(spend.week), &dollars(spend.month)],
            ));
        }
        if chat > 0. {
            said.push(phrase("This chat: {}", &[&dollars(chat)]));
        }
        said
    }
}

/// The chip itself. Its hint says the money left, today, the week, the month and what this
/// chat's tasks cost; a press opens OpenRouter's page about it.
pub(super) fn spend_chip(
    shown: &SpendShown,
    words: String,
    out: bool,
    chat: f64,
    browser: &BrowserWindow,
    palette: Palette,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let mut said = shown.said(chat);
    said.push(
        t(if out {
            "Opens your credit on OpenRouter."
        } else {
            "Opens each call and its cost on OpenRouter."
        })
        .to_owned(),
    );
    let ink = if out {
        design_tokens::Tokens::of(palette.dark).error
    } else {
        rgb(palette.ink)
    };
    div()
        .id("sid-spend")
        .flex_none()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .bg(rgb(palette.wash))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(SharedString::from(words))
        .when(browser.popup.is_none(), |chip| {
            chip.tooltip(hint(
                said.join("\n"),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .keeps_press()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_says_the_money_left_unless_that_is_turned_off() {
        let spend = Spend {
            today: 0.42,
            balance: Some(24.5),
            ..Spend::default()
        };
        let shown = |credit, balance| SpendShown {
            spend: Some(spend),
            credit,
            balance,
        };
        let words = |credit, balance| shown(credit, balance).words().unwrap();
        assert_eq!(
            words(Credit::Available(Some(24.5)), true),
            ("$24.50 left".into(), false)
        );
        assert_eq!(words(Credit::Empty, true), ("Out of credit".into(), true));
        assert_eq!(words(Credit::Refused, true), ("Key refused".into(), true));
        assert_eq!(
            words(Credit::Available(None), true),
            ("$0.42 today".into(), false)
        );
        assert_eq!(
            words(Credit::Available(Some(24.5)), false),
            ("$0.42 today".into(), false)
        );
        let nothing = SpendShown {
            spend: None,
            credit: Credit::Checking,
            balance: true,
        };
        assert_eq!(nothing.words(), None);
    }
}
