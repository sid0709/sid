use super::*;

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn names_the_archive_for_each_platform() {
    assert_eq!(
        archive_name("macos", "aarch64").as_deref(),
        Some("SID-macos-arm64.zip")
    );
    assert_eq!(
        archive_name("windows", "x86_64").as_deref(),
        Some("SID-windows-x86_64.zip")
    );
    assert_eq!(
        archive_name("linux", "x86_64").as_deref(),
        Some("SID-linux-x86_64.tar.gz")
    );
    assert_eq!(archive_name("freebsd", "x86_64"), None);
}

#[test]
fn reads_checksums_in_text_and_binary_modes() {
    let sums =
        format!("{ABC_SHA256}  SID-linux-x86_64.tar.gz\n{ABC_SHA256} *SID-windows-x86_64.zip\n");
    assert_eq!(
        checksum_for(&sums, "SID-windows-x86_64.zip").unwrap(),
        ABC_SHA256
    );
    assert!(checksum_for(&sums, "SID-macos-arm64.zip").is_err());
}

#[test]
fn hashes_the_archive_bytes() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("abc");
    fs::write(&path, b"abc").expect("write fixture");
    assert_eq!(sha256_file(&path).unwrap(), ABC_SHA256);
}

#[test]
fn only_takes_assets_from_this_repository() {
    let release = serde_json::json!({ "assets": [
        { "name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS" },
        { "name": "SHA256SUMS", "browser_download_url":
            "https://github.com/sid0709/sid/releases/download/v9.0.0/SHA256SUMS" },
    ]});
    let found = asset(&release, "SHA256SUMS").expect("release asset");
    assert!(found.url.starts_with(DOWNLOAD_PREFIX));
    let foreign = serde_json::json!({ "assets": [
        { "name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS" },
    ]});
    assert!(asset(&foreign, "SHA256SUMS").is_none());
}
