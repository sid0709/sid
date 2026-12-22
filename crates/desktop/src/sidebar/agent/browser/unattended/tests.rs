use browser_core::{Ask, Refusal, Sensitivity};
use sid_harness::action::{Commit, Target};

use super::*;

#[test]
fn approval_is_for_one_document_even_after_a_same_address_reload() {
    let address = "https://example.org/form";
    let observed = ("first-loader".into(), address.into());
    let frame = |loader: &str, url: &str| serde_json::json!({"frameTree": {"frame": {"loaderId": loader, "url": url}}});
    assert!(approved_document_is_current(
        &frame("first-loader", address),
        Some(&observed)
    ));
    assert!(!approved_document_is_current(
        &frame("second-loader", address),
        Some(&observed)
    ));
    assert!(!approved_document_is_current(
        &frame("first-loader", "https://example.org/other"),
        Some(&observed)
    ));
    assert!(!approved_document_is_current(
        &frame("first-loader", address),
        None
    ));
}

#[test]
fn approval_checks_the_fragment_reported_separately_by_chromium() {
    let observed = ("loader".into(), "https://example.org/form#start".into());
    let mut frame = serde_json::json!({"frameTree": {"frame": {
        "loaderId": "loader", "url": "https://example.org/form", "urlFragment": "#start"
    }}});
    assert!(approved_document_is_current(&frame, Some(&observed)));
    frame["frameTree"]["frame"]["urlFragment"] = serde_json::json!("#confirm");
    assert!(!approved_document_is_current(&frame, Some(&observed)));
    frame["frameTree"]["frame"]["urlFragment"] = Value::Null;
    assert!(!approved_document_is_current(&frame, Some(&observed)));
}

fn click(role: &str, name: &str) -> Action {
    let mut action = Action::new(
        "s1a1",
        Kind::Click {
            x: 1.,
            y: 1.,
            modifiers: String::new(),
        },
    );
    action.target = Some(Target {
        id: 4,
        role: role.into(),
        name: name.into(),
        ..Target::default()
    });
    action
}

fn verdict(action: &Action, page: &str, sites: &[&str]) -> Verdict {
    let sites: Vec<String> = sites.iter().map(|site| (*site).to_owned()).collect();
    judge_action(action, page, &sites).unwrap()
}

#[test]
fn a_link_the_model_did_not_flag_runs_and_a_button_waits() {
    assert_eq!(
        verdict(
            &click("link", "Seoul"),
            "https://w.example/",
            &["w.example"]
        ),
        Verdict::Allow
    );
    assert_eq!(
        verdict(
            &click("button", "More"),
            "https://w.example/",
            &["w.example"]
        ),
        Verdict::Ask(Ask::Click)
    );
    let mut flagged = click("link", "Continue");
    flagged.commits = true;
    assert_eq!(
        verdict(&flagged, "https://w.example/", &["w.example"]),
        Verdict::Ask(Ask::Committing)
    );
    let mut paying = click("link", "Next");
    paying.commit = Commit::Pay;
    assert_eq!(
        verdict(&paying, "https://w.example/", &["w.example"]),
        Verdict::Ask(Ask::Committing)
    );
    assert_eq!(
        verdict(
            &click("link", "회원 탈퇴"),
            "https://w.example/",
            &["w.example"]
        ),
        Verdict::Ask(Ask::Serious(Sensitivity::Delete))
    );
}

#[test]
fn a_script_of_skills_is_held_to_every_site_its_skills_reach() {
    let eval = |skills: &[&str], origin: &str| {
        Action::new(
            "a",
            Kind::Eval {
                origin: origin.into(),
                source: "return 1;".into(),
                write: false,
                skills: skills.iter().map(|name| (*name).to_owned()).collect(),
                allowed: Vec::new(),
            },
        )
    };
    assert_eq!(verdict(&eval(&["gmail"], ""), "", &["mail.google.com"]), Verdict::Allow);
    assert_eq!(
        verdict(&eval(&["gmail", "google-accounts"], ""), "", &["google.com"]),
        Verdict::Allow,
        "a site's subdomains are the site's"
    );
    assert!(matches!(
        verdict(&eval(&["gmail", "slack"], ""), "", &["mail.google.com"]),
        Verdict::Refuse(Refusal::OutsideSites)
    ));
    assert!(matches!(
        verdict(&eval(&["gmail"], "https://evil.example"), "", &["mail.google.com"]),
        Verdict::Refuse(Refusal::OutsideSites)
    ));
}

