use super::*;

fn model(id: &str, name: &str, images: bool) -> CatalogModel {
    CatalogModel {
        id: id.into(),
        name: name.into(),
        inputs: if images {
            vec!["text".into(), "image".into()]
        } else {
            vec!["text".into()]
        },
        ..CatalogModel::default()
    }
}

#[test]
fn the_list_is_searched_by_every_word_and_offers_a_typed_id() {
    let models = [
        model("openai/gpt-6-luna", "OpenAI: GPT-6 Luna", true),
        model("text/only", "Words Alone", false),
    ];
    assert_eq!(filter(&models, "", false, None), (vec![0, 1], None));
    assert_eq!(filter(&models, "", true, None), (vec![0], None));
    assert_eq!(filter(&models, "luna openai", false, None), (vec![0], None));
    assert_eq!(filter(&models, " text/only ", false, None), (vec![1], None));
    assert_eq!(
        filter(&models, "new/model", false, None),
        (Vec::new(), Some("new/model".into()))
    );
    assert_eq!(
        filter(&models, "new model", false, None),
        (Vec::new(), None)
    );
}

#[test]
fn a_plan_lists_and_offers_only_the_models_its_program_runs() {
    let models = [
        model("openai/gpt-6-luna", "OpenAI: GPT-6 Luna", true),
        model(
            "anthropic/claude-sonnet-5.5",
            "Anthropic: Claude Sonnet 5.5",
            true,
        ),
        model(
            "anthropic/claude-opus-5.5",
            "Anthropic: Claude Opus 5.5",
            true,
        ),
    ];
    let claude = Some(Subscription::Claude);
    assert_eq!(filter(&models, "", false, claude), (vec![1, 2], None));
    assert_eq!(filter(&models, "opus", false, claude), (vec![2], None));
    // The id of another company, typed, is not offered; this company's is.
    assert_eq!(
        filter(&models, "openai/new", false, claude),
        (Vec::new(), None)
    );
    assert_eq!(
        filter(&models, "anthropic/new", false, claude),
        (Vec::new(), Some("anthropic/new".into()))
    );
    // With no plan, the list is whole.
    assert_eq!(filter(&models, "", false, None).0, vec![0, 1, 2]);
}

#[test]
fn the_chip_says_the_model_that_runs_and_on_a_plan_how_hard_it_thinks() {
    let claude = Some(Subscription::Claude);
    assert_eq!(
        driving_label(None, "openai/gpt-6-luna", "high"),
        "gpt-6-luna"
    );
    // A model of another company is not what the plan runs: its standard one is.
    assert_eq!(
        driving_label(claude, "openai/gpt-6-luna", ""),
        "Sonnet · Low"
    );
    assert_eq!(
        driving_label(claude, "anthropic/claude-opus-5.5", "xhigh"),
        "claude-opus-5.5 · Extra high"
    );
    // An effort the program does not take is the least.
    assert_eq!(
        driving_label(claude, "anthropic/claude-opus-5.5", "bogus"),
        "claude-opus-5.5 · Low"
    );
    assert_eq!(effort_label("max"), "Max");
}

#[test]
fn the_efforts_of_a_plan_are_told_in_korean() {
    let (said, missing) = crate::locale::testing::drawn_in(true, || {
        Subscription::Claude
            .efforts()
            .iter()
            .map(|effort| effort_label(effort))
            .collect::<Vec<_>>()
            .join("|")
    });
    assert!(missing.is_empty(), "no Korean for {missing:?}");
    assert_eq!(said, "낮음|보통|높음|매우 높음|최대");
}

#[test]
fn a_short_window_shrinks_the_list_and_the_detail_together() {
    assert_eq!(heights(600.), (LIST, DETAIL));
    let (list, detail) = heights(300.);
    assert!(list < LIST && detail < DETAIL);
    assert!((list + detail - 300.).abs() < 0.01);
}

#[test]
fn the_search_says_how_many_models_it_has_in_each_language() {
    assert_eq!(placeholder(312), "Search 312 models");
    let (korean, missing) = crate::locale::testing::drawn_in(true, || placeholder(312));
    assert!(missing.is_empty(), "no Korean for {missing:?}");
    assert_eq!(korean, "모델 312개 검색");
}
