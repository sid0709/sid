use browser_core::{DropAt, GroupColor, TabId, Tabs};

use super::{
    Home,
    place::{mark_of, place},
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
    assert!(place(&mut tabs, &[a], &at(DropAt::After(c)), false));
    assert_eq!(&order(&tabs)[..3], &[b, c, a]);
    // Over the same place again nothing changes.
    assert!(!place(&mut tabs, &[a], &at(DropAt::After(c)), false));
}

#[test]
fn between_two_tabs_of_a_group_a_tab_is_in_it_and_beside_it_out_of_it() {
    let (mut tabs, ids) = strip();
    let (a, d, e) = (ids[0], ids[3], ids[4]);
    place(&mut tabs, &[a], &at(DropAt::Before(e)), false);
    assert_eq!(group(&tabs, a).as_deref(), Some("Trip"));
    place(&mut tabs, &[a], &at(DropAt::Before(d)), false);
    assert_eq!(group(&tabs, a), None);
}

#[test]
fn over_a_tab_of_a_group_a_tab_goes_into_the_group_after_it() {
    let (mut tabs, ids) = strip();
    let (a, e) = (ids[0], ids[4]);
    assert!(place(&mut tabs, &[a], &onto(Onto::Tab(e)), false));
    assert_eq!(order(&tabs).last(), Some(&a));
    assert_eq!(group(&tabs, a).as_deref(), Some("Trip"));
}

#[test]
fn over_a_groups_head_a_tab_goes_to_the_end_of_the_group() {
    let (mut tabs, ids) = strip();
    let (b, e) = (ids[1], ids[4]);
    tabs.toggle_group("Trip");
    assert!(place(
        &mut tabs,
        &[b],
        &onto(Onto::Group("Trip".into())),
        false
    ));
    assert_eq!(order(&tabs).last(), Some(&b));
    assert_eq!(group(&tabs, b).as_deref(), Some("Trip"));
    // A folded group opens for the tab that goes into it.
    assert!(!tabs.group_collapsed("Trip"));
    let _ = e;
}

#[test]
fn a_tab_of_the_group_over_its_own_head_stays_where_it_is() {
    let (mut tabs, ids) = strip();
    let (d, e) = (ids[3], ids[4]);
    let before = order(&tabs);
    assert!(!place(
        &mut tabs,
        &[d],
        &onto(Onto::Group("Trip".into())),
        false
    ));
    assert_eq!(order(&tabs), before);
    assert_eq!(group(&tabs, d).as_deref(), Some("Trip"));
    let _ = e;
}

#[test]
fn held_over_a_tab_with_no_group_a_tab_makes_one_with_it() {
    let (mut tabs, ids) = strip();
    let (a, c) = (ids[0], ids[2]);
    // Not before it has been held there.
    assert!(!place(&mut tabs, &[a], &onto(Onto::Tab(c)), false));
    assert_eq!(group(&tabs, a), None);
    assert_eq!(mark_of(&tabs, &onto(Onto::Tab(c)), false), Some(c));
    assert!(place(&mut tabs, &[a], &onto(Onto::Tab(c)), true));
    let made = group(&tabs, c).expect("a group");
    assert_eq!(group(&tabs, a), Some(made));
    let at_c = order(&tabs).iter().position(|id| *id == c).unwrap();
    assert_eq!(order(&tabs)[at_c + 1], a);
    assert_eq!(mark_of(&tabs, &onto(Onto::Tab(c)), true), None);
}

#[test]
fn escape_puts_the_tabs_back_in_their_place_and_group() {
    let (mut tabs, ids) = strip();
    let (a, d) = (ids[0], ids[3]);
    let home = Home::of(&tabs, &[d]);
    let before = order(&tabs);
    place(&mut tabs, &[d], &at(DropAt::Before(a)), false);
    assert_eq!(group(&tabs, d), None);
    home.restore(&mut tabs, &[d]);
    assert_eq!(order(&tabs), before);
    assert_eq!(group(&tabs, d).as_deref(), Some("Trip"));
}
