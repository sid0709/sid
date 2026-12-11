//! Tab groups in the strip across the top, as Chrome draws them: each group is one run of tabs
//! behind a label in the group's color, with its name. Pressing the label collapses the group to the
//! label (with how many tabs it holds) or opens it again; its menu (right click) names a new tab in
//! the group, collapsing, the color, renaming, closing and ungrouping. The tabs of a group keep the
//! line of its color under them.

use browser_core::{GroupColor, TabId, Tabs};
use gpui::{
    Context, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful, div, prelude::*, px,
    rgb, rgba,
};

use super::{GAP, VisualTab};
use crate::{chrome::popup::Popup, chrome::tabs::group_tone, window::BrowserWindow};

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
}

impl<'a> Item<'a> {
    pub(super) fn tab(&self) -> Option<&'a VisualTab> {
        match self {
            Item::Tab(slot) => Some(slot),
            Item::Group(_) => None,
        }
    }

    /// How much of the strip a label takes, with its gap; none for a tab.
    pub(super) fn label_width(&self) -> f32 {
        match self {
            Item::Group(label) => label.width + GAP,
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

/// How wide a label is drawn: its name (wider letters for Korean and other wide scripts), its
/// padding, and the count of a collapsed group.
fn label_width(name: &str, collapsed: bool) -> f32 {
    let letters: f32 = name
        .chars()
        .take(16)
        .map(|letter| if letter.is_ascii() { 7.2 } else { 12.5 })
        .sum();
    (22. + letters + if collapsed { 24. } else { 0. }).clamp(30., 170.)
}

pub(super) fn render(label: &Label, cx: &Context<BrowserWindow>) -> Stateful<gpui::Div> {
    let (name, first) = (label.name.clone(), label.first);
    div()
        .id(SharedString::from(format!("tab-group-{}", first.value())))
        .flex_none()
        .h(px(26.))
        .w(px(label.width))
        .mr(px(GAP))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(8.))
        .bg(rgb(group_tone(label.color)))
        .text_color(rgb(0xffffff))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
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
                    .px(px(6.))
                    .rounded_full()
                    .bg(rgba(0xffffff38))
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
        )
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
        assert!(items.iter().map(Item::label_width).sum::<f32>() > 0.);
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
