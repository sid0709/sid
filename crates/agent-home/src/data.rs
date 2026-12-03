use crate::model::{MissionOption, MissionSpec, StepSpec, TodayItem};

#[derive(Clone, Copy)]
pub(crate) struct MemoryDef {
    pub id: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub src: &'static str,
    pub used: u32,
    pub links: &'static [&'static str],
    pub angle_deg: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct SkillDef {
    pub id: &'static str,
    pub label: &'static str,
    pub subtitle: &'static str,
    pub icon: &'static str,
    pub desc: &'static str,
    pub used: u32,
    pub angle_deg: f32,
}

pub(crate) const MEMORIES: &[MemoryDef] = &[
    MemoryDef {
        id: "m5",
        label: "Sora: veg\u{2011}friendly",
        desc: "Sora prefers places with good vegetarian options.",
        src: "Chat · Aug 2026",
        used: 7,
        links: &["booking"],
        angle_deg: 140.0,
    },
    MemoryDef {
        id: "m3",
        label: "Lives in Gangnam",
        desc: "Home near Sinsa-dong, office at Gangnam Finance Center.",
        src: "Onboarding",
        used: 38,
        links: &["maps", "booking"],
        angle_deg: 165.0,
    },
    MemoryDef {
        id: "m1",
        label: "Sora loves ceramics",
        desc: "Your wife Sora collects celadon and handmade tea ware.",
        src: "Gift order · Mar 2026",
        used: 4,
        links: &["shopping"],
        angle_deg: -168.0,
    },
    MemoryDef {
        id: "m4",
        label: "Dinner ≈ $100 for two",
        desc: "Typical dinner budget for two is $80–110.",
        src: "Learned from 9 bookings",
        used: 9,
        links: &["booking", "payments"],
        angle_deg: -142.0,
    },
    MemoryDef {
        id: "m9",
        label: "Likes quiet places",
        desc: "Avoids loud venues; prefers counter seats or private rooms.",
        src: "Feedback after 3 dinners",
        used: 5,
        links: &["booking"],
        angle_deg: -116.0,
    },
    MemoryDef {
        id: "m2",
        label: "Prefers window seat",
        desc: "Always pick a window seat, forward cabin when possible.",
        src: "Flight to Busan · Jan 2026",
        used: 11,
        links: &["travel"],
        angle_deg: -64.0,
    },
    MemoryDef {
        id: "m7",
        label: "Amex for travel",
        desc: "Use Amex for flights and hotels to earn miles.",
        src: "Wallet",
        used: 6,
        links: &["payments", "travel"],
        angle_deg: -38.0,
    },
    MemoryDef {
        id: "m8",
        label: "Signs “Best, Andrew”",
        desc: "Email tone: concise and warm; no emoji at work.",
        src: "Learned from 140 emails",
        used: 52,
        links: &["email"],
        angle_deg: -12.0,
    },
    MemoryDef {
        id: "m6",
        label: "No meetings before 10",
        desc: "Protect mornings — never book calls before 10:00 AM.",
        src: "Calendar rules",
        used: 21,
        links: &["calendar"],
        angle_deg: 14.0,
    },
    MemoryDef {
        id: "m10",
        label: "Allergic to shellfish",
        desc: "Never pick shellfish-heavy menus; tell the restaurant.",
        src: "Health note · 2025",
        used: 3,
        links: &["booking"],
        angle_deg: 40.0,
    },
];

pub(crate) const SKILLS: &[SkillDef] = &[
    SkillDef {
        id: "booking",
        label: "Reserve",
        subtitle: "reservations",
        icon: "fork",
        desc: "Books tables and appointments on Catchtable, OpenTable or by phone.",
        used: 31,
        angle_deg: 158.0,
    },
    SkillDef {
        id: "maps",
        label: "Maps",
        subtitle: "places & routes",
        icon: "pin",
        desc: "Finds places, travel time and routes around you.",
        used: 44,
        angle_deg: -170.0,
    },
    SkillDef {
        id: "shopping",
        label: "Shop",
        subtitle: "shopping",
        icon: "bag",
        desc: "Searches stores, compares reviews, orders and tracks.",
        used: 18,
        angle_deg: -138.0,
    },
    SkillDef {
        id: "price",
        label: "Price watch",
        subtitle: "price watch",
        icon: "tag",
        desc: "Compares prices and watches for drops.",
        used: 12,
        angle_deg: -104.0,
    },
    SkillDef {
        id: "travel",
        label: "Travel",
        subtitle: "flights & hotels",
        icon: "plane",
        desc: "Searches flights and hotels, holds seats and rooms.",
        used: 9,
        angle_deg: -76.0,
    },
    SkillDef {
        id: "payments",
        label: "Pay",
        subtitle: "payments",
        icon: "card",
        desc: "Pays bills and checkouts — always asks you first.",
        used: 15,
        angle_deg: -42.0,
    },
    SkillDef {
        id: "email",
        label: "Write",
        subtitle: "email & messages",
        icon: "mail",
        desc: "Drafts and sends email and messages in your tone.",
        used: 96,
        angle_deg: -10.0,
    },
    SkillDef {
        id: "calendar",
        label: "Calendar",
        subtitle: "calendar",
        icon: "cal",
        desc: "Schedules, moves and preps meetings.",
        used: 57,
        angle_deg: 22.0,
    },
];

