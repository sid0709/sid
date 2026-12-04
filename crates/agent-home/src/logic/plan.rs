use super::*;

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
