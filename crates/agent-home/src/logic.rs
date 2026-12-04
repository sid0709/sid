mod mission;
mod plan;

pub(crate) use plan::build_plan;
use std::collections::HashMap;

use crate::{
    data::{ResultKind, dinner_option, opt_big, opt_img, step},
    model::{AnalyzeRow, AnalyzeValue, MissionSpec, QuestionSpec},
};

pub(crate) const START_MINUTES: f64 = 9.0 * 60.0 + 52.0;

pub(crate) fn format_clock(minutes: f64) -> String {
    let total = minutes.floor() as i32;
    let h24 = (total / 60).rem_euclid(24);
    let mm = total.rem_euclid(60);
    let ap = if h24 >= 12 { "PM" } else { "AM" };
    let h12 = if h24 % 12 == 0 { 12 } else { h24 % 12 };
    format!("{h12}:{mm:02} {ap}")
}

pub(crate) fn today_and_friday_labels() -> (String, String) {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let today_date = now.date();
    let wd_num = today_date.weekday().number_days_from_sunday(); // Sun=0..Fri=5..Sat=6
    let add_days = {
        let d = (5 + 7 - wd_num) % 7;
        if d == 0 { 7 } else { d }
    };
    let fri_date = today_date + time::Duration::days(i64::from(add_days));
    (fmt_date(today_date), fmt_date(fri_date))
}

fn fmt_date(date: time::Date) -> String {
    let wd = &date.weekday().to_string()[..3];
    let mo = &date.month().to_string()[..3];
    format!("{wd}, {mo} {}", date.day())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OrderCategory {
    Dinner,
    Travel,
    Email,
    Cal,
    Shop,
    Generic,
}

#[derive(Clone)]
pub(crate) enum Classified {
    Chat,
    Order(OrderInfo),
}

#[derive(Clone)]
pub(crate) struct OrderInfo {
    pub cat: OrderCategory,
    pub ppl: Option<usize>,
    pub day: Option<String>,
    pub place: Option<String>,
    pub budget: Option<String>,
    pub text: String,
}

const ORDER_VERBS: &[&str] = &[
    "book",
    "reserve",
    "order",
    "buy",
    "purchase",
    "get me",
    "find",
    "schedule",
    "set up",
    "remind",
    "send",
    "email",
    "reply",
    "draft",
    "pay",
    "cancel",
    "plan",
    "arrange",
    "call",
    "reschedule",
    "compare",
    "track",
    "organize",
    "organise",
    "hire",
    "rent",
    "move",
    "renew",
    "need a",
    "look for",
    "search",
];

fn contains_word_or_phrase(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nbytes = needle.as_bytes();
    if nbytes.len() > bytes.len() {
        return false;
    }
    for i in 0..=(bytes.len() - nbytes.len()) {
        if &bytes[i..i + nbytes.len()] == nbytes {
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let right_ok =
                i + nbytes.len() == bytes.len() || !bytes[i + nbytes.len()].is_ascii_alphanumeric();
            if left_ok && right_ok {
                return true;
            }
        }
    }
    false
}

pub(crate) fn classify(text: &str) -> Option<Classified> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let t = trimmed.to_lowercase();
    let has_order_verb = ORDER_VERBS.iter().any(|w| contains_word_or_phrase(&t, w));
    let is_question_chat = [
        "what",
        "who",
        "how",
        "why",
        "when",
        "is",
        "are",
        "do",
        "can you tell",
    ]
    .iter()
    .any(|prefix| {
        t.starts_with(prefix)
            && t.as_bytes()
                .get(prefix.len())
                .is_none_or(|b| !b.is_ascii_alphanumeric())
    }) && t.ends_with('?')
        && !["book", "buy", "order", "send", "reserve"]
            .iter()
            .any(|w| contains_word_or_phrase(&t, w));

    if !has_order_verb || is_question_chat {
        return Some(Classified::Chat);
    }

    let cat = if ["dinner", "lunch", "restaurant", "table", "brunch", "eat"]
        .iter()
        .any(|k| t.contains(k))
    {
        OrderCategory::Dinner
    } else if [
        "flight", "fly", "trip", "hotel", "travel", "jeju", "tokyo", "busan", "airbnb", "stay",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        OrderCategory::Travel
    } else if ["email", "reply", "draft", "message", "text", "send"]
        .iter()
        .any(|k| t.contains(k))
    {
        OrderCategory::Email
    } else if [
        "remind",
        "schedule",
        "meeting",
        "calendar",
        "call",
        "reschedule",
        "appointment",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        OrderCategory::Cal
    } else if ["buy", "order", "gift", "purchase", "shop", "get me"]
        .iter()
        .any(|k| t.contains(k))
    {
        OrderCategory::Shop
    } else {
        OrderCategory::Generic
    };

    let ppl = extract_people(&t);
    let day = extract_day(&t);
    let place = extract_place(&t);
    let budget = extract_budget(&t);

    Some(Classified::Order(OrderInfo {
        cat,
        ppl,
        day,
        place,
        budget,
        text: trimmed.to_string(),
    }))
}