pub(crate) const SUGGESTIONS: &[(&str, &str, &str)] = &[
    (
        "Order",
        "Dinner for 2 Friday, Gangnam",
        "Book dinner for 2 this Friday near Gangnam under $100",
    ),
    (
        "Order",
        "Hotel in Busan",
        "Find me a hotel in Busan for next weekend",
    ),
    ("Chat", "What can you do?", "What can you do?"),
];

pub(crate) fn step(text: impl Into<String>, node: &'static str, dur_ms: f32) -> StepSpec {
    StepSpec {
        text: text.into(),
        node: if node.is_empty() { None } else { Some(node) },
        dur_ms,
    }
}

pub(crate) fn opt_big(
    title: impl Into<String>,
    sub: impl Into<String>,
    big: impl Into<String>,
    big_sub: Option<&'static str>,
    best: bool,
) -> MissionOption {
    MissionOption {
        title: title.into(),
        sub: sub.into(),
        img: None,
        big: Some(big.into()),
        big_sub: big_sub.map(str::to_owned),
        best,
    }
}

pub(crate) fn opt_img(
    title: impl Into<String>,
    sub: impl Into<String>,
    img: &'static str,
    best: bool,
) -> MissionOption {
    MissionOption {
        title: title.into(),
        sub: sub.into(),
        img: Some(img),
        big: None,
        big_sub: None,
        best,
    }
}

pub(crate) fn dinner_option(cuisine: &str, best: bool) -> MissionOption {
    match cuisine {
        "Japanese" => opt_img(
            "Mori · counter omakase",
            "$96 for 2 · 7 min walk",
            "mori",
            best,
        ),
        "Indian" => opt_img(
            "Saffron · modern Indian",
            "$64 for 2 · veg-friendly",
            "saffron",
            best,
        ),
        _ => opt_img(
            "Ondo · Korean grill",
            "$82 for 2 · private room",
            "ondo",
            best,
        ),
    }
}

