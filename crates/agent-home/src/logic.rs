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

impl OrderPlan {
    pub(crate) fn build_mission(&self, answers: &HashMap<&'static str, String>) -> MissionSpec {
        let c = &self.order;
        let fridayish = c.day.as_deref().map(cap_words);
        match c.cat {
            OrderCategory::Dinner => {
                let ppl = c.ppl.unwrap_or(2);
                let where_name = c
                    .place
                    .as_deref()
                    .map(cap_words)
                    .unwrap_or_else(|| "Gangnam".into());
                let bud = c
                    .budget
                    .as_deref()
                    .map(|b| format!("${b}"))
                    .unwrap_or_else(|| "$100".into());
                let time = answers
                    .get("time")
                    .cloned()
                    .unwrap_or_else(|| "7:30 PM".into());
                let cui = answers
                    .get("cui")
                    .cloned()
                    .unwrap_or_else(|| "Korean".into());
                let tell = answers
                    .get("tell")
                    .cloned()
                    .unwrap_or_else(|| "Yes, both".into());
                let when_raw = fridayish
                    .clone()
                    .unwrap_or_else(|| self.friday_label.clone());
                let when_short = when_raw.strip_prefix("This ").unwrap_or(&when_raw);
                let time_short = time.replace(":00", "");
                let cuisines = match cui.as_str() {
                    "Japanese" => ["Japanese", "Korean", "Indian"],
                    "Indian" => ["Indian", "Korean", "Japanese"],
                    _ => ["Korean", "Japanese", "Indian"],
                };
                let mut post = vec![step("Reserving the table", "booking", 1500.0)];
                if tell != "No thanks" {
                    post.push(step("Adding to your calendar", "calendar", 900.0));
                }
                if tell == "Yes, both" {
                    post.push(step("Texting Sora the details", "email", 900.0));
                }
                MissionSpec {
                    title: format!("Dinner for {ppl} · {when_short} {time_short}"),
                    sub: format!("{where_name} · ≤ {bud} · {cui}"),
                    icon: "fork",
                    steps: vec![
                        step(
                            format!("Searching 42 places near {where_name}"),
                            "maps",
                            2200.0,
                        ),
                        step(format!("Checking {time} availability"), "booking", 2000.0),
                        step(
                            format!("Filtering: veg\u{2011}friendly, quiet, ≤ {bud}"),
                            "m5",
                            1800.0,
                        ),
                        step("Ranking the 3 best matches", "m9", 1300.0),
                    ],
                    options: Some(
                        cuisines
                            .iter()
                            .enumerate()
                            .map(|(i, k)| dinner_option(k, i == 0))
                            .collect(),
                    ),
                    post,
                    result_kind: ResultKind::Dinner {
                        when: when_raw,
                        time,
                        ppl,
                        tell,
                    },
                }
            }
            OrderCategory::Travel => {
                let d = answers
                    .get("d")
                    .cloned()
                    .unwrap_or_else(|| "Next weekend".into());
                let b = answers
                    .get("b")
                    .cloned()
                    .unwrap_or_else(|| "Best value".into());
                let dest = c
                    .place
                    .as_deref()
                    .map(|p| format!("· {} ", cap_words(p)))
                    .unwrap_or_default();
                MissionSpec {
                    title: format!("Trip {dest}· {d}"),
                    sub: format!("{b} · flights & stays"),
                    icon: "plane",
                    steps: vec![
                        step("Searching flights & stays", "travel", 2400.0),
                        step("Comparing 20+ options", "price", 2400.0),
                        step("Holding top 3", "travel", 1400.0),
                    ],
                    options: Some(vec![
                        opt_big(
                            "Harbor-view hotel",
                            "2 nights · free cancel",
                            "$148",
                            None,
                            true,
                        ),
                        opt_big("Boutique stay", "2 nights · breakfast", "$121", None, false),
                        opt_big("Budget option", "2 nights · 4.4★", "$84", None, false),
                    ]),
                    post: vec![step("Booking with Amex ••1007", "m7", 1500.0)],
                    result_kind: ResultKind::Travel,
                }
            }
            OrderCategory::Email => {
                let tone = answers
                    .get("tone")
                    .cloned()
                    .unwrap_or_else(|| "Brief".into());
                MissionSpec {
                    title: trunc_title(&c.text),
                    sub: format!("{tone} tone · your signature"),
                    icon: "mail",
                    steps: vec![
                        step("Reading context", "email", 1600.0),
                        step("Drafting in your tone", "m8", 2000.0),
                    ],
                    options: Some(vec![
                        opt_big("Draft A", format!("{tone} · 3 lines"), "A", None, true),
                        opt_big("Draft B", format!("{tone} · 5 lines"), "B", None, false),
                        opt_big("Draft C", "with a question", "C", None, false),
                    ]),
                    post: vec![step("Sending", "email", 1000.0)],
                    result_kind: ResultKind::Email,
                }
            }
            OrderCategory::Cal => {
                let w = answers
                    .get("w")
                    .cloned()
                    .unwrap_or_else(|| "Today 7 PM".into());
                MissionSpec {
                    title: trunc_title(&c.text),
                    sub: w.clone(),
                    icon: "cal",
                    steps: vec![
                        step("Checking your calendar", "calendar", 1600.0),
                        step("Setting it up", "calendar", 1400.0),
                    ],
                    options: None,
                    post: vec![],
                    result_kind: ResultKind::Static(format!(
                        "Done — set for {w}. I'll nudge you 10 min before."
                    )),
                }
            }
            OrderCategory::Shop => {
                let b = answers.get("b").cloned().unwrap_or_else(|| "< $60".into());
                let by = answers
                    .get("by")
                    .cloned()
                    .unwrap_or_else(|| "This week".into());
                MissionSpec {
                    title: trunc_title(&c.text),
                    sub: format!("{b} · {by}"),
                    icon: "bag",
                    steps: vec![
                        step("Searching stores", "shopping", 2000.0),
                        step("Comparing reviews & prices", "price", 2200.0),
                    ],
                    options: Some(vec![
                        opt_img(
                            "Top rated",
                            format!("4.8★ · ships {}", by.to_lowercase()),
                            "teaset",
                            true,
                        ),
                        opt_img("Best price", "4.5★", "vase", false),
                        opt_img("Experience", "gift a class", "class", false),
                    ]),
                    post: vec![
                        step("Ordering", "shopping", 1200.0),
                        step("Paying", "payments", 900.0),
                    ],
                    result_kind: ResultKind::Shop,
                }
            }
            OrderCategory::Generic => {
                let p = answers
                    .get("p")
                    .cloned()
                    .unwrap_or_else(|| "Best quality".into());
                MissionSpec {
                    title: trunc_title(&c.text),
                    sub: format!("Priority: {p}"),
                    icon: "spark",
                    steps: vec![
                        step("Breaking it into steps", "calendar", 1600.0),
                        step("Researching options", "price", 2200.0),
                    ],
                    options: Some(vec![
                        opt_big("Option A", p, "A", None, true),
                        opt_big("Option B", "balanced", "B", None, false),
                        opt_big("Option C", "premium", "C", None, false),
                    ]),
                    post: vec![step("Executing", "booking", 1500.0)],
                    result_kind: ResultKind::Generic,
                }
            }
        }
    }
}

