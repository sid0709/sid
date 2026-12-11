use crate::locale::testing::drawn_in;

use super::*;

#[test]
fn the_vaults_sentences_read_as_it_wrote_them_in_english() {
    for count in [1, 2, 7] {
        assert_eq!(offer_words(count), memory_vault::asks::offer(count));
    }
    for said in [
        "Kept in your vault as Phone.",
        "Kept privately in your vault as Phone.",
        "Sent to the run. It could not be kept in your vault.",
        "A sentence the vault may write later.",
    ] {
        assert_eq!(kept_words(said), said);
    }
    for saved in [
        "Saved to your answers: Are you over 18? — Yes",
        "Saved to your answers: Are you over 18? — No",
        "A sentence the vault may write later.",
    ] {
        assert_eq!(saved_words(saved), saved);
    }
}

#[test]
fn the_vaults_sentences_are_told_in_korean_with_their_titles() {
    let (said, missing) = drawn_in(true, || {
        [
            offer_words(1),
            offer_words(3),
            kept_words("Kept in your vault as Phone."),
            kept_words("Kept privately in your vault as Phone."),
            kept_words("Sent to the run. It could not be kept in your vault."),
            saved_words("Saved to your answers: Are you over 18? — Yes"),
        ]
    });
    assert!(missing.is_empty(), "no Korean for {missing:?}");
    assert!(said[0].contains("답변 1개") && said[1].contains("답변 3개"));
    assert!(said[2].contains("‘Phone’") && said[3].contains("‘Phone’"));
    assert!(said[5].contains("Are you over 18?") && said[5].ends_with("예"));
    assert!(said.iter().all(|line| !line.contains("{}")));
}
