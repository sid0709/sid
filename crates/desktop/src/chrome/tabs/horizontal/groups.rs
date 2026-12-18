//! Tab groups in the strip across the top, as the canvas draws them: each group is one run of tabs
//! behind a label, a chip in the group's tray with its name in the group's ink. Pressing the label
//! collapses the group to the label (with how many tabs it holds) or opens it again; its menu (right
//! click) names a new tab in the group, collapsing, the color, renaming, closing and ungrouping.
//! The tabs of a group keep a line of its color under them, which starts at the label.

use browser_core::{GroupColor, TabId, Tabs};
use design_tokens::{Fills, strip};
use gpui::{
    Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, div, prelude::*, px,
};

use super::VisualTab;
use crate::{chrome::popup::Popup, chrome::tabs::hue, window::BrowserWindow};

/// The label of a group in the strip.
pub(super) struct Label {
    pub name: String,
    pub color: GroupColor,
    pub collapsed: bool,
    /// The group's tabs in this run, the ones closing left out.
    pub count: usize,
    /// Its first tab, which the group's menu is asked for by.
    pub first: TabId,
    pub width: f32,
}

/// What the strip shows, in order.
pub(super) enum Item<'a> {
    Group(Label),
    Tab(&'a VisualTab),
    /// A line between the pinned tabs and the others.
    Divider,
}

/// A label's margins: 6 px before it and 4 px after.
const LABEL_MARGIN: f32 = 10.;
/// What a divider takes: its line and 4 px each side.
pub(super) const DIVIDER_ROOM: f32 = 9.;

impl<'a> Item<'a> {
    pub(super) fn tab(&self) -> Option<&'a VisualTab> {
        match self {
            Item::Tab(slot) => Some(slot),
            Item::Group(_) | Item::Divider => None,
        }
    }

    /// How much of the strip what is not a tab takes; none for a tab.
    pub(super) fn room(&self) -> f32 {
        match self {
            Item::Group(label) => label.width + LABEL_MARGIN,
            Item::Divider => DIVIDER_ROOM,
            Item::Tab(_) => 0.,
        }
    }
}

/// The pinned tabs, then the others, each run of a group behind its label. A collapsed group shows
/// only its label, and the tab in front when that is one of its tabs.
pub(super) fn layout<'a>(
    pinned: &[&'a VisualTab],
    pages: &[&'a VisualTab],
    tabs: &Tabs,
) -> Vec<Item<'a>> {
    let mut items: Vec<Item<'a>> = pinned.iter().map(|slot| Item::Tab(slot)).collect();
    items.extend((!pinned.is_empty() && !pages.is_empty()).then_some(Item::Divider));
    let mut index = 0;
    while index < pages.len() {
        let slot = pages[index];
        let Some(name) = slot.tab.group.as_deref() else {
            items.push(Item::Tab(slot));
            index += 1;
            continue;
        };
        let run: Vec<&'a VisualTab> = pages[index..]
            .iter()
            .take_while(|member| member.tab.group.as_deref() == Some(name))
            .copied()
            .collect();
        let collapsed = tabs.group_collapsed(name);
        items.push(Item::Group(Label {
            name: name.to_owned(),
            color: slot.tab.group_color,
            collapsed,
            count: run.iter().filter(|member| !member.closing).count(),
            first: slot.tab.id,
            width: label_width(name, collapsed),
        }));
        items.extend(
            run.iter()
                .filter(|member| !collapsed || member.selected)
                .map(|member| Item::Tab(member)),
        );
        index += run.len();
    }
    items
}

/// About how wide `text` is drawn at the strip's size: its first `take` letters.
pub(super) fn estimate(text: &str, take: usize) -> f32 {
    crate::chrome::text_width(&text.chars().take(take).collect::<String>(), 13.)
}

/// How wide a label is drawn: its name, its padding, and the count of a collapsed group.
fn label_width(name: &str, collapsed: bool) -> f32 {
    (18. + estimate(name, 16) + if collapsed { 28. } else { 0. }).clamp(30., 170.)
}

