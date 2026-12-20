//! The card of what the Memory Vault's writer changed after a run (docs/diary-memory-keys.md §5.2): a quiet line for
//! each change, with Undo on a memory it added.

use sid_harness::{memories::writer::How, mission::MemoryLine};

use super::*;

pub(in crate::sidebar) fn remembered(
    memories: &[MemoryLine],
    index: usize,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let rows = memories.iter().map(|line| {
        let label = match (line.how, line.undone) {
            (_, true) => t("Taken back"),
            (How::Added, false) => t("Remembered"),
            (How::Updated, false) => t("Memory updated"),
            (How::Removed, false) => t("Forgotten"),
        };
        let row = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(words(label, 11., 14., palette.muted))
            .child(words(line.text.clone(), 13., 16., palette.ink).font_weight(MEDIUM));
        if !line.can_undo() {
            return row;
        }
        let memory = line.id.clone();
        row.child(
            link(
                SharedString::from(format!("sid-memory-{index}-{}", line.id)),
                t("Undo"),
                palette,
            )
            .on_click(cx.listener(move |browser, _, _, cx| {
                browser.act_on_mission(
                    sid_harness::mission::Intent::Forget {
                        memory: memory.clone(),
                    },
                    cx,
                );
            })),
        )
    });
    card(palette, false).gap(px(10.)).children(rows)
}
