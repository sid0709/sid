use browser_core::{DropAt, GroupColor, TabId, Tabs};

use super::{
    Home,
    place::{group_into, place},
};
use crate::window::tab_drag::maths::{Aim, Onto};

/// A window's tabs: A, B, C, D, E, the last two in the group "Trip".
fn strip() -> (Tabs, Vec<TabId>) {
    let mut tabs = Tabs::default();
    let ids: Vec<TabId> = (0..5)
        .map(|index| tabs.open(format!("https://example.com/{index}")))
        .collect();
    tabs.group_tabs(&ids[3..], "Trip", GroupColor::Green);
    (tabs, ids)
}

fn order(tabs: &Tabs) -> Vec<TabId> {
    tabs.strip_order()
}

fn group(tabs: &Tabs, id: TabId) -> Option<String> {
    tabs.iter()
        .find(|tab| tab.id == id)
        .and_then(|tab| tab.group.clone())
}

fn at(at: DropAt) -> Aim {
    Aim {
        at: Some(at),
        onto: None,
    }
}

fn onto(onto: Onto) -> Aim {
    Aim {
        at: None,
        onto: Some(onto),
    }
}

#[test]
fn a_tab_takes_the_place_it_is_over_at_once() {
    let (mut tabs, ids) = strip();
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    assert!(place(&mut tabs, &[a], &at(DropAt::After(c))));
    assert_eq!(&order(&tabs)[..3], &[b, c, a]);
    // Over the same place again nothing changes.
    assert!(!place(&mut tabs, &[a], &at(DropAt::After(c))));
}

#[test]
fn tabs_trade_places_inside_their_group_and_stay_in_it() {
    let (mut tabs, ids) = strip();
    let (d, e) = (ids[3], ids[4]);
    assert!(place(&mut tabs, &[d], &at(DropAt::After(e))));
    assert_eq!(&order(&tabs)[3..], &[e, d]);
    assert_eq!(group(&tabs, d).as_deref(), Some("Trip"));
    assert_eq!(group(&tabs, e).as_deref(), Some("Trip"));
}

#[test]
fn a_tab_moved_to_the_start_of_its_group_stays_in_it_and_beside_another_tab_leaves_it() {
    let (mut tabs, ids) = strip();
    let (c, d, e) = (ids[2], ids[3], ids[4]);
    place(&mut tabs, &[e], &at(DropAt::Before(d)));
    assert_eq!(&order(&tabs)[3..], &[e, d]);
    assert_eq!(group(&tabs, e).as_deref(), Some("Trip"));
    place(&mut tabs, &[e], &at(DropAt::After(c)));
    assert_eq!(group(&tabs, e), None);
}

#[test]
fn between_two_tabs_of_a_group_a_tab_is_in_it_and_beside_it_out_of_it() {
    let (mut tabs, ids) = strip();
    let (a, c, d, e) = (ids[0], ids[2], ids[3], ids[4]);
    place(&mut tabs, &[a], &at(DropAt::Before(e)));
    assert_eq!(group(&tabs, a).as_deref(), Some("Trip"));
    // At the start of the group, beside its own group's tab, it stays in it…
    place(&mut tabs, &[a], &at(DropAt::Before(d)));
    assert_eq!(group(&tabs, a).as_deref(), Some("Trip"));
    // …and the same place named by the tab outside the group takes it out.
    place(&mut tabs, &[a], &at(DropAt::After(c)));
    assert_eq!(group(&tabs, a), None);
}

#[test]
fn over_something_to_group_with_a_tab_stays_where_it_is_until_let_go() {
    let (mut tabs, ids) = strip();
    let (a, c) = (ids[0], ids[2]);
    let before = order(&tabs);
    assert!(!place(&mut tabs, &[a], &onto(Onto::Tab(c))));
    assert!(!place(&mut tabs, &[a], &onto(Onto::Group("Trip".into()))));
    assert_eq!(order(&tabs), before);
    assert_eq!(group(&tabs, a), None);
}

#[test]
fn let_go_over_a_tab_with_no_group_a_tab_makes_one_with_it() {
    let (mut tabs, ids) = strip();
    let (a, c) = (ids[0], ids[2]);
    assert!(group_into(&mut tabs, &[a], &Onto::Tab(c)));
    let made = group(&tabs, c).expect("a group");
    assert_eq!(group(&tabs, a), Some(made));
    let at_c = order(&tabs).iter().position(|id| *id == c).unwrap();
    assert_eq!(order(&tabs)[at_c + 1], a);
}

#[test]
fn let_go_over_a_group_a_tab_goes_to_its_end_and_a_folded_group_opens() {
    let (mut tabs, ids) = strip();
    let b = ids[1];
    tabs.toggle_group("Trip");
    assert!(group_into(&mut tabs, &[b], &Onto::Group("Trip".into())));
    assert_eq!(order(&tabs).last(), Some(&b));
    assert_eq!(group(&tabs, b).as_deref(), Some("Trip"));
    assert!(!tabs.group_collapsed("Trip"));
}

#[test]
fn a_group_holds_no_group_and_a_grouped_tab_makes_none_inside_it() {
    let (mut tabs, ids) = strip();
    let (d, e) = (ids[3], ids[4]);
    let before = order(&tabs);
    // Its own group takes nothing more of it, and a grouped tab is no tab to make a group with.
    assert!(!group_into(&mut tabs, &[d], &Onto::Group("Trip".into())));
    assert!(!group_into(&mut tabs, &[d], &Onto::Tab(e)));
    assert_eq!(order(&tabs), before);
    assert_eq!(group(&tabs, d).as_deref(), Some("Trip"));
}

#[test]
fn escape_puts_the_tabs_back_in_their_place_and_group() {
    let (mut tabs, ids) = strip();
    let (a, d) = (ids[0], ids[3]);
    let home = Home::of(&tabs, &[d]);
    let before = order(&tabs);
    place(&mut tabs, &[d], &at(DropAt::Before(a)));
    assert_eq!(group(&tabs, d), None);
    home.restore(&mut tabs, &[d]);
    assert_eq!(order(&tabs), before);
    assert_eq!(group(&tabs, d).as_deref(), Some("Trip"));
}
