//! Signing in to a Sid account with Microsoft, and the words a sign-in shares with Google's
//! (`sid-server/docs/federated-sign-in.md` 4.11).

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Continue with Microsoft" => "Microsoft로 계속하기",
        "No Sid account uses this Microsoft account yet." => {
            "이 Microsoft 계정을 쓰는 Sid 계정이 아직 없습니다."
        }
        "This makes new keys and erases everything synced to this account. Your other devices are signed out. Sid asks you to sign in with Microsoft again first." => {
            "새 키를 만들고 이 계정에 동기화된 모든 데이터를 지웁니다. 다른 기기는 로그아웃됩니다. 먼저 Microsoft로 다시 로그인하라고 요청합니다."
        }
        "Signed in with Microsoft as {}." => "{}(으)로 Microsoft 로그인했습니다.",
        "Signed in with Microsoft." => "Microsoft로 로그인했습니다.",
        "A device that signed in to this account asks for its key. Approve only your own device, after comparing the codes." => {
            "이 계정에 로그인한 기기가 계정의 키를 요청합니다. 코드를 비교한 뒤 내 기기만 승인하세요."
        }
        "Microsoft sign-in" => "Microsoft 로그인",
        "This account signs in with Microsoft." => "이 계정은 Microsoft로 로그인합니다.",
        "Also sign in to this account with your Microsoft account." => {
            "이 계정에 Microsoft 계정으로도 로그인합니다."
        }
        "Link Microsoft account" => "Microsoft 계정 연결",
        "This permanently deletes your account and its synced data from the server. Sid asks you to sign in with Microsoft again to confirm." => {
            "계정과 동기화된 데이터를 서버에서 영구히 삭제합니다. 확인을 위해 Microsoft로 다시 로그인하라고 요청합니다."
        }
        "Continue in the new tab to sign in with Microsoft." => {
            "새 탭에서 Microsoft 로그인을 계속하세요."
        }
        "Signed in with Microsoft. Finishing in Sid…" => {
            "Microsoft로 로그인했습니다. Sid에서 마무리하는 중…"
        }
        "{} ({}) asks for your Sid account’s key. Continue only if it is your device and you just signed in on it." => {
            "{}({})이(가) Sid 계정의 키를 요청합니다. 내 기기이고 방금 그 기기에서 로그인한 경우에만 계속하세요."
        }
        "This copy of Sid has no Microsoft sign-in client. Sign in with an email and password instead." => {
            "이 Sid에는 Microsoft 로그인 클라이언트가 없습니다. 이메일과 비밀번호로 로그인하세요."
        }
        "Microsoft did not return a sign-in token." => "Microsoft가 로그인 토큰을 주지 않았습니다.",
        "Microsoft sign-in timed out." => "Microsoft 로그인 시간이 지났습니다.",
        "Microsoft access was declined." => "Microsoft 접근이 거부되었습니다.",
        "Microsoft's authorization address is invalid." => {
            "Microsoft 인증 주소가 올바르지 않습니다."
        }
        _ => return None,
    })
}
