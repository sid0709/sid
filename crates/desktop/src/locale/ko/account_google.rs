//! Signing in to a Sid account with Google, a computer waiting for the account key, and the requests of other devices
//! (`sid-server/docs/federated-sign-in.md`).

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Sign in with your Google account. Your synced data stays end-to-end encrypted." => {
            "Google 계정으로 로그인합니다. 동기화되는 데이터는 계속 종단 간 암호화됩니다."
        }
        "Continue with Google" => "Google로 계속하기",
        "No Sid account uses {} yet." => "{}을(를) 쓰는 Sid 계정이 아직 없습니다.",
        "No Sid account uses this Google account yet." => {
            "이 Google 계정을 쓰는 Sid 계정이 아직 없습니다."
        }
        "Create your Sid account" => "Sid 계정 만들기",
        "This computer makes your account’s keys" => "이 컴퓨터가 계정 키를 만듭니다",
        "Your synced data is encrypted with keys only your devices hold. Sid shows a recovery key once: keep it, it is the way back if you lose every device." => {
            "동기화되는 데이터는 내 기기만 가진 키로 암호화됩니다. Sid가 복구 키를 한 번 보여 줍니다. 모든 기기를 잃었을 때 되돌아올 방법이니 잘 보관하세요."
        }
        "Ask again" => "다시 요청",
        "Approve this computer on one of your devices" => "내 다른 기기에서 이 컴퓨터를 승인하세요",
        "Open Sid on a device that is signed in. A request appears there; open it to see a code." => {
            "로그인된 기기에서 Sid를 여세요. 요청이 나타나면 열어서 코드를 확인하세요."
        }
        "Code: {}" => "코드: {}",
        "Check that your other device shows the same code, then approve there." => {
            "다른 기기에 같은 코드가 보이는지 확인한 뒤 그 기기에서 승인하세요."
        }
        "The request was denied." => "요청이 거절되었습니다.",
        "The request ran out." => "요청 시간이 지났습니다.",
        "Use your recovery key instead" => "대신 복구 키 사용",
        "Unlock with recovery key" => "복구 키로 열기",
        "Use your password instead" => "대신 비밀번호 사용",
        "Unlock with password" => "비밀번호로 열기",
        "Lost every device and the recovery key?" => "모든 기기와 복구 키를 잃었나요?",
        "Start over" => "처음부터 다시 시작",
        "This makes new keys and erases everything synced to this account. Your other devices are signed out. Sid asks you to sign in with Google again first." => {
            "새 키를 만들고 이 계정에 동기화된 모든 데이터를 지웁니다. 다른 기기는 로그아웃됩니다. 먼저 Google로 다시 로그인하라고 요청합니다."
        }
        "Cancel sign-in" => "로그인 취소",
        "Signed in with Google as {}." => "{}(으)로 Google 로그인했습니다.",
        "Signed in with Google." => "Google로 로그인했습니다.",
        "Finish signing in" => "로그인 마치기",
        "{} · asked {}" => "{} · {}에 요청",
        "Another device is answering it." => "다른 기기가 응답하고 있습니다.",
        "Compare codes…" => "코드 비교…",
        "Show code" => "코드 보기",
        "Deny" => "거절",
        "Not now" => "나중에",
        "Sign-in requests" => "로그인 요청",
        "A device that signed in with Google asks for this account’s key. Approve only your own device, after comparing the codes." => {
            "Google로 로그인한 기기가 이 계정의 키를 요청합니다. 코드를 비교한 뒤 내 기기만 승인하세요."
        }
        "Google sign-in" => "Google 로그인",
        "This account signs in with Google." => "이 계정은 Google로 로그인합니다.",
        "Also sign in to this account with your Google account." => {
            "이 계정에 Google 계정으로도 로그인합니다."
        }
        "Link Google account" => "Google 계정 연결",
        "This permanently deletes your account and its synced data from the server. Sid asks you to sign in with Google again to confirm." => {
            "계정과 동기화된 데이터를 서버에서 영구히 삭제합니다. 확인을 위해 Google로 다시 로그인하라고 요청합니다."
        }
        "Sid account" => "Sid 계정",
        "Continue in your browser to sign in with Google." => {
            "브라우저에서 Google 로그인을 계속하세요."
        }
        "Signed in with Google. Finishing in Sid…" => {
            "Google로 로그인했습니다. Sid에서 마무리하는 중…"
        }
        "A device wants to join your Sid account" => "기기가 Sid 계정에 들어오려고 합니다",
        "{} ({}) asks for your Sid account’s key. Continue only if it is your device and you just signed in on it with Google." => {
            "{}({})이(가) Sid 계정의 키를 요청합니다. 내 기기이고 방금 그 기기에서 Google로 로그인한 경우에만 계속하세요."
        }
        "Does {} show {}?" => "{}에 {}이(가) 보이나요?",
        "Approve only if the other device shows the same code. If the codes differ, someone else may be trying to get in: deny." => {
            "다른 기기에 같은 코드가 보일 때만 승인하세요. 코드가 다르면 다른 사람이 들어오려는 것일 수 있으니 거절하세요."
        }
        "Codes differ — deny" => "코드가 다름 — 거절",
        "Codes match — approve" => "코드가 같음 — 승인",
        "This copy of Sid has no Google sign-in client. Sign in with an email and password instead." => {
            "이 Sid에는 Google 로그인 클라이언트가 없습니다. 이메일과 비밀번호로 로그인하세요."
        }
        "Google did not return a sign-in token." => "Google이 로그인 토큰을 주지 않았습니다.",
        "Touch ID or a Mac password is needed to let a new device into your Sid account, and this Mac has neither set up." => {
            "새 기기를 Sid 계정에 들이려면 Touch ID나 Mac 암호가 필요한데, 이 Mac에는 둘 다 설정되어 있지 않습니다."
        }
        "Account deletion" => "계정 삭제",
        "This account will be deleted on {}." => "이 계정은 {}에 삭제됩니다.",
        "Someone asked on the website, signed in with Google, to delete it. Keep it if that was not you." => {
            "누군가 웹사이트에서 Google로 로그인해 이 계정의 삭제를 요청했습니다. 본인이 아니라면 계정을 유지하세요."
        }
        "Deletion asked for on the website" => "웹사이트에서 요청한 삭제",
        "Someone signed in with Google on the website asked to delete this account and everything synced to it. Delete it here, or keep it if that was not you." => {
            "누군가 웹사이트에서 Google로 로그인해 이 계정과 동기화된 모든 데이터의 삭제를 요청했습니다. 여기서 삭제하거나, 본인이 아니라면 유지하세요."
        }
        "Keep account" => "계정 유지",
        "Delete account…" => "계정 삭제…",
        "Delete your Sid account?" => "Sid 계정을 삭제할까요?",
        "Someone signed in with your Google account on the website and asked to delete this Sid account and everything synced to it. If it was not you, keep the account and secure your Google account." => {
            "누군가 웹사이트에서 내 Google 계정으로 로그인해 이 Sid 계정과 동기화된 모든 데이터의 삭제를 요청했습니다. 본인이 아니라면 계정을 유지하고 Google 계정을 보호하세요."
        }
        "Touch ID or a Mac password is needed to delete your Sid account, and this Mac has neither set up." => {
            "Sid 계정을 삭제하려면 Touch ID나 Mac 암호가 필요한데, 이 Mac에는 둘 다 설정되어 있지 않습니다."
        }
        "The account was not deleted." => "계정을 삭제하지 않았습니다.",
        "Sid is trying to delete your Sid account." => "Sid에서 Sid 계정을 삭제하려고 합니다.",
        "Windows Hello or a PIN is needed to delete your Sid account, and this PC has neither set up." => {
            "Sid 계정을 삭제하려면 Windows Hello나 PIN이 필요한데, 이 PC에는 둘 다 설정되어 있지 않습니다."
        }
        // The Google sign-in's own words (Gmail and Calendar use them too).
        "Sign-in canceled." => "로그인이 취소되었습니다.",
        "Google sign-in timed out." => "Google 로그인 시간이 지났습니다.",
        "Google access was declined." => "Google 접근이 거부되었습니다.",
        "Could not open a local sign-in listener." => {
            "로그인을 받을 로컬 수신기를 열지 못했습니다."
        }
        "Could not configure the sign-in listener." => "로그인 수신기를 설정하지 못했습니다.",
        "Could not find the sign-in listener." => "로그인 수신기를 찾지 못했습니다.",
        "The sign-in listener closed." => "로그인 수신기가 닫혔습니다.",
        "Could not start a secure sign-in." => "안전한 로그인을 시작하지 못했습니다.",
        "Could not open an external browser. Set SID_OAUTH_BROWSER to its executable." => {
            "외부 브라우저를 열지 못했습니다. SID_OAUTH_BROWSER에 실행 파일을 지정하세요."
        }
        _ => return None,
    })
}
