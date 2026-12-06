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
    assert_eq!(filter(&models, "", false), (vec![0, 1], None));
    assert_eq!(filter(&models, "", true), (vec![0], None));
    assert_eq!(filter(&models, "luna openai", false), (vec![0], None));
    assert_eq!(filter(&models, " text/only ", false), (vec![1], None));
    assert_eq!(
        filter(&models, "new/model", false),
        (Vec::new(), Some("new/model".into()))
    );
    assert_eq!(filter(&models, "new model", false), (Vec::new(), None));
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