fn trunc_title(text: &str) -> String {
    let mut s = cap_first(text);
    if s.chars().count() > 34 {
        s = s.chars().take(34).collect::<String>();
        s.push('…');
    }
    s
}

pub(crate) fn build_plan(c: OrderInfo, friday_label: String) -> OrderPlan {
    let fridayish = c.day.as_deref().map(cap_words);
    match c.cat {
        OrderCategory::Dinner => {
            let ppl = c.ppl.unwrap_or(2);
            let where_name = c
                .place
                .as_deref()
                .map(cap_words)
                .unwrap_or_else(|| "Gangnam".into());
            let bud = c
                .budget
                .as_deref()
                .map(|b| format!("${b}"))
                .unwrap_or_else(|| "$100".into());
            let day_clause = fridayish
                .as_deref()
                .map(|d| format!(", {d}"))
                .unwrap_or_default();
            OrderPlan {
                ack: format!("dinner for {ppl}{day_clause} near {where_name}, under {bud}."),
                rows: vec![
                    AnalyzeRow {
                        key: "Intent",
                        value: AnalyzeValue::BoldLead {
                            bold: "Order".into(),
                            rest: " · restaurant reservation".into(),
                        },
                    },
                    AnalyzeRow {
                        key: "Details",
                        value: AnalyzeValue::Plain(format!(
                            "{ppl} people · {} · {where_name} · ≤ {bud}",
                            fridayish.as_deref().unwrap_or("day?")
                        )),
                    },
                    AnalyzeRow {
                        key: "Recalled",
                        value: AnalyzeValue::Memories(vec![
                            ("m5", "Sora: veg\u{2011}friendly"),
                            ("m9", "likes quiet places"),
                            ("m3", "Gangnam"),
                            ("m10", "no shellfish"),
                        ]),
                    },
                    AnalyzeRow {
                        key: "Missing",
                        value: AnalyzeValue::Plain("time · cuisine · tell Sora?".into()),
                    },
                ],
                recalled_nodes: vec!["m5", "m9", "m3", "m4", "m10"],
                questions: vec![
                    QuestionSpec {
                        num: "1/3",
                        prompt: "What time works?".into(),
                        choices: vec!["7:00 PM".into(), "7:30 PM".into(), "8:00 PM".into()],
                        key: "time",
                        auto: Some("7:30 PM".into()),
                    },
                    QuestionSpec {
                        num: "2/3",
                        prompt: "Any cuisine in mind?".into(),
                        choices: vec![
                            "Korean".into(),
                            "Japanese".into(),
                            "Indian".into(),
                            "Surprise me".into(),
                        ],
                        key: "cui",
                        auto: Some("Korean".into()),
                    },
                    QuestionSpec {
                        num: "3/3",
                        prompt: "Add it to your calendar and let Sora know?".into(),
                        choices: vec![
                            "Yes, both".into(),
                            "Calendar only".into(),
                            "No thanks".into(),
                        ],
                        key: "tell",
                        auto: Some("Yes, both".into()),
                    },
                ],
                order: c,
                friday_label,
            }
        }
        OrderCategory::Travel => OrderPlan {
            ack: format!(
                "a trip{}.",
                c.place
                    .as_deref()
                    .map(|p| format!(" to {}", cap_words(p)))
                    .unwrap_or_default()
            ),
            rows: vec![
                AnalyzeRow {
                    key: "Intent",
                    value: AnalyzeValue::BoldLead {
                        bold: "Order".into(),
                        rest: " · travel search".into(),
                    },
                },
                AnalyzeRow {
                    key: "Details",
                    value: AnalyzeValue::Plain(format!(
                        "{} · {}",
                        c.place
                            .as_deref()
                            .map(cap_words)
                            .unwrap_or_else(|| "destination?".into()),
                        fridayish.as_deref().unwrap_or("dates?")
                    )),
                },
                AnalyzeRow {
                    key: "Recalled",
                    value: AnalyzeValue::Memories(vec![
                        ("m2", "window seat"),
                        ("m7", "Amex for travel"),
                    ]),
                },
                AnalyzeRow {
                    key: "Missing",
                    value: AnalyzeValue::Plain("dates · budget".into()),
                },
            ],
            recalled_nodes: vec!["m2", "m7"],
            questions: vec![
                QuestionSpec {
                    num: "1/2",
                    prompt: "Which dates?".into(),
                    choices: vec![
                        "This weekend".into(),
                        "Next weekend".into(),
                        "Flexible".into(),
                    ],
                    key: "d",
                    auto: None,
                },
                QuestionSpec {
                    num: "2/2",
                    prompt: "Budget per night / seat?".into(),
                    choices: vec!["< $100".into(), "< $200".into(), "Best value".into()],
                    key: "b",
                    auto: None,
                },
            ],
            order: c,
            friday_label,
        },
        OrderCategory::Email => OrderPlan {
            ack: "a message to send.".into(),
            rows: vec![
                AnalyzeRow {
                    key: "Intent",
                    value: AnalyzeValue::BoldLead {
                        bold: "Order".into(),
                        rest: " · write & send".into(),
                    },
                },
                AnalyzeRow {
                    key: "Recalled",
                    value: AnalyzeValue::Memories(vec![("m8", "“Best, Andrew”")]),
                },
                AnalyzeRow {
                    key: "Missing",
                    value: AnalyzeValue::Plain("tone".into()),
                },
            ],
            recalled_nodes: vec!["m8"],
            questions: vec![QuestionSpec {
                num: "1/1",
                prompt: "What tone should I use?".into(),
                choices: vec!["Brief".into(), "Warm".into(), "Formal".into()],
                key: "tone",
                auto: None,
            }],
            order: c,
            friday_label,
        },
        OrderCategory::Cal => OrderPlan {
            ack: "something for your calendar.".into(),
            rows: vec![
                AnalyzeRow {
                    key: "Intent",
                    value: AnalyzeValue::BoldLead {
                        bold: "Order".into(),
                        rest: " · schedule / remind".into(),
                    },
                },
                AnalyzeRow {
                    key: "Recalled",
                    value: AnalyzeValue::Memories(vec![("m6", "no meetings before 10")]),
                },
                AnalyzeRow {
                    key: "Missing",
                    value: AnalyzeValue::Plain("when".into()),
                },
            ],
            recalled_nodes: vec!["m6"],
            questions: vec![QuestionSpec {
                num: "1/1",
                prompt: "When should it happen?".into(),
                choices: vec![
                    "Today 7 PM".into(),
                    "Tomorrow 10 AM".into(),
                    "Find a slot".into(),
                ],
                key: "w",
                auto: None,
            }],
            order: c,
            friday_label,
        },
        OrderCategory::Shop => OrderPlan {
            ack: "something to buy.".into(),
            rows: vec![
                AnalyzeRow {
                    key: "Intent",
                    value: AnalyzeValue::BoldLead {
                        bold: "Order".into(),
                        rest: " · shopping".into(),
                    },
                },
                AnalyzeRow {
                    key: "Recalled",
                    value: AnalyzeValue::Memories(vec![("m1", "Sora loves ceramics")]),
                },
                AnalyzeRow {
                    key: "Missing",
                    value: AnalyzeValue::Plain("budget · delivery".into()),
                },
            ],
            recalled_nodes: vec!["m1"],
            questions: vec![
                QuestionSpec {
                    num: "1/2",
                    prompt: "Budget?".into(),
                    choices: vec!["< $30".into(), "< $60".into(), "< $100".into()],
                    key: "b",
                    auto: None,
                },
                QuestionSpec {
                    num: "2/2",
                    prompt: "Needed by?".into(),
                    choices: vec!["Tomorrow".into(), "This week".into(), "No rush".into()],
                    key: "by",
                    auto: None,
                },
            ],
            order: c,
            friday_label,
        },
        OrderCategory::Generic => OrderPlan {
            ack: "a task.".into(),
            rows: vec![
                AnalyzeRow {
                    key: "Intent",
                    value: AnalyzeValue::BoldLead {
                        bold: "Order".into(),
                        rest: " · general task".into(),
                    },
                },
                AnalyzeRow {
                    key: "Missing",
                    value: AnalyzeValue::Plain("priority".into()),
                },
            ],
            recalled_nodes: vec![],
            questions: vec![QuestionSpec {
                num: "1/1",
                prompt: "What matters most?".into(),
                choices: vec!["Fastest".into(), "Cheapest".into(), "Best quality".into()],
                key: "p",
                auto: None,
            }],
            order: c,
            friday_label,
        },
    }
}
