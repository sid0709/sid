use super::*;

#[test]
fn the_licence_row_does_not_claim_a_license_the_repository_does_not_have() {
    let notices = credits();
    assert!(!notices.contains("MIT or Apache"), "{notices}");
    assert!(notices.contains("All rights reserved"));
}
