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

use super::{VisualTab, layout::Span, pair::pair_hover};
use crate::chrome::tabs::transitions::partner_at;
use crate::{
    chrome::{plain, popup::Popup, tabs::hue},
    icons::icon,
    window::BrowserWindow,
};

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

/// What the tabs' scroll area shows, in order.
pub(super) enum Item<'a> {
    Group(Label),
    Tab(&'a VisualTab),
    /// The two tabs of a split view, the left pane's first: one tab of the strip, as wide as any
    /// other, drawn in two halves (`pair.rs`).
    Pair(&'a VisualTab, &'a VisualTab),
    /// The group's end: the canvas pads a group by 2 px on each side.
    Tail,
}

/// What a label takes besides itself, as the canvas has it: before it the group's 2 px, then 6 px
/// of margin, and after it 4 px of margin and the 2 px between the parts of the group.
const LABEL_MARGIN: f32 = 2. + 6. + 4. + 2.;
/// What lies before a label, which the line under the group starts 2 px short of.
const LABEL_LEAD: f32 = 2. + 6.;
/// What the end of a group takes.
pub(super) const TAIL_ROOM: f32 = 2.;
/// What a divider takes: its line and 4 px each side.
pub(super) const DIVIDER_ROOM: f32 = 9.;

impl<'a> Item<'a> {
    /// What `measure` takes of it, when it is a tab: the two tabs of a split view are one.
    pub(super) fn span(&self) -> Option<Span> {
        match self {
            Item::Tab(slot) => Some(Span::of(slot)),
            Item::Pair(left, right) => Some(Span::of_pair(left, right)),
            Item::Group(_) | Item::Tail => None,
        }
    }

    /// The tab that is first in it, when it is a tab or two.
    pub(super) fn lead(&self) -> Option<&'a VisualTab> {
        match self {
            Item::Tab(slot) | Item::Pair(slot, _) => Some(slot),
            Item::Group(_) | Item::Tail => None,
        }
    }

    /// Whether it is a tab or two, and one of them is in front.
    pub(super) fn in_front(&self) -> bool {
        match self {
            Item::Tab(slot) => slot.selected,
            Item::Pair(left, right) => left.selected || right.selected,
            Item::Group(_) | Item::Tail => false,
        }
    }

    /// The name hovering it is told by, when it is a tab or two.
    pub(super) fn hover_group(&self) -> Option<SharedString> {
        match self {
            Item::Tab(slot) => Some(super::super::tab_hover(slot.tab.id)),
            Item::Pair(left, _) => Some(pair_hover(left.tab.id)),
            Item::Group(_) | Item::Tail => None,
        }
    }

    /// How much of the strip what is not a tab takes; none for a tab.
    pub(super) fn room(&self) -> f32 {
        match self {
            Item::Group(label) => label.width + LABEL_MARGIN,
            Item::Tail => TAIL_ROOM,
            Item::Tab(_) | Item::Pair(..) => 0.,
        }
    }
}

/// A tab of the strip: one tab, or the two tabs of a split view, which are one.
#[derive(Clone, Copy)]
enum Unit<'a> {
    One(&'a VisualTab),
    Two(&'a VisualTab, &'a VisualTab),
}

impl<'a> Unit<'a> {
    fn lead(self) -> &'a VisualTab {
        match self {
            Unit::One(slot) | Unit::Two(slot, _) => slot,
        }
    }

    fn selected(self) -> bool {
        match self {
            Unit::One(slot) => slot.selected,
            Unit::Two(left, right) => left.selected || right.selected,
        }
    }

    /// How many tabs of the window it is, those on their way out left out.
    fn live(self) -> usize {
        match self {
            Unit::One(slot) => usize::from(!slot.closing),
            Unit::Two(..) => 2,
        }
    }

    fn item(self) -> Item<'a> {
        match self {
            Unit::One(slot) => Item::Tab(slot),
            Unit::Two(left, right) => Item::Pair(left, right),
        }
    }
}

/// The tabs that are not pinned as the strip draws them: the two tabs of a split view, which stand
/// next to each other (a tab on its way out between them is drawn after them), are one.
fn units<'a>(pages: &[&'a VisualTab], tabs: &Tabs) -> Vec<Unit<'a>> {
    let mut units = Vec::with_capacity(pages.len());
    let mut index = 0;
    while index < pages.len() {
        let slot = pages[index];
        match partner_at(pages, index, tabs) {
            Some(at) => {
                units.push(Unit::Two(slot, pages[at]));
                units.extend(pages[index + 1..at].iter().map(|gone| Unit::One(gone)));
                index = at + 1;
            }
            None => {
                units.push(Unit::One(slot));
                index += 1;
            }
        }
    }
    units
}