pub(crate) fn initial_today_items() -> Vec<TodayItem> {
    vec![
        TodayItem {
            id: "d1",
            group: "Next up",
            icon: "cal",
            accent: true,
            title: "Design review · Figma v3",
            sub: "with Jiwon Lee & Daniel · Zoom",
            meta: "10:30 AM",
            countdown_min: Some(630),
            on_status: None,
            handed: false,
            hint: true,
            born_ms: -10_000.0,
            mission: Some(MissionSpec {
                title: "Prep: Design review".into(),
                sub: "10:30 AM · brief + open comments".into(),
                icon: "cal",
                steps: vec![
                    step("Reading 12 new Figma comments", "email", 2600.0),
                    step("Checking calendar conflicts", "calendar", 1600.0),
                    step("Writing a 5-line brief", "m8", 2200.0),
                ],
                options: None,
                post: vec![],
                result_kind: ResultKind::Static(
                    "Brief ready: 3 open issues, 2 decisions needed. Pinned to the meeting invite."
                        .into(),
                ),
            }),
        },
        TodayItem {
            id: "d2",
            group: "Pop-ups",
            icon: "mail",
            accent: false,
            title: "Minji Park",
            sub: "Re: Q4 deck — can you send me the final version by 5 PM?",
            meta: "8 min ago · Gmail",
            countdown_min: None,
            on_status: Some("Sid is on it"),
            handed: false,
            hint: false,
            born_ms: -10_000.0,
            mission: None,
        },
        TodayItem {
            id: "d3",
            group: "Pop-ups",
            icon: "box",
            accent: false,
            title: "Coupang delivery",
            sub: "Arriving today 6–8 PM · Hario kettle",
            meta: "CJ Logistics · out for delivery",
            countdown_min: None,
            on_status: None,
            handed: false,
            hint: false,
            born_ms: -10_000.0,
            mission: Some(MissionSpec {
                title: "Coupang delivery · 6–8 PM".into(),
                sub: "You have dinner plans tonight".into(),
                icon: "box",
                steps: vec![
                    step("Checking your evening", "calendar", 1800.0),
                    step("Asking courier for options", "email", 2200.0),
                ],
                options: Some(vec![
                    opt_big("Leave at door", "Photo on drop-off", "Door", None, false),
                    opt_big(
                        "Use locker",
                        "Sinsa-dong · 2 min walk",
                        "Locker",
                        None,
                        false,
                    ),
                    opt_big("Tomorrow AM", "9–11 AM window", "Tmrw", None, false),
                ]),
                post: vec![],
                result_kind: ResultKind::Coupang,
            }),
        },
        TodayItem {
            id: "d4",
            group: "Pop-ups",
            icon: "cal",
            accent: false,
            title: "Investor sync",
            sub: "Daniel Lee · Mirae Seed Fund",
            meta: "3:00 PM · 45 min · Google Meet",
            countdown_min: None,
            on_status: None,
            handed: false,
            hint: false,
            born_ms: -10_000.0,
            mission: Some(MissionSpec {
                title: "Prep: Investor sync".into(),
                sub: "3:00 PM · Daniel Lee".into(),
                icon: "doc",
                steps: vec![
                    step("Pulling last 3 email threads", "email", 2000.0),
                    step("Updating KPI one-pager from Drive", "email", 2600.0),
                    step("Drafting talking points", "m8", 2000.0),
                ],
                options: None,
                post: vec![],
                result_kind: ResultKind::Static(
                    "One-pager + 4 talking points attached to the invite.".into(),
                ),
            }),
        },
        TodayItem {
            id: "d5",
            group: "Reminders",
            icon: "bell",
            accent: false,
            title: "Pay Hyundai card bill",
            sub: "$1,240 due today",
            meta: "Auto-reminder · monthly",
            countdown_min: None,
            on_status: None,
            handed: false,
            hint: false,
            born_ms: -10_000.0,
            mission: Some(MissionSpec {
                title: "Pay Hyundai card bill".into(),
                sub: "Due today · $1,240".into(),
                icon: "card",
                steps: vec![
                    step("Fetching statement", "payments", 1800.0),
                    step("Checking Shinhan ••21 balance", "payments", 1400.0),
                ],
                options: Some(vec![
                    opt_big("Pay in full", "From Shinhan ••21", "$1,240", None, true),
                    opt_big("Pay minimum", "Rest carries over", "$124", None, false),
                    opt_big("Pay on 28th", "After payday", "Later", None, false),
                ]),
                post: vec![step("Paying from Shinhan ••21", "payments", 1400.0)],
                result_kind: ResultKind::CardBill,
            }),
        },
        TodayItem {
            id: "d6",
            group: "Reminders",
            icon: "phone",
            accent: false,
            title: "Call Mom back",
            sub: "Missed call at 8:41 AM",
            meta: "Mom’s birthday Dec 3",
            countdown_min: None,
            on_status: None,
            handed: false,
            hint: false,
            born_ms: -10_000.0,
            mission: Some(MissionSpec {
                title: "Call with Mom".into(),
                sub: "Find a calm slot tonight".into(),
                icon: "phone",
                steps: vec![step("Looking for a free slot", "calendar", 1800.0)],
                options: Some(vec![
                    opt_big("7:00 PM", "Before dinner", "7:00", None, false),
                    opt_big("8:45 PM", "After dinner", "8:45", None, true),
                    opt_big("Tomorrow", "Lunch break", "12:30", None, false),
                ]),
                post: vec![step("Adding to calendar · texting Mom", "calendar", 1200.0)],
                result_kind: ResultKind::CallMom,
            }),
        },
    ]
}

