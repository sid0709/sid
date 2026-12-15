//! A scheduled task as the Settings form gives it: text fields and a few choices, checked and made
//! into a `Schedule`. Anything that does not make sense is refused whole, so a mistake is shown to
//! the person instead of being quietly mended.

use super::{
    moment::Moment,
    policy::site_host,
    repeat::{Repeat, Schedule, ScheduleKind},
};

/// The longest prompt a task keeps.
pub const PROMPT_CHARS: usize = 2_000;
/// The longest name.
pub const NAME_CHARS: usize = 80;
/// The most sites a task may name.
pub const MAX_SITES: usize = 10;

/// What the form holds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Form<'a> {
    /// The task being edited; empty for a new one.
    pub id: &'a str,
    pub name: &'a str,
    pub prompt: &'a str,
    /// Sites a line each (commas and spaces also separate them).
    pub sites: &'a str,
    /// `once`, `daily`, `weekdays` or `weekly`.
    pub repeat: &'a str,
    /// `08:30`.
    pub time: &'a str,
    /// `2026-12-08`, for a task that runs once.
    pub date: &'a str,
    /// The days of a weekly task, a bit each, Monday the lowest.
    pub days: u8,
    /// A task, or a reminder: a reminder needs no site.
    pub kind: ScheduleKind,
}

/// A time of day, `8:05` or `08:05`.
pub fn parse_time(text: &str) -> Option<(u8, u8)> {
    let (hour, minute) = text.trim().split_once(':')?;
    let hour: u8 = hour.parse().ok()?;
    let minute: u8 = minute.get(..2).unwrap_or(minute).parse().ok()?;
    (hour < 24 && minute < 60).then_some((hour, minute))
}

/// Makes the task the form describes. `now` is when it is saved (a task counts only occurrences
/// after it), and `taken` the ids in use, for the id of a new task.
pub fn build(form: &Form<'_>, now: Moment, taken: &[String]) -> Option<Schedule> {
    let prompt = form.prompt.trim();
    let name = form.name.trim();
    if prompt.is_empty()
        || prompt.chars().count() > PROMPT_CHARS
        || name.chars().count() > NAME_CHARS
    {
        return None;
    }
    let mut sites: Vec<String> = Vec::new();
    for entry in form
        .sites
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|entry| !entry.is_empty())
    {
        let host = site_host(entry)?;
        if !sites.contains(&host) {
            sites.push(host);
        }
    }
    let reminder = form.kind == ScheduleKind::Reminder;
    if (sites.is_empty() && !reminder) || sites.len() > MAX_SITES {
        return None;
    }
    let (hour, minute) = parse_time(form.time)?;
    let repeat = match form.repeat {
        "once" => {
            let mut parts = form.date.trim().splitn(3, '-');
            let at = Moment::new(
                parts.next()?.parse().ok()?,
                parts.next()?.parse().ok()?,
                parts.next()?.parse().ok()?,
                hour,
                minute,
            )?;
            // A time that has gone never comes up.
            if at <= now {
                return None;
            }
            Repeat::Once { at }
        }
        "daily" => Repeat::Daily { hour, minute },
        "weekdays" => Repeat::Weekdays { hour, minute },
        "weekly" => Repeat::Weekly {
            days: form.days,
            hour,
            minute,
        },
        _ => return None,
    };
    if !repeat.is_valid() {
        return None;
    }
    let id = if form.id.is_empty() {
        unique_id(taken, now)
    } else {
        form.id.to_owned()
    };
    Some(Schedule {
        id,
        name: name.to_owned(),
        prompt: prompt.to_owned(),
        repeat,
        paused: false,
        since: now,
        sites,
        kind: form.kind,
    })
}