/// The tabs that are not pinned, each run of a group behind its label and before its end. A
/// collapsed group shows only its label, and the tab in front when that is one of its tabs.
pub(super) fn layout<'a>(pages: &[&'a VisualTab], tabs: &Tabs) -> Vec<Item<'a>> {
    let units = units(pages, tabs);
    let mut items: Vec<Item<'a>> = Vec::new();
    let mut index = 0;
    while index < units.len() {
        let unit = units[index];
        let slot = unit.lead();
        let Some(name) = slot.tab.group.as_deref() else {
            items.push(unit.item());
            index += 1;
            continue;
        };
        let run: Vec<Unit<'a>> = units[index..]
            .iter()
            .take_while(|member| member.lead().tab.group.as_deref() == Some(name))
            .copied()
            .collect();
        let collapsed = tabs.group_collapsed(name);
        let count = run.iter().map(|member| member.live()).sum();
        items.push(Item::Group(Label {
            name: name.to_owned(),
            color: slot.tab.group_color,
            collapsed,
            count,
            first: slot.tab.id,
            width: label_width(name, collapsed, count),
        }));
        items.extend(
            run.iter()
                .filter(|member| !collapsed || member.selected())
                .map(|member| member.item()),
        );
        items.push(Item::Tail);
        index += run.len();
    }
    items
}

/// About how wide `text` is drawn at the strip's size: its first `take` letters.
pub(super) fn estimate(text: &str, take: usize) -> f32 {
    crate::chrome::text_width(&text.chars().take(take).collect::<String>(), 13.)
}

/// The most of a label that its name takes.
const NAME_MAX: f32 = 130.;

/// How wide the name of a label is drawn at most: the first of its letters, cut at `NAME_MAX`.
fn name_box(name: &str) -> f32 {
    estimate(name, 16).min(NAME_MAX)
}

/// How wide the count of a folded group is: 16 px at the least, and 4 px each side of its digits.
fn count_width(count: usize) -> f32 {
    (8. + 6.5 * count.to_string().len() as f32).max(16.)
}

/// How wide a label is drawn, as the canvas builds it: 9 px, the folder and the 6 px after it, the
/// name, and for a folded group 6 px and its count, then 9 px.
fn label_width(name: &str, collapsed: bool, count: usize) -> f32 {
    18. + strip::LABEL_FOLDER
        + 6.
        + name_box(name)
        + if collapsed {
            6. + count_width(count)
        } else {
            0.
        }
}

