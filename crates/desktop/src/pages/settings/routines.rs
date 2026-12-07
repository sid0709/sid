//! Settings > Agent > Recorded routines: the steps recorded from a page's menu, each with Replay,
//! Turn into a prompt, Export, Rename and Delete, and a way to import one. A routine never holds
//! a secret: what was typed into a password, card or code field is not recorded.

use browser_core::Routine;

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

const BACK: &str = "agent";

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest || snap.preferences.ai_off {
        return String::new();
    }
    let mut rows = row(
        "Import a routine",
        "Paste a routine that was exported from Sid. Anything typed into a secret field is left out.",
        &sheet("Import", "Import a routine", "", &import_form(), None),
    );
    for routine in &snap.preferences.agent.routines {
        rows.push_str(&routine_row(routine));
    }
    group(
        "Recorded routines",
        "Record steps from a page's menu, then do them again here. A replay goes step by step in front of you, and waits where you must press or type yourself: payments, sign-ins, deletions, messages and secret fields. Passwords, card numbers and codes are never recorded. When a step cannot be done, the agent finishes the rest.",
        &rows,
    )
}

fn routine_row(routine: &Routine) -> String {
    let host = browser_core::web_host(&routine.start).unwrap_or_default();
    let detail = crate::locale::phrase(
        if routine.steps.len() == 1 {
            "{} step · {}"
        } else {
            "{} steps · {}"
        },
        &[&routine.steps.len(), &host],
    );
    let controls = [
        submit("routine-replay", &routine.id, BACK, "Replay"),
        submit("routine-prompt", &routine.id, BACK, "Turn into a prompt"),
        sheet(
            "Export",
            "Export a routine",
            "Copy this text to keep the routine or send it. It holds no password, card number or code.",
            &export_text(routine),
            None,
        ),
        sheet(
            "Rename",
            "Rename a routine",
            "",
            &rename_form(routine),
            Some("pencil"),
        ),
        icon_submit("routine-delete", &routine.id, BACK, "Delete", "trash", false),
    ]
    .concat();
    row(
        data(&routine.name),
        data(&detail),
        &format!(r#"<div class="form-controls">{controls}</div>"#),
    )
}

fn export_text(routine: &Routine) -> String {
    format!(
        r#"<textarea class="field" rows="10" readonly aria-label="{}" style="width:100%;font-family:ui-monospace,monospace">{}</textarea><div class="sheet-actions">{}</div>"#,
        esc(t("Routine as text")),
        esc(&routine.export()),
        cancel_button(),
    )
}

fn rename_form(routine: &Routine) -> String {
    format!(
        r#"<form method="post" action="{}"><!--sid-form-token-->{}{}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("routine-rename", BACK)),
        hidden("id", &routine.id),
        input("name", "Name", &routine.name, "Routine name"),
        cancel_button(),
        esc(t("Save")),
    )
}

fn import_form() -> String {
    format!(
        r#"<form method="post" action="{}"><!--sid-form-token--><textarea class="field" name="text" rows="10" required aria-label="{}" placeholder="{}" style="width:100%;font-family:ui-monospace,monospace"></textarea><div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("routine-import", BACK)),
        esc(t("Routine as text")),
        esc(t("Paste the routine here")),
        cancel_button(),
        esc(t("Import")),
    )
}

#[cfg(test)]
mod tests {
    use browser_core::{Moment, Profile, RoutineAction, RoutineStep, RoutineTarget};

    use super::*;

    fn routine(name: &str) -> Routine {
        Routine::record(
            name,
            "https://tea.example/",
            vec![
                RoutineStep {
                    action: RoutineAction::Navigate {
                        url: "https://tea.example/".into(),
                    },
                    page: String::new(),
                },
                RoutineStep {
                    action: RoutineAction::Type {
                        target: RoutineTarget {
                            role: "textbox".into(),
                            name: "Password".into(),
                            input: "password".into(),
                            ..RoutineTarget::default()
                        },
                        text: "hunter2".into(),
                        secret: false,
                    },
                    page: String::new(),
                },
            ],
            Moment::new(2026, 12, 6, 12, 0).unwrap(),
            &[],
        )
        .unwrap()
    }

    fn snapshot(routines: Vec<Routine>) -> PageSnapshot {
        let mut snap =
            crate::pages::snapshot::snapshot(&Profile::default(), false, "Me", "", false, true);
        snap.preferences.agent.routines = routines;
        snap
    }

    #[test]
    fn a_routine_is_listed_with_its_buttons_and_its_export_holds_no_secret() {
        let html = page(&snapshot(vec![routine("Order <i>tea</i>")]));
        assert!(html.contains("Recorded routines"), "{html}");
        assert!(html.contains("Order &lt;i&gt;tea&lt;/i&gt;"), "{html}");
        assert!(html.contains("2 steps · tea.example"), "{html}");
        for key in [
            "routine-replay",
            "routine-prompt",
            "routine-rename",
            "routine-delete",
            "routine-import",
        ] {
            assert!(html.contains(key), "{key}");
        }
        assert!(html.contains("sid_routine"), "the export is shown: {html}");
        assert!(!html.contains("hunter2"));
    }

    #[test]
    fn the_page_is_in_korean_for_every_part_of_it() {
        let snap = snapshot(vec![routine("Tea"), {
            let mut one = routine("Single");
            one.steps.truncate(1);
            one
        }]);
        let (html, missing) = crate::locale::testing::drawn_in(true, || page(&snap));
        assert!(missing.is_empty(), "no Korean for: {missing:?}");
        assert!(html.contains("기록한 루틴"), "{html}");
        assert!(html.contains("2단계"), "{html}");
        assert!(html.contains("1단계"), "{html}");
    }

    #[test]
    fn a_private_window_and_a_profile_with_ai_off_show_none() {
        let mut snap = snapshot(vec![]);
        snap.guest = true;
        assert!(page(&snap).is_empty());
        let mut snap = snapshot(vec![]);
        snap.preferences.ai_off = true;
        assert!(page(&snap).is_empty());
    }
}