/// An id no task has, made from the time.
pub fn unique_id(taken: &[String], now: Moment) -> String {
    let base = format!("s{:x}", now.minutes());
    if !taken.contains(&base) {
        return base;
    }
    (2..)
        .map(|number| format!("{base}-{number}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Moment {
        Moment::new(2026, 12, 6, 12, 0).unwrap()
    }

    fn form<'a>() -> Form<'a> {
        Form {
            id: "",
            name: "Weather",
            prompt: "What is the weather in Seoul today?",
            sites: "weather.example\nhttps://www.news.example/world",
            repeat: "daily",
            time: "08:30",
            date: "",
            days: 0,
            kind: ScheduleKind::Task,
        }
    }

    #[test]
    fn a_reminder_is_made_with_no_site_and_a_task_is_not() {
        let reminder = Form {
            sites: "",
            kind: ScheduleKind::Reminder,
            ..form()
        };
        let made = build(&reminder, now(), &[]).expect("a reminder needs no site");
        assert!(made.is_reminder() && made.sites.is_empty() && made.is_complete());
        assert!(
            build(
                &Form {
                    sites: "",
                    ..form()
                },
                now(),
                &[]
            )
            .is_none(),
            "a task needs a site"
        );
    }

    #[test]
    fn a_daily_task_is_made_from_the_form() {
        let task = build(&form(), now(), &[]).unwrap();
        assert_eq!(
            task.repeat,
            Repeat::Daily {
                hour: 8,
                minute: 30
            }
        );
        assert_eq!(task.sites, ["weather.example", "news.example"]);
        assert_eq!(task.since, now());
        assert!(!task.paused);
        assert!(task.is_complete());
        assert!(task.id.starts_with('s'));
    }

    #[test]
    fn each_kind_of_repeat_is_read() {
        let weekly = Form {
            repeat: "weekly",
            days: 0b000_0101,
            time: "7:05",
            ..form()
        };
        assert_eq!(
            build(&weekly, now(), &[]).unwrap().repeat,
            Repeat::Weekly {
                days: 0b000_0101,
                hour: 7,
                minute: 5
            }
        );
        let weekdays = Form {
            repeat: "weekdays",
            ..form()
        };
        assert_eq!(
            build(&weekdays, now(), &[]).unwrap().repeat,
            Repeat::Weekdays {
                hour: 8,
                minute: 30
            }
        );
        let once = Form {
            repeat: "once",
            date: "2026-12-08",
            ..form()
        };
        assert_eq!(
            build(&once, now(), &[]).unwrap().repeat,
            Repeat::Once {
                at: Moment::new(2026, 12, 8, 8, 30).unwrap()
            }
        );
    }

    #[test]
    fn a_mistake_refuses_the_whole_form() {
        let bad = [
            Form {
                prompt: "  ",
                ..form()
            },
            Form {
                sites: "",
                ..form()
            },
            Form {
                sites: "weather.example intranet",
                ..form()
            },
            Form {
                time: "25:00",
                ..form()
            },
            Form {
                time: "noon",
                ..form()
            },
            Form {
                repeat: "weekly",
                days: 0,
                ..form()
            },
            Form {
                repeat: "weekly",
                days: 0b1000_0000,
                ..form()
            },
            Form {
                repeat: "once",
                date: "2026-12-05",
                ..form()
            },
            Form {
                repeat: "once",
                date: "2026-02-30",
                ..form()
            },
            Form {
                repeat: "once",
                date: "",
                ..form()
            },
            Form {
                repeat: "yearly",
                ..form()
            },
        ];
        for (number, form) in bad.iter().enumerate() {
            assert!(build(form, now(), &[]).is_none(), "{number}");
        }
        let long = "x".repeat(PROMPT_CHARS + 1);
        assert!(
            build(
                &Form {
                    prompt: &long,
                    ..form()
                },
                now(),
                &[]
            )
            .is_none()
        );
        let many = (0..=MAX_SITES)
            .map(|number| format!("site{number}.example"))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            build(
                &Form {
                    sites: &many,
                    ..form()
                },
                now(),
                &[]
            )
            .is_none()
        );
    }

    #[test]
    fn a_task_keeps_its_id_when_edited_and_a_new_one_gets_a_fresh_id() {
        let edited = Form {
            id: "abc",
            ..form()
        };
        assert_eq!(build(&edited, now(), &["abc".into()]).unwrap().id, "abc");
        let first = build(&form(), now(), &[]).unwrap();
        let second = build(&form(), now(), std::slice::from_ref(&first.id)).unwrap();
        assert_ne!(first.id, second.id);
        let third = build(&form(), now(), &[first.id.clone(), second.id.clone()]).unwrap();
        assert!(![&first.id, &second.id].contains(&&third.id));
    }

    #[test]
    fn times_are_read_with_or_without_a_leading_zero() {
        assert_eq!(parse_time("08:30"), Some((8, 30)));
        assert_eq!(parse_time(" 8:05 "), Some((8, 5)));
        assert_eq!(parse_time("23:59"), Some((23, 59)));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("08"), None);
        assert_eq!(parse_time(""), None);
    }
}
