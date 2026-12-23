//! The files of a chat: those the person handed over with a message, at the right as their words are, and those Sid made,
//! each as a card under his words. And what the cards say here.

use gpui::{Context, Div, div, prelude::*, px, relative};
use sid_harness::{mission::MadeFile, work::Unfit};

use crate::{
    AgentHome,
    files::{FileCard, Press, Says, Told, file_card, small_card},
    home::Shown,
    theme::SfTheme,
};

/// The files that went with the message at line `at` of the mission.
pub(super) fn given(
    mission: &Shown,
    at: usize,
    files: &[MadeFile],
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let key = mission.key;
    let cards = files.iter().enumerate().map(|(nth, file)| {
        let card = small_card(
            format!("fa-given-{key}-{at}-{nth}"),
            file,
            theme.dark,
            says,
        );
        let file = file.clone();
        card.when(!file.path.as_os_str().is_empty(), |card| {
            card.cursor_pointer()
                .hover(move |style| style.border_color(theme.t.hairline_strong))
                .on_click(cx.listener(move |home, _, _, cx| {
                    home.press_file(key, file.clone(), Press::Open, cx);
                }))
        })
    });
    div().w_full().flex().justify_end().child(
        div()
            .max_w(relative(0.88))
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(6.))
            .children(cards),
    )
}

/// The card of the file Sid made at line `at` of the mission.
pub(super) fn made(
    home: &AgentHome,
    mission: &Shown,
    at: usize,
    file: &MadeFile,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let key = mission.key;
    let card = FileCard {
        key: format!("fa-file-{key}-{at}"),
        file,
        told: home.told_of(file),
        dark: theme.dark,
    };
    let of = file.clone();
    // Under Sid's words, as what he shows stands there.
    div()
        .pl(px(32.))
        .child(file_card(card, says, cx, move |home, press, _, cx| {
            home.press_file(key, of.clone(), press, cx);
        }))
}

pub(super) fn says(says: Says<'_>) -> String {
    match says {
        Says::Kind(kind) => kind.to_owned(),
        Says::Attach => "Add files".to_owned(),
        Says::TakeBack => "Take it back".to_owned(),
        Says::Reveal => if cfg!(target_os = "macos") {
            "Show in Finder"
        } else {
            "Show in its folder"
        }
        .to_owned(),
        Says::Save => "Save to Downloads".to_owned(),
        Says::Told(told) => match told {
            Told::Saved => "Saved to Downloads",
            Told::Gone => "This file is no longer there",
            Told::NotSaved => "It could not be saved",
            Told::NotOpened => "It could not be opened",
        }
        .to_owned(),
        Says::Unfit(name, why) => match why {
            Unfit::Gone => format!("“{name}” is no longer there."),
            Unfit::Folder => format!("“{name}” is a folder. Add the files in it."),
            Unfit::Unreadable => format!("“{name}” cannot be read."),
            Unfit::Unkept => format!("“{name}” could not be copied for Sid. Is the disk full?"),
        },
    }
}
