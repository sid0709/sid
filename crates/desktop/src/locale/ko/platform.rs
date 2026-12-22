//! Korean for what Sid says on Windows and Linux: the Windows Hello prompt, the keyring, the
//! notification-area icon and its menu, the jump list, sharing and the default-browser steps.
//! Written in the words Chrome, Edge and Whale use on those systems.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // Windows Hello, before a saved card is filled or saved passwords are shown.
        "Fill a saved card in Sid." => "Sid에서 저장된 카드를 입력합니다.",
        "Windows Hello or a PIN is needed to fill a saved card, and this PC has neither set up." => {
            "저장된 카드를 입력하려면 Windows Hello 또는 PIN이 필요하지만, 이 PC에는 둘 다 설정되어 있지 않습니다."
        }
        "Windows Hello or a PIN is needed to see saved passwords, and this PC has neither set up." => {
            "저장된 비밀번호를 보려면 Windows Hello 또는 PIN이 필요하지만, 이 PC에는 둘 다 설정되어 있지 않습니다."
        }
        "Windows Hello or a PIN is needed to unlock a private window, and this PC has neither set up." => {
            "시크릿 창의 잠금을 해제하려면 Windows Hello 또는 PIN이 필요하지만, 이 PC에는 둘 다 설정되어 있지 않습니다."
        }
        "Card autofill was cancelled." => "카드 자동 입력이 취소되었습니다.",
        "Cancelled: saved passwords stay hidden." => "취소됨: 저장된 비밀번호는 계속 숨겨집니다.",
        "The private window stays locked." => "시크릿 창이 계속 잠겨 있습니다.",
        // The line of the Windows Hello prompt: what Sid is about to do.
        "Sid is trying to copy a saved password." => "Sid에서 저장된 비밀번호를 복사하려고 합니다.",
        "Sid is trying to copy a verification code." => "Sid에서 인증 코드를 복사하려고 합니다.",
        "Sid is trying to show a saved password." => "Sid에서 저장된 비밀번호를 표시하려고 합니다.",
        "Sid is trying to export saved passwords." => {
            "Sid에서 저장된 비밀번호를 내보내려고 합니다."
        }
        "Sid is trying to fill a verification code." => "Sid에서 인증 코드를 입력하려고 합니다.",
        "Sid is trying to unlock a private window." => {
            "Sid에서 시크릿 창의 잠금을 해제하려고 합니다."
        }
        "Sid is trying to let a new device into your Sid account." => {
            "Sid에서 새 기기를 Sid 계정에 들이려고 합니다."
        }
        "Windows Hello or a PIN is needed to let a new device into your Sid account, and this PC has neither set up." => {
            "새 기기를 Sid 계정에 들이려면 Windows Hello나 PIN이 필요한데, 이 PC에는 둘 다 설정되어 있지 않습니다."
        }
        "The new device was not let in." => "새 기기를 들이지 않았습니다.",
        // What Windows says when Windows Hello cannot be asked.
        "This PC has no Windows Hello device and no PIN is set up." => {
            "이 PC에는 Windows Hello 장치가 없고 PIN도 설정되어 있지 않습니다."
        }
        "Windows Hello is not set up for this account. Add a PIN in Settings > Accounts > Sign-in options." => {
            "이 계정에는 Windows Hello가 설정되어 있지 않습니다. 설정 > 계정 > 로그인 옵션에서 PIN을 추가하세요."
        }
        "Windows Hello is turned off by your organization." => {
            "조직에서 Windows Hello를 사용하지 않도록 설정했습니다."
        }
        "Windows Hello is busy. Try again in a moment." => {
            "Windows Hello를 사용 중입니다. 잠시 후 다시 시도하세요."
        }
        "Too many wrong tries. Try again later." => {
            "잘못 입력한 횟수가 너무 많습니다. 나중에 다시 시도하세요."
        }
        // The notification-area icon's menu (the other lines are the app menu's own words), and
        // what Settings > System says about running in the background.
        "Open Sid" => "Sid 열기",
        "Open a window again from Sid’s icon in the notification area." => {
            "알림 영역의 Sid 아이콘에서 창을 다시 열 수 있습니다."
        }
        "Needs a desktop that shows notification-area icons. Without one, closing the last window quits Sid." => {
            "알림 영역 아이콘을 표시하는 데스크톱이 필요합니다. 아이콘을 표시하지 않으면 마지막 창을 닫을 때 Sid가 종료됩니다."
        }
        // Settings > Autofill, where the check before showing passwords is another one than the Mac's.
        "To a CSV file other browsers import, after Windows Hello or your PIN. The file is not encrypted." => {
            "Windows Hello 또는 PIN으로 확인한 뒤 다른 브라우저에서 가져올 수 있는 CSV 파일로 내보냅니다. 파일은 암호화되지 않습니다."
        }
        "To a CSV file other browsers import. Not available on Linux yet: Sid cannot check who is at the computer. The file is not encrypted." => {
            "다른 브라우저에서 가져올 수 있는 CSV 파일로 내보냅니다. Linux에서는 아직 사용할 수 없습니다. Sid가 컴퓨터 앞의 사람을 확인할 수 없기 때문입니다. 파일은 암호화되지 않습니다."
        }
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store; showing, copying or exporting them asks for Windows Hello or your PIN." => {
            "로그인 정보는 HTTPS 사이트에 연결됩니다. 비밀번호는 시스템의 자격 증명 저장소로 보호되며, 표시하거나 복사하거나 내보낼 때는 Windows Hello 또는 PIN으로 확인합니다."
        }
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store. Showing, copying or exporting them is not available on Linux yet, because Sid cannot check who is at the computer." => {
            "로그인 정보는 HTTPS 사이트에 연결됩니다. 비밀번호는 시스템의 자격 증명 저장소로 보호됩니다. Sid가 컴퓨터 앞의 사람을 확인할 수 없어 Linux에서는 아직 비밀번호를 표시하거나 복사하거나 내보낼 수 없습니다."
        }
        // The taskbar button's jump list on Windows.
        "Open a new Sid window" => "새 Sid 창 열기",
        "Open a new private Sid window" => "새 Sid 시크릿 창 열기",
        "Recently closed" => "최근에 닫은 탭",
        // Sharing on Linux, which has no system share panel.
        "Share this page" => "이 페이지 공유",
        "Send by Mail" => "메일로 보내기",
        "Could not share this page" => "이 페이지를 공유할 수 없습니다",
        "OK" => "확인",
        "Cancel" => "취소",
        // The card that offers to make Sid the default browser.
        "Make Sid your default browser" => "Sid를 기본 브라우저로 설정하세요",
        "Links from other apps will open here, ready for Sid to work on." => {
            "다른 앱에서 연 링크가 여기에서 열리고, Sid가 바로 이어서 작업할 수 있습니다."
        }
        "Don’t ask again" => "다시 묻지 않기",
        // The default browser and the keyring, as the platform crates word them.
        "Sid runs in a sandbox, so it cannot set the default browser itself: choose Sid in your desktop's Default Applications settings." => {
            "Sid가 샌드박스에서 실행 중이라 기본 브라우저를 직접 설정할 수 없습니다. 데스크톱의 기본 애플리케이션 설정에서 Sid를 선택하세요."
        }
        "Your desktop rejected the default browser change." => {
            "데스크톱에서 기본 브라우저 변경을 거부했습니다."
        }
        "Your desktop’s keyring is locked. Unlock it, then try again." => {
            "데스크톱의 키링이 잠겨 있습니다. 잠금을 해제한 뒤 다시 시도하세요."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn the_windows_hello_sentences_have_korean() {
        for english in [
            "Fill a saved card in Sid.",
            "Card autofill was cancelled.",
            "Cancelled: saved passwords stay hidden.",
            "The private window stays locked.",
            "Sid is trying to export saved passwords.",
            "Sid is trying to unlock a private window.",
            "Windows Hello is busy. Try again in a moment.",
        ] {
            assert!(word(english).is_some(), "{english}");
        }
        assert_eq!(word("Something else"), None);
    }
}
