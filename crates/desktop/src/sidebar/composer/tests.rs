use super::*;

#[test]
fn a_tab_and_a_model_are_named_shortly() {
    assert_eq!(
        site_name("https://www.example.com/a?b"),
        Some("example.com".into())
    );
    assert_eq!(
        site_name("http://127.0.0.1:8000/"),
        Some("127.0.0.1".into())
    );
    assert_eq!(site_name("sid://settings/agent"), None);
    assert_eq!(site_name("sid:newtab"), None);
    assert_eq!(short_name("openai/gpt-6-luna"), "gpt-6-luna");
    assert_eq!(short_name("typed/"), "typed");
    assert_eq!(short_name("bare"), "bare");
}

#[test]
fn a_run_adds_stop_and_drops_the_chevrons() {
    // A name of 100 makes a chip of 149.6, an asking of 50 a pill of 97.5; a run takes the
    // chevrons' 14 from each.
    let close = |width: f32, expected: f32| (width - expected).abs() < 0.01;
    assert!(close(
        row_width(100., 50., false),
        28. + 149.6 + 97.5 + 32. + 16.
    ));
    assert!(close(
        row_width(100., 50., true),
        28. + 135.6 + 83.5 + 32. + 32. + 20.
    ));
}

#[test]
fn what_the_controls_say_is_told_in_korean() {
    let (said, missing) = crate::locale::testing::drawn_in(true, || {
        ([BLIND, ASKS, DECIDES, READS].map(t), model_help(None))
    });
    assert!(missing.is_empty(), "no Korean for {missing:?}");
    let korean = |text: &str| {
        text.chars()
            .any(|letter| ('\u{ac00}'..='\u{d7a3}').contains(&letter))
    };
    assert!(said.0.into_iter().all(korean) && korean(&said.1));
}