/// The label of a group: a chip in the group's tray, and the start of the line under its tabs. The
/// line is the strip's, so it is drawn by a part that is as tall as the strip.
pub(super) fn render(label: &Label, dark: bool, cx: &Context<BrowserWindow>) -> Div {
    let (name, first) = (label.name.clone(), label.first);
    let tone = hue(label.color).tone(dark);
    let fills = Fills::of(dark);
    let chip = div()
        .id(SharedString::from(format!("tab-group-{}", first.value())))
        .flex_none()
        .h(strip::LABEL_HEIGHT)
        .w(px(label.width))
        .px(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(strip::LABEL_RADIUS)
        .bg(tone.tray)
        .text_color(tone.ink)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|style| style.opacity(0.85))
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(label.name.clone())),
        )
        .when(label.collapsed, |chip| {
            chip.child(
                div()
                    .flex_none()
                    .h(px(16.))
                    .min_w(px(16.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(fills.group_count)
                    .text_size(px(11.))
                    .child(SharedString::from(label.count.to_string())),
            )
        })
        .on_click(cx.listener(move |view, _, _, cx| {
            view.tabs.toggle_group(&name);
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                // The strip's own menu is not the group's.
                cx.stop_propagation();
                view.show_context(Popup::GroupMenu(first), event.position, window, cx);
            }),
        );
    div()
        .relative()
        .flex_none()
        .h_full()
        .w(px(label.width + LABEL_MARGIN))
        .pl(px(6.))
        .flex()
        .items_center()
        .child(
            div()
                .absolute()
                .left(px(4.))
                .right(px(0.))
                .bottom(px(0.))
                .h(strip::GROUP_LINE)
                .rounded_tl(px(2.))
                .rounded_tr(px(2.))
                .bg(tone.icon)
                .opacity(0.55),
        )
        .child(chip)
}

#[cfg(test)]
mod tests {
    use browser_core::{GroupColor, Tabs};

    use super::*;
    use crate::chrome::tabs::TabTransitions;

    #[test]
    fn each_group_is_one_label_before_its_tabs_and_a_collapsed_one_hides_them() {
        let mut tabs = Tabs::default();
        let alone = tabs.open("https://a.example/".into());
        let first = tabs.open("https://b.example/".into());
        let second = tabs.open("https://c.example/".into());
        let front = tabs.open("https://d.example/".into());
        assert!(tabs.group_tabs(&[first, second], "Trip", GroupColor::Green));
        let mut transitions = TabTransitions::default();
        transitions.sync(&tabs);
        let pages: Vec<&VisualTab> = transitions.iter().collect();
        let shape = |items: &[Item<'_>]| -> Vec<String> {
            items
                .iter()
                .map(|item| match item {
                    Item::Group(label) => format!("[{} {}]", label.name, label.count),
                    Item::Tab(slot) => slot.tab.id.value().to_string(),
                    Item::Divider => "|".to_owned(),
                })
                .collect()
        };
        let items = layout(&[], &pages, &tabs);
        let ids = |ids: &[TabId]| {
            ids.iter()
                .map(|id| id.value().to_string())
                .collect::<Vec<_>>()
        };
        let mut expected = ids(&[alone]);
        expected.push("[Trip 2]".into());
        expected.extend(ids(&[first, second, front]));
        assert_eq!(shape(&items), expected);
        // Collapsed, the group is its label alone (the tab in front, `front`, is not in it).
        tabs.toggle_group("Trip");
        let items = layout(&[], &pages, &tabs);
        let mut expected = ids(&[alone]);
        expected.push("[Trip 2]".into());
        expected.extend(ids(&[front]));
        assert_eq!(shape(&items), expected);
        assert!(items.iter().map(Item::room).sum::<f32>() > 0.);
    }

    #[test]
    fn a_label_is_as_wide_as_its_name_within_bounds() {
        assert!(label_width("Work", false) < label_width("Research papers", false));
        assert!(label_width("여행", false) > label_width("ab", false));
        assert!(label_width("Work", true) > label_width("Work", false));
        // A long name is cut: the label grows no further.
        assert_eq!(
            label_width(&"x".repeat(80), true),
            label_width(&"x".repeat(16), true)
        );
        assert!(label_width(&"가".repeat(80), true) <= 170.);
    }
}