#[test]
fn an_address_is_read_as_the_browser_reads_it_before_it_is_checked() {
    let go = |url: &str| Action::new("a", Kind::Navigate { url: url.into() });
    // The address is made the way the browser makes it (the host in lower case, a path of at
    // least a slash) before the sites are checked.
    assert_eq!(
        verdict(&go("HTTPS://W.Example/seoul"), "", &["w.example"]),
        Verdict::Allow
    );
    assert!(matches!(
        verdict(&go("https://evil.example/"), "", &["w.example"]),
        Verdict::Refuse(Refusal::OutsideSites)
    ));
    // The browser opens web addresses with a scheme only, so these are no address.
    for odd in [
        "w.example/seoul",
        "https://me:secret@w.example/",
        "javascript:alert(1)",
    ] {
        assert!(
            matches!(
                verdict(&go(odd), "", &["w.example"]),
                Verdict::Refuse(Refusal::NotWeb)
            ),
            "{odd}"
        );
    }
    let search = Action::new("a", Kind::Search { query: "x".into() });
    assert!(matches!(
        verdict(&search, "", &["w.example"]),
        Verdict::Refuse(_)
    ));
}

#[test]
fn what_the_owner_is_shown_never_holds_a_secret() {
    let typed = |text: &str, secret: bool, vault: Option<&str>| {
        let mut action = Action::new(
            "a",
            Kind::Type {
                text: text.into(),
                secret,
                vault: vault.map(str::to_owned),
            },
        );
        action.label = "Search".into();
        describe(&action)
    };
    assert_eq!(
        typed("seoul weather", false, None),
        "Search “seoul weather”"
    );
    assert_eq!(typed("hunter2", true, None), "Search •••");
    assert_eq!(typed("", false, Some("phone")), "Search •••");
    let long = "x".repeat(500);
    assert!(typed(&long, false, None).chars().count() < 160);
}

#[test]
fn the_kinds_the_browser_refuses_itself_are_not_judged() {
    let action = Action::new(
        "a",
        Kind::NewTab {
            url: "https://a.example/".into(),
            background: false,
        },
    );
    assert!(step_of(&action, None).is_none());
}

#[test]
fn a_file_is_downloaded_only_from_the_tasks_sites() {
    let from = |url: &str| Action::new("a", Kind::Download { url: url.into() });
    assert_eq!(verdict(&from("https://W.example/a.pdf"), "https://w.example/", &["w.example"]), Verdict::Allow);
    assert!(matches!(verdict(&from("https://evil.example/a.pdf"), "https://w.example/", &["w.example"]), Verdict::Refuse(Refusal::OutsideSites)));
    assert!(matches!(verdict(&from("file:///etc/hosts"), "https://w.example/", &["w.example"]), Verdict::Refuse(Refusal::NotWeb)));
    // By a link it is no click: where the link leads is what is judged.
    let mut link = click("link", "Price list");
    link.kind = Kind::Download { url: "https://evil.example/list.pdf".into() };
    assert!(matches!(verdict(&link, "https://w.example/", &["w.example"]), Verdict::Refuse(Refusal::OutsideSites)));
}

#[test]
fn a_picture_of_a_page_the_task_reads_is_kept() {
    let keep = Action::new("a", Kind::Capture { name: "seoul.png".into(), whole: true });
    assert_eq!(verdict(&keep, "", &["w.example"]), Verdict::Allow);
}
