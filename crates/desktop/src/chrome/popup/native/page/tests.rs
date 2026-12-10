use super::lens_search;

#[test]
fn lens_searches_web_images_only() {
    assert_eq!(
        lens_search("https://images.example/cat.png?size=2").as_deref(),
        Some(
            "https://lens.google.com/uploadbyurl?url=https%3A%2F%2Fimages.example%2Fcat.png%3Fsize%3D2"
        )
    );
    assert_eq!(lens_search("data:image/png;base64,AAAA"), None);
}
