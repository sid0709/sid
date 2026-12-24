//! Account and encrypted sync settings.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Sid Account" => "Sid 계정",
        "Connect your devices and choose what to sync." => {
            "기기를 연결하고 동기화할 데이터를 선택하세요."
        }
        "Accounts are available in regular profile windows." => {
            "일반 프로필 창에서 계정을 사용할 수 있습니다."
        }
        "Your organization has turned off account and sync." => {
            "조직에서 계정 및 동기화를 사용 중지했습니다."
        }
        "Account and sync" => "계정 및 동기화",
        "Account status" => "계정 상태",
        "Contacting the account service…" => "계정 서비스에 연결하는 중…",
        "Sign in to Sid" => "Sid에 로그인",
        "Use an account to connect your devices and choose which data to sync." => {
            "계정으로 기기를 연결하고 동기화할 데이터를 선택하세요."
        }
        "Account credentials" => "계정 로그인 정보",
        "Account server address" => "계정 서버 주소",
        "Device name (optional)" => "기기 이름(선택)",
        "Invite code (only if the server asks for one)" => "초대 코드(서버가 요구할 때만)",
        "Sign in" => "로그인",
        "Sign out" => "로그아웃",
        "Email address" => "이메일 주소",
        "Create account" => "계정 만들기",
        "Keep the recovery key somewhere safe. It is needed if you forget your password." => {
            "비밀번호를 잊었을 때 필요하므로 복구 키를 안전한 곳에 보관하세요."
        }
        "Recover account" => "계정 복구",
        "Enter your recovery key and choose a new password." => {
            "복구 키를 입력하고 새 비밀번호를 정하세요."
        }
        "New to Sid?" => "Sid를 처음 사용하시나요?",
        "Forgot your password?" => "비밀번호를 잊으셨나요?",
        "Recovery key" => "복구 키",
        "Show recovery key" => "복구 키 보기",
        "Save this key before closing Sid." => "Sid를 닫기 전에 이 키를 저장하세요.",
        "Save your recovery key" => "복구 키 저장",
        "Copy recovery key" => "복구 키 복사",
        "I saved it" => "저장했습니다",
        "Sign out of Sid on this device?" => "이 기기에서 Sid 계정을 로그아웃하시겠어요?",
        "Sign out everywhere" => "모든 기기에서 로그아웃",
        "Sign out of Sid on all devices?" => "모든 기기에서 Sid 계정을 로그아웃하시겠어요?",
        "Change password" => "비밀번호 변경",
        "Choose a new password for your Sid account." => "Sid 계정의 새 비밀번호를 정하세요.",
        "Account password" => "계정 비밀번호",
        "Current password" => "현재 비밀번호",
        "New password" => "새 비밀번호",
        "Delete account" => "계정 삭제",
        "This permanently deletes your account and its synced data from the server." => {
            "서버에서 계정과 동기화된 데이터가 영구적으로 삭제됩니다."
        }
        "All signed-in devices" => "로그인된 모든 기기",
        "Permanently delete your Sid account" => "Sid 계정 영구 삭제",
        "Device list" => "기기 목록",
        "No devices to show yet." => "표시할 기기가 없습니다.",
        "Last active {} · {}" => "마지막 활동 {} · {}",
        "This device" => "이 기기",
        "Remove device" => "기기 삭제",
        "Sign this device out and remove its synced tabs?" => {
            "이 기기에서 로그아웃하고 동기화된 탭을 삭제하시겠어요?"
        }
        "Signed in to Sid" => "Sid에 로그인됨",
        "Devices" => "기기",
        "Check your email and password or recovery key." => {
            "이메일 주소와 비밀번호 또는 복구 키를 확인하세요."
        }
        "Too many attempts. Try again in {} seconds." => {
            "시도 횟수가 너무 많습니다. {}초 후에 다시 시도하세요."
        }
        "Too many attempts. Try again later." => {
            "시도 횟수가 너무 많습니다. 잠시 후에 다시 시도하세요."
        }
        "An account already uses that email address." => {
            "이미 이 이메일 주소를 사용하는 계정이 있습니다."
        }
        "This account server is closed to new accounts, or the invite code is wrong." => {
            "이 계정 서버에서는 새 계정을 만들 수 없거나 초대 코드가 틀렸습니다."
        }
        "Your account’s sync storage is full." => "계정의 동기화 저장공간이 가득 찼습니다.",
        "This device was signed out. Sign in again to continue." => {
            "이 기기에서 로그아웃되었습니다. 계속하려면 다시 로그인하세요."
        }
        "Verify your email address to continue." => "계속하려면 이메일 주소를 인증하세요.",
        "Sid couldn’t reach the account server." => "계정 서버에 연결할 수 없습니다.",
        "Check the date and time on this device." => "이 기기의 날짜와 시간을 확인하세요.",
        "Check the account details and try again." => "계정 정보를 확인하고 다시 시도하세요.",
        "This build of Sid couldn’t use the account server’s response." => {
            "현재 Sid 버전에서는 계정 서버의 응답을 사용할 수 없습니다."
        }
        "Sid couldn’t access the system credential store." => {
            "시스템 자격 증명 저장소에 접근할 수 없습니다."
        }
        "The account server couldn’t complete the request. Try again later." => {
            "계정 서버가 요청을 완료하지 못했습니다. 잠시 후에 다시 시도하세요."
        }
        "The account service is busy. Try again shortly." => {
            "계정 서비스가 사용 중입니다. 잠시 후에 다시 시도하세요."
        }
        "Open tabs" => "열린 탭",
        "Passwords" => "비밀번호",
        "Encrypted sync" => "암호화된 동기화",
        "Choose what Sid shares with your signed-in devices. It is encrypted on this device before it syncs." => {
            "로그인한 기기와 공유할 데이터를 선택하세요. 데이터는 이 기기에서 암호화된 뒤 동기화됩니다."
        }
        "Manage what you sync" => "동기화할 항목 관리",
        "Turn on sync?" => "동기화를 사용 설정하시겠습니까?",
        "Sync your bookmarks, passwords, history and more on all your devices. Sid encrypts them on this device before they sync." => {
            "모든 기기에서 북마크, 비밀번호, 방문 기록 등을 동기화합니다. Sid는 동기화하기 전에 이 기기에서 데이터를 암호화합니다."
        }
        "Yes, I’m in" => "사용",
        "No thanks" => "사용 안함",
        "Set up your new Sid profile" => "새 Sid 프로필 설정",
        "Sign in to get your bookmarks, passwords, and more on all your devices." => {
            "로그인하면 모든 기기에서 북마크, 비밀번호 등을 사용할 수 있습니다."
        }
        "Continue without an account" => "계정 없이 계속",
        "Make Sid your own" => "나만의 Sid 만들기",
        "To get your passwords, bookmarks, and more on all your devices, sign in to Sid" => {
            "모든 기기에서 비밀번호, 북마크 등을 사용하려면 Sid에 로그인하세요"
        }
        "Customize profile" => "프로필 맞춤설정",
        "Import bookmarks and settings" => "북마크 및 설정 가져오기",
        "This copy of Sid was built without Google sign-in." => {
            "이 Sid 빌드에는 Google 로그인이 들어 있지 않습니다."
        }
        "Use the email address and password of your Sid account." => {
            "Sid 계정의 이메일 주소와 비밀번호를 입력하세요."
        }
        "Other ways to sign in" => "다른 방법으로 로그인",
        "With an email address and a password, or on another account server." => {
            "이메일 주소와 비밀번호로, 또는 다른 계정 서버에서 로그인합니다."
        }
        "Email and password" => "이메일과 비밀번호",
        "Sync everything" => "모두 동기화",
        "Customize sync" => "동기화 맞춤설정",
        "Syncing…" => "동기화 중…",
        "Last synced {}" => "마지막 동기화 {}",
        "No sync has completed yet." => "아직 완료된 동기화가 없습니다.",
        "Sync status" => "동기화 상태",
        "Last sync error" => "마지막 동기화 오류",
        "Sync now" => "지금 동기화",
        "Sid couldn’t save the local sync state." => "로컬 동기화 상태를 저장할 수 없습니다.",
        "Install extension on this device" => "이 기기에 확장 프로그램 설치",
        "Reading list" => "읽기 목록",
        "Send to device…" => "기기로 보내기…",
        "Share via another app…" => "다른 앱으로 공유…",
        "Sign in to the same Sid account on another device to send tabs to it." => {
            "탭을 보내려면 다른 기기에서 같은 Sid 계정에 로그인하세요."
        }
        "Open account settings" => "계정 설정 열기",
        "Tab sent" => "탭을 보냈습니다",
        "Sid couldn’t send the tab." => "탭을 보낼 수 없습니다.",
        "Tab received from another device" => "다른 기기에서 탭을 받았습니다",
        "Tab received from another device · {}" => "다른 기기에서 탭을 받았습니다 · {}",
        "Dismiss" => "닫기",
        "Received tabs" => "받은 탭",
        "Tabs from other devices" => "다른 기기의 탭",
        "Window {}" => "창 {}",
        "Open all" => "모두 열기",
        "When enabled, saved passwords and their verification codes sync to your signed-in devices." => {
            "사용 설정하면 저장된 비밀번호와 인증 코드가 로그인한 기기에 동기화됩니다."
        }
        "Older synced password" => "이전에 동기화된 비밀번호",
        "Security" => "보안",
        "End-to-end encryption" => "종단간 암호화",
        "Always on for accounts with a password." => "비밀번호 계정은 항상 켜져 있습니다.",
        "Off: signing in is enough on a new device, because Sid keeps a copy of your key." => {
            "꺼짐: Sid가 키 사본을 보관하므로 새 기기는 로그인만 하면 됩니다."
        }
        "Only your devices can read your synced data. A new device needs approval from a device that is already signed in, or your recovery key." => {
            "동기화한 데이터는 내 기기만 읽을 수 있습니다. 새 기기는 이미 로그인한 기기의 승인이나 복구 키가 필요합니다."
        }
        "Turn off end-to-end encryption" => "종단간 암호화 끄기",
        "Sid will keep an encrypted copy of your key, so a new device only needs your sign-in. Sid, or someone who gets into your account, could then read what you sync." => {
            "Sid가 암호화한 키 사본을 보관해 새 기기는 로그인만 하면 됩니다. 그러면 Sid나 내 계정에 들어온 사람이 동기화한 데이터를 읽을 수 있습니다."
        }
        "Turn on end-to-end encryption" => "종단간 암호화 켜기",
        "New devices will need approval from a signed-in device, or your recovery key, and Sid deletes its copy of your key. If you lose every device and the recovery key, your synced data cannot be recovered. Sid asks you to sign in with Google again, then shows a new recovery key to keep." => {
            "새 기기는 로그인한 기기의 승인이나 복구 키가 필요하고, Sid는 보관하던 키 사본을 삭제합니다. 모든 기기와 복구 키를 잃으면 동기화한 데이터는 복구할 수 없습니다. Google로 다시 로그인한 뒤, 보관할 새 복구 키를 보여 줍니다."
        }
        "New devices will need approval from a signed-in device, or your recovery key, and Sid deletes its copy of your key. If you lose every device and the recovery key, your synced data cannot be recovered. Sid asks you to sign in with Microsoft again, then shows a new recovery key to keep." => {
            "새 기기는 로그인한 기기의 승인이나 복구 키가 필요하고, Sid는 보관하던 키 사본을 삭제합니다. 모든 기기와 복구 키를 잃으면 동기화한 데이터는 복구할 수 없습니다. Microsoft로 다시 로그인한 뒤, 보관할 새 복구 키를 보여 줍니다."
        }
        "Sync your bookmarks, passwords, history and more on all your devices. Sid encrypts them on this device before they sync. So that a new device needs only your sign-in, Sid keeps an encrypted copy of your key. To keep the key on your devices only, use end-to-end encryption." => {
            "모든 기기에서 북마크, 비밀번호, 방문 기록 등을 동기화합니다. Sid는 동기화하기 전에 이 기기에서 데이터를 암호화합니다. 새 기기에서 로그인만 하면 되도록 Sid가 암호화한 키 사본을 보관합니다. 키를 내 기기에만 두려면 종단간 암호화를 사용하세요."
        }
        "Use end-to-end encryption" => "종단간 암호화 사용",
        _ => return None,
    })
}