/// The label of a group: a chip in the group's tray, and the start of the line under its tabs. The
/// line is the strip's, so it is drawn by a part that is as tall as the strip.
pub(super) fn render(
    label: &Label,
    rects: &crate::window::tab_drag::TabRects,
    onto: bool,
    dark: bool,
    cx: &Context<BrowserWindow>,
) -> Div {
    let (name, first) = (label.name.clone(), label.first);
    let tone = hue(label.color).tone(dark);
    let fills = Fills::of(dark);
    let chip = div()
        .id(SharedString::from(format!("tab-group-{}", first.value())))
        .relative()
        // Tabs dragged onto the label go into the group.
        .child(rects.group(&label.name))
        // Dragged tabs let go now would go into the group: its label is ringed in its colour.
        .when(onto, |chip| chip.border_2().border_color(tone.icon))
        .flex_none()
        .h(strip::LABEL_HEIGHT)
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(strip::LABEL_RADIUS)
        .bg(tone.tray)
        .text_color(tone.ink)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|style| style.opacity(0.85))
        .child(icon("group-folder", strip::LABEL_FOLDER, plain(tone.ink)))
        .child(
            div()
                .max_w(px(name_box(&label.name)))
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
        .pl(px(LABEL_LEAD))
        .flex()
        .items_center()
        .child(
            div()
                .absolute()
                .left(px(LABEL_LEAD - 2.))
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

    /// What the strip shows, as text: a tab is its id, the two tabs of a split view `left+right`,
    /// a group's label `[name count]` and its end `]`.
    fn shape(items: &[Item<'_>]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                Item::Group(label) => format!("[{} {}]", label.name, label.count),
                Item::Tab(slot) => slot.tab.id.value().to_string(),
                Item::Pair(left, right) => {
                    format!("{}+{}", left.tab.id.value(), right.tab.id.value())
                }
                Item::Tail => "]".to_owned(),
            })
            .collect()
    }

    #[test]
    fn the_two_tabs_of_a_split_view_are_one_item_in_a_group_or_out_of_one() {
        let mut tabs = Tabs::default();
        let alone = tabs.open("https://a.example/".into());
        let left = tabs.open("https://b.example/".into());
        let right = tabs.open("https://c.example/".into());
        let after = tabs.open("https://d.example/".into());
        tabs.pair(left, right);
        let mut transitions = TabTransitions::default();
        transitions.sync(&tabs);
        let named = |ids: &[TabId]| {
            ids.iter()
                .map(|id| id.value().to_string())
                .collect::<Vec<_>>()
        };
        let pair = format!("{}+{}", left.value(), right.value());
        let pages: Vec<&VisualTab> = transitions.iter().collect();
        let mut expected = named(&[alone]);
        expected.push(pair.clone());
        expected.extend(named(&[after]));
        assert_eq!(shape(&layout(&pages, &tabs)), expected);
        // In a group the pair counts as the two tabs it is, and a folded group, whose tab in front
        // is not one of them, shows no tab of it.
        tabs.group_tabs(&[right], "Pair", GroupColor::Blue);
        transitions.sync(&tabs);
        let pages: Vec<&VisualTab> = transitions.iter().collect();
        let mut expected = named(&[alone]);
        expected.extend(["[Pair 2]".to_owned(), pair.clone(), "]".to_owned()]);
        expected.extend(named(&[after]));
        assert_eq!(shape(&layout(&pages, &tabs)), expected);
        tabs.toggle_group("Pair");
        let mut expected = named(&[alone]);
        expected.extend(["[Pair 2]".to_owned(), "]".to_owned()]);
        expected.extend(named(&[after]));
        assert_eq!(shape(&layout(&pages, &tabs)), expected);
        // With one of its halves in front, a folded group shows the pair.
        tabs.activate(left);
        transitions.sync(&tabs);
        let pages: Vec<&VisualTab> = transitions.iter().collect();
        let mut expected = named(&[alone]);
        expected.extend(["[Pair 2]".to_owned(), pair, "]".to_owned()]);
        expected.extend(named(&[after]));
        assert_eq!(shape(&layout(&pages, &tabs)), expected);
    }

    #[test]
    fn a_tab_on_its_way_out_between_the_halves_does_not_part_them() {
        let mut tabs = Tabs::default();
        let left = tabs.open("https://a.example/".into());
        let between = tabs.open("https://b.example/".into());
        let right = tabs.open("https://c.example/".into());
        let mut transitions = TabTransitions::default();
        transitions.sync(&tabs);
        // The tab between them closes as the two become a split view: for the moment it takes to
        // leave, its slot still stands between the halves.
        tabs.close(between);
        tabs.pair(left, right);
        transitions.sync(&tabs);
        let slots: Vec<&VisualTab> = transitions.iter().collect();
        assert!(
            slots
                .iter()
                .any(|slot| slot.closing && slot.tab.id == between)
        );
        assert_eq!(
            shape(&layout(&slots, &tabs)),
            [
                format!("{}+{}", left.value(), right.value()),
                between.value().to_string()
            ]
        );
    }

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
        let items = layout(&pages, &tabs);
        let ids = |ids: &[TabId]| {
            ids.iter()
                .map(|id| id.value().to_string())
                .collect::<Vec<_>>()
        };
        let mut expected = ids(&[alone]);
        expected.push("[Trip 2]".into());
        expected.extend(ids(&[first, second]));
        expected.push("]".into());
        expected.extend(ids(&[front]));
        assert_eq!(shape(&items), expected);
        // Collapsed, the group is its label alone (the tab in front, `front`, is not in it).
        tabs.toggle_group("Trip");
        let items = layout(&pages, &tabs);
        let mut expected = ids(&[alone]);
        expected.push("[Trip 2]".into());
        expected.push("]".into());
        expected.extend(ids(&[front]));
        assert_eq!(shape(&items), expected);
        assert!(items.iter().map(Item::room).sum::<f32>() > 0.);
    }

    /// A group is padded as the canvas pads it: 2 px each side of the group, a label with 6 px
    /// before it and 4 after, and 2 px between the label and the tabs.
    #[test]
    fn a_group_takes_the_room_the_canvas_gives_it() {
        let first = Tabs::default().open("https://a.example/".into());
        let label = Label {
            name: "Optics".into(),
            color: GroupColor::Green,
            collapsed: false,
            count: 2,
            first,
            width: 76.6,
        };
        assert_eq!(Item::Group(label).room(), 76.6 + 14.);
        assert_eq!(Item::Tail.room(), 2.);
        assert_eq!(LABEL_LEAD, 8.);
    }

    #[test]
    fn a_label_is_as_wide_as_its_name_within_bounds() {
        assert!(label_width("Work", false, 2) < label_width("Research papers", false, 2));
        assert!(label_width("여행", false, 2) > label_width("ab", false, 2));
        assert!(label_width("Work", true, 2) > label_width("Work", false, 2));
        // The folder is in it: 9 + 14 + 6 + the name + 9.
        assert!((label_width("Work", false, 2) - (38. + estimate("Work", 16))).abs() < 1e-3);
        // A folded group adds 6 px and its count, which is 16 px for a digit and wider for more.
        assert!((label_width("Work", true, 2) - label_width("Work", false, 2) - 22.).abs() < 1e-3);
        assert!(count_width(12) > count_width(2));
        // A long name is cut: the label grows no further.
        assert_eq!(
            label_width(&"x".repeat(80), true, 2),
            label_width(&"x".repeat(16), true, 2)
        );
        assert!(label_width(&"가".repeat(80), true, 2) <= 38. + NAME_MAX + 6. + 16.001);
    }
}
