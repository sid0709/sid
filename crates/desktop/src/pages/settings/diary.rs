//! Settings > Diary (docs/diary-memory-keys.md §4.4): the orders the person gave the agent, day by day and newest
//! first, each day with the summary a model wrote of it and, folded under it, its orders word for word. The page reads
//! the diary's file as it is drawn; a day is deleted before the page comes back (`operations/apply.rs`).

use sid_harness::diary::{self, Day, Order, View};

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

pub(super) fn page(snap: &PageSnapshot) -> String {
    let history = card(&row_link(
        "Steps and screens of each run",
        "What the agent saw, said and did at each step.",
        "sid://settings/system/runs",
    ));
    let Some(folder) = snap.folder.as_ref().filter(|_| !snap.guest) else {
        return history + &card(&row("Guest session", "Your orders are kept in regular profiles.", ""));
    };
    let days: String = diary::load(folder)
        .days
        .iter()
        .rev()
        .filter(|day| !day.orders.is_empty())
        .map(day_group)
        .collect();
    if days.is_empty() {
        return history
            + &card(&row(
                "No orders yet",
                "What you ask the agent appears here, with a summary of each day.",
                "",
            ));
    }
    history + &days
}

/// One day: its summary, its orders folded, and the way to delete it.
fn day_group(day: &Day) -> String {
    let count = day.orders.len();
    let counted = if count == 1 {
        phrase("{} order", &[&count])
    } else {
        phrase("{} orders", &[&count])
    };
    let summary = match &day.summary {
        Some(summary) => {
            let later = if day.stale() {
                format!(r#"<span class="detail">{}</span>"#, esc(t("Orders came after this summary.")))
            } else {
                String::new()
            };
            format!(
                r#"<div class="row"><div class="texts"><strong>{}</strong><span class="detail diary-text">{}</span>{later}</div></div>"#,
                esc(t("Summary")),
                esc(&summary.text)
            )
        }
        None => row(
            "Not summarized yet",
            "A day is summarized once it is over, and today when you open the Diary.",
            "",
        ),
    };
    let orders: String = day.orders.iter().map(order_line).collect();
    let folded = format!(
        r#"<details class="row diary-orders"><summary>{}</summary>{orders}</details>"#,
        esc(t("Your words, as you gave them"))
    );
    let delete = row(
        "Delete this day",
        "",
        &confirm("diary-delete", &day.day, "diary", "Delete", "Delete this day’s orders?"),
    );
    group(data(&day.day), counted, &(summary + &folded + &delete))
}

/// One order: when, where, and the person's words.
fn order_line(order: &Order) -> String {
    let view = match order.view {
        View::Panel => t("Agent Panel"),
        View::FullAgent => t("Full Agent"),
        View::Phone => t("iPhone"),
    };
    format!(
        r#"<div class="diary-order"><span class="diary-when">{} · {}</span><span class="diary-text">{}</span></div>"#,
        esc(&order.time),
        esc(view),
        esc(&order.text)
    )
}

#[cfg(test)]
mod tests {
    use sid_harness::diary::{Diary, Summary};

    use super::*;

    fn order(time: &str, view: View, text: &str) -> Order {
        Order { time: time.into(), view, text: text.into(), ..Order::default() }
    }

    #[test]
    fn each_day_shows_its_summary_and_its_orders_word_for_word_newest_day_first() {
        let book = Diary {
            days: vec![
                Day {
                    day: "2026-12-16".into(),
                    orders: vec![order("09:41", View::Panel, "Find a flight <to> Busan")],
                    summary: Some(Summary { text: "- Asked for a flight\n- And a hotel".into(), orders: 1, made_ms: 1 }),
                },
                Day {
                    day: "2026-12-17".into(),
                    orders: vec![order("10:02", View::FullAgent, "Read my mail"), order("10:03", View::Panel, "Only today's")],
                    summary: None,
                },
            ],
        };
        let html: String = book.days.iter().rev().map(day_group).collect();
        let newer = html.find("2026-12-17").unwrap();
        let older = html.find("2026-12-16").unwrap();
        assert!(newer < older, "the newest day first");
        assert!(html.contains("- Asked for a flight\n- And a hotel"), "the summary keeps its lines: {html}");
        assert!(html.contains("Find a flight &lt;to&gt; Busan"), "the words are escaped: {html}");
        assert!(html.contains("10:02 · Full Agent") && html.contains("2 orders") && html.contains("1 order<"));
        assert!(html.contains("Not summarized yet") && html.contains("<details"));
        assert!(html.contains(r#"value="2026-12-17""#), "each day can be deleted");
    }

    #[test]
    fn a_day_with_orders_after_its_summary_says_so() {
        let day = Day {
            day: "2026-12-16".into(),
            orders: vec![order("09:00", View::Panel, "a"), order("21:00", View::Panel, "b")],
            summary: Some(Summary { text: "- a".into(), orders: 1, made_ms: 1 }),
        };
        assert!(day_group(&day).contains("Orders came after this summary."));
    }
}
