//! The picture of the account a person signs in to Sid with, which becomes the profile's picture as the Google
//! account's does in Chrome: fetched from the provider once, right after the sign-in, and made into the small square
//! PNG the profile keeps (`browser_core::ProfileIdentity::picture`), which syncs end-to-end encrypted with the
//! profile's name and color.

use std::io::Cursor;

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use image::{ImageFormat, imageops::FilterType};
use serde_json::Value;

use super::http;

/// The side of the square a picture is kept at, in pixels: twice the largest mark Sid draws.
pub(crate) const SIDE: u32 = 96;
/// The largest picture read from a provider.
const MAX_DOWNLOAD: u64 = 4 * 1024 * 1024;
/// Microsoft Graph's photo of the signed-in person.
const GRAPH_PHOTO: &str = "https://graph.microsoft.com/v1.0/me/photo/$value";

/// Google's picture: the address in the ID token's `picture` claim, on Google's own picture host. The token came
/// straight from Google's token address over TLS, so its claims may be read without checking its signature
/// (OpenID Connect Core 3.1.3.7); the account server checks the token itself.
pub(crate) fn google(id_token: &str) -> Option<String> {
    let address = google_address(id_token)?;
    kept(&download(address.as_str(), None)?)
}

/// Microsoft's picture: Graph's photo of the person, with the sign-in's access token. A person without a photo has
/// none (Graph answers 404).
pub(crate) fn microsoft(access_token: &str) -> Option<String> {
    kept(&download(GRAPH_PHOTO, Some(access_token))?)
}

fn google_address(id_token: &str) -> Option<url::Url> {
    let claims = id_token.split('.').nth(1)?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).ok()?).ok()?;
    let address = url::Url::parse(claims["picture"].as_str()?).ok()?;
    let google = address
        .host_str()
        .is_some_and(|host| host.ends_with(".googleusercontent.com"));
    (address.scheme() == "https" && google).then_some(address)
}

fn download(address: &str, bearer: Option<&str>) -> Option<Vec<u8>> {
    let mut request = http::agent().get(address);
    if let Some(token) = bearer {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    let mut response = request.call().ok()?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .ok()
}

/// A picture as the profile keeps it: decoded, cut to its middle square, scaled to [`SIDE`] and written as PNG, in
/// base64. Nothing for what is not an image.
pub(crate) fn kept(bytes: &[u8]) -> Option<String> {
    let image = image::load_from_memory(bytes).ok()?;
    let side = image.width().min(image.height());
    if side == 0 {
        return None;
    }
    let square = image.crop_imm(
        (image.width() - side) / 2,
        (image.height() - side) / 2,
        side,
        side,
    );
    let small = image::DynamicImage::ImageRgba8(
        square
            .resize_exact(SIDE, SIDE, FilterType::Triangle)
            .to_rgba8(),
    );
    let mut png = Vec::new();
    small
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(STANDARD.encode(png)).filter(|text| browser_core::is_picture(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn token(claims: Value) -> String {
        format!(
            "e30.{}.c2ln",
            URL_SAFE_NO_PAD.encode(claims.to_string().as_bytes())
        )
    }

    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbImage::from_pixel(width, height, image::Rgb([30, 120, 200]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Jpeg)
            .unwrap();
        bytes
    }

    #[test]
    fn googles_picture_is_read_from_the_token_and_only_from_googles_host() {
        let good = "https://lh3.googleusercontent.com/a/ACg8ocK=s96-c";
        assert_eq!(
            google_address(&token(json!({ "picture": good }))).map(String::from),
            Some(good.to_owned())
        );
        for bad in [
            json!({ "picture": "http://lh3.googleusercontent.com/a/x" }),
            json!({ "picture": "https://evil.example/googleusercontent.com" }),
            json!({ "picture": "https://googleusercontent.com.evil.example/a" }),
            json!({ "picture": 3 }),
            json!({}),
        ] {
            assert_eq!(google_address(&token(bad)), None);
        }
        assert_eq!(google_address("not a token"), None);
    }

    #[test]
    fn a_picture_is_kept_as_a_small_square_png() {
        let kept = kept(&jpeg(400, 300)).expect("a picture");
        assert!(browser_core::is_picture(&kept));
        let png = STANDARD.decode(&kept).unwrap();
        let image = image::load_from_memory_with_format(&png, ImageFormat::Png).unwrap();
        assert_eq!((image.width(), image.height()), (SIDE, SIDE));
        assert_eq!(super::kept(b"<html>not a picture</html>"), None);
        assert_eq!(super::kept(&[]), None);
    }
}
