//! What the Memory Vault's writer changed after a run, as a line of the chat (the app's docs/diary-memory-keys.md
//! §5.2): one quiet line for each change, with Undo on a memory it added.

use gpui::{AnyElement, Context, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use sid_harness::{
    memories::writer::How,
    mission::{Intent, MemoryLine},
};

use super::{
    chat::{bubble, sid_row},
    parts::button,
};
use crate::{AgentHome, theme::SfTheme};

pub(super) fn remembered(
    key: u64,
    memories: &[MemoryLine],
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Option<AnyElement> {
    if memories.is_empty() {
        return None;
    }
    let mut rows = div().flex().flex_col().gap(px(6.));
    for line in memories {
        let label = match (line.how, line.undone) {
            (_, true) => "Taken back:",
            (How::Added, false) => "Remembered:",
            (How::Updated, false) => "Memory updated:",
            (How::Removed, false) => "Forgotten:",
        };
        let id = line.id.clone();
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(13.))
                .text_color(theme.ink2)
                .child(label)
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child(SharedString::from(line.text.clone())),
                )
                .when(line.can_undo(), |row| {
                    row.child(button(
                        SharedString::from(format!("fa-forget-{key}-{}", line.id)),
                        "Undo",
                        false,
                        theme,
                        cx.listener(move |home, _, _, cx| {
                            home.intend(key, Intent::Forget { memory: id.clone() }, cx)
                        }),
                    ))
                }),
        );
    }
    Some(sid_row(theme, bubble(theme).child(rows)).into_any_element())
}