pub(crate) fn live_pop_items() -> Vec<TodayItem> {
    vec![
        TodayItem {
            id: "p1",
            group: "Just now",
            icon: "mail",
            accent: true,
            title: "Sora",
            sub: "Are we still on for Friday? 🙂",
            meta: "just now · iMessage",
            countdown_min: None,
            on_status: None,
            handed: false,
            hint: false,
            born_ms: 0.0,
            mission: Some(MissionSpec {
                title: "Reply to Sora".into(),
                sub: "iMessage · Friday plans".into(),
                icon: "mail",
                steps: vec![
                    step("Reading the conversation", "email", 1600.0),
                    step("Checking Friday", "calendar", 1400.0),
                    step("Drafting 3 replies", "m8", 1800.0),
                ],
                options: Some(vec![
                    opt_big(
                        "Yes! 7:30",
                        "“Booking somewhere quiet ❤”",
                        "Sweet",
                        None,
                        false,
                    ),
                    opt_big("Short", "“Yes — details soon”", "Brief", None, false),
                    opt_big(
                        "Playful",
                        "“Only if I pick the dessert”",
                        "Fun",
                        None,
                        false,
                    ),
                ]),
                post: vec![step("Sending", "email", 900.0)],
                result_kind: ResultKind::ReplySora,
            }),
        },
        TodayItem {
            id: "p2",
            group: "Just now",
            icon: "cal",
            accent: true,
            title: "Daniel moved Investor sync",
            sub: "New time 3:30 PM — accept?",
            meta: "just now · Calendar",
            countdown_min: None,
            on_status: None,
            handed: false,
            hint: false,
            born_ms: 0.0,
            mission: Some(MissionSpec {
                title: "Accept 3:30 PM move".into(),
                sub: "Investor sync".into(),
                icon: "cal",
                steps: vec![
                    step("Checking conflicts", "calendar", 1500.0),
                    step("Accepting & updating Jiwon", "email", 1500.0),
                ],
                options: None,
                post: vec![],
                result_kind: ResultKind::Static(
                    "Accepted 3:30 PM. No conflicts; Jiwon updated.".into(),
                ),
            }),
        },
        TodayItem {
            id: "p3",
            group: "Just now",
            icon: "car",
            accent: true,
            title: "Kakao T receipt",
            sub: "₩14,200 · Sinsa → Gangnam",
            meta: "just now · Kakao T",
            countdown_min: None,
            on_status: None,
            handed: false,
            hint: false,
            born_ms: 0.0,
            mission: Some(MissionSpec {
                title: "File ride expense".into(),
                sub: "₩14,200 · Kakao T".into(),
                icon: "doc",
                steps: vec![
                    step("Reading receipt", "email", 1200.0),
                    step("Filing to Expensify · Client: Mirae", "payments", 1600.0),
                ],
                options: None,
                post: vec![],
                result_kind: ResultKind::Static("Filed under “Client meetings · Nov”.".into()),
            }),
        },
    ]
}

#[derive(Clone)]
pub(crate) enum ResultKind {
    Static(String),
    Coupang,
    CardBill,
    CallMom,
    ReplySora,
    MinjiDeck,
    JejuTrip,
    SoraGift,
    Dinner {
        when: String,
        time: String,
        ppl: usize,
        tell: String,
    },
    Travel,
    Email,
    Shop,
    Generic,
}

impl ResultKind {
    pub(crate) fn format(&self, picked: Option<&MissionOption>) -> String {
        let title = picked.map(|o| o.title.as_str()).unwrap_or("");
        let big = picked.and_then(|o| o.big.as_deref()).unwrap_or("");
        match self {
            Self::Static(s) => s.clone(),
            Self::Coupang => {
                format!("Done — courier set to “{title}”. I'll ping you on drop-off.")
            }
            Self::CardBill => {
                let what = if big == "Later" {
                    "scheduled for Nov 28".to_string()
                } else {
                    format!("{big} sent")
                };
                format!("Paid — {what}. Receipt filed.")
            }
            Self::CallMom => {
                format!("Call with Mom set for {big}. I told her you'll ring.")
            }
            Self::ReplySora => format!("Sent to Sora ({title})."),
            Self::MinjiDeck => format!(
                "Sent the {} draft to Minji Park with Q4-deck-v7.pdf.",
                title.to_lowercase()
            ),
            Self::JejuTrip => {
                format!("Booked {title} for 2 — window seats, {big} pp on Amex ••1007.")
            }
            Self::SoraGift => {
                format!("Ordered {title} — gift-wrapped, arrives Dec 1. Note added.")
            }
            Self::Dinner {
                when,
                time,
                ppl,
                tell,
            } => {
                let short = title.split(" · ").next().unwrap_or(title);
                let tail = match tell.as_str() {
                    "Yes, both" => "\nAdded to calendar · Sora notified",
                    "Calendar only" => "\nAdded to calendar",
                    _ => "",
                };
                format!("Booked {short} · {when} {time} · {ppl} guests · conf. SD‑4821{tail}")
            }
            Self::Travel => {
                format!("Booked {title} · {big}. Confirmation in your email.")
            }
            Self::Email => format!("Sent ({title})."),
            Self::Shop => format!("Ordered {title}. Tracking added to Today."),
            Self::Generic => format!("Done with {title}."),
        }
    }
}
