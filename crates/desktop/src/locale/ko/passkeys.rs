//! Korean for the passkeys row of Settings > Passwords and autofill.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Passkeys" => "패스키",
        "A site’s passkey can be made and used in iCloud Keychain, on a phone, or on a security key." => {
            "사이트의 패스키를 iCloud 키체인, 휴대폰, 보안 키에서 만들고 쓸 수 있습니다."
        }
        "On a phone (scan the code the site shows) or a security key. Passkeys in iCloud Keychain need a build signed with Apple’s browser passkey entitlement." => {
            "휴대폰(사이트가 보여 주는 코드를 스캔)이나 보안 키로 쓸 수 있습니다. iCloud 키체인 패스키는 Apple의 브라우저 패스키 권한으로 서명한 빌드에서만 쓸 수 있습니다."
        }
        "With Windows Hello, on a phone, or on a security key." => {
            "Windows Hello, 휴대폰, 보안 키로 쓸 수 있습니다."
        }
        "On a phone (scan the code the site shows) or a security key." => {
            "휴대폰(사이트가 보여 주는 코드를 스캔)이나 보안 키로 쓸 수 있습니다."
        }
        _ => return None,
    })
}