fn extract_people(t: &str) -> Option<usize> {
    let idx = t.find("for ")?;
    let rest = &t[idx + 4..];
    let token = rest
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("");
    match token {
        "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        other => other.parse::<usize>().ok(),
    }
}

fn extract_day(t: &str) -> Option<String> {
    const DAYS: &[&str] = &[
        "this weekend",
        "next weekend",
        "this monday",
        "this tuesday",
        "this wednesday",
        "this thursday",
        "this friday",
        "this saturday",
        "this sunday",
        "next monday",
        "next tuesday",
        "next wednesday",
        "next thursday",
        "next friday",
        "next saturday",
        "next sunday",
        "tomorrow",
        "tonight",
        "today",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    for d in DAYS {
        if contains_word_or_phrase(t, d) {
            return Some((*d).to_string());
        }
    }
    None
}

fn extract_place(t: &str) -> Option<String> {
    for prep in ["near ", "in ", "at ", "around "] {
        if let Some(pos) = t.find(prep) {
            let left_ok = pos == 0 || !t.as_bytes()[pos - 1].is_ascii_alphanumeric();
            if !left_ok {
                continue;
            }
            let rest = &t[pos + prep.len()..];
            let mut end = rest.len();
            for stop in [
                " under", " for", " on", " this", " next", ",", ".", " below", " with",
            ] {
                if let Some(s) = rest.find(stop) {
                    end = end.min(s);
                }
            }
            let cand = rest[..end].trim();
            if cand.len() >= 2
                && cand.len() <= 22
                && cand
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '-')
            {
                return Some(cand.to_string());
            }
        }
    }
    None
}

fn extract_budget(t: &str) -> Option<String> {
    for kw in ["under", "below", "less than", "max", "up to", "<"] {
        if let Some(pos) = t.find(kw) {
            let rest = t[pos + kw.len()..].trim_start();
            let rest = rest.strip_prefix('$').unwrap_or(rest).trim_start();
            let num: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == ',')
                .collect();
            if !num.is_empty() {
                return Some(num);
            }
        }
    }
    None
}

pub(crate) fn cap_words(s: &str) -> String {
    s.split_whitespace()
        .map(cap_first)
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn cap_first(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    format!("{}{}", first.to_uppercase(), chars.as_str())
}

pub(crate) fn chat_reply(text: &str, humor: bool, counter: usize) -> String {
    let t = text.to_lowercase();
    if humor && counter % 3 != 2 {
        return "Hey, I'm Sid. I'll make you another Sid. (Translation: relax — I've got this.)"
            .into();
    }
    if t.contains("joke") || t.contains("funny") || t.contains("humor") || t.contains("humour") {
        return "Hey, I'm Sid. I'll make you another Sid. That's the whole plan, honestly.".into();
    }
    if t.contains("what can you do")
        || t.contains("help")
        || t.contains("abilities")
        || t.contains("skills")
    {
        return "I book, buy, plan, draft and pay — several missions at once. Everything I run shows on the right, and what I learn joins my memory link above.".into();
    }
    if t.contains("who are you") || t.contains("your name") {
        return "I'm Sid. I do the busy part so you can take it slow.".into();
    }
    if t.contains("how are you") {
        return "Slow and steady, as always. Three missions humming in the background.".into();
    }
    if t.contains("thank") {
        return "Anytime. I'll keep the other missions moving quietly.".into();
    }
    if [
        "hi",
        "hey",
        "hello",
        "yo",
        "good morning",
        "good afternoon",
        "good evening",
    ]
    .iter()
    .any(|g| {
        t.starts_with(g)
            && t.as_bytes()
                .get(g.len())
                .is_none_or(|b| !b.is_ascii_alphanumeric())
    }) {
        return "Hi Andrew 👋 Just chatting — no mission started. Start with a verb like “book…”, “find…” or “remind me…” and I’ll turn it into one.".into();
    }
    "Sounds like a chat, not an order — so I won’t start anything. Want me to act on it? Say “book…”, “find…” or “send…”.".into()
}

pub(crate) struct OrderPlan {
    pub ack: String,
    pub rows: Vec<AnalyzeRow>,
    pub recalled_nodes: Vec<&'static str>,
    pub questions: Vec<QuestionSpec>,
    pub order: OrderInfo,
    pub friday_label: String,
}
