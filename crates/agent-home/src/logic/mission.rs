use super::*;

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
