//! Chrome on this computer, brought along when sync turns on, and the extensions to install.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Brought from Chrome: {} bookmarks, {} history entries, {} extensions, {} passwords and {} addresses." => {
            "Chrome에서 가져옴: 북마크 {}개, 방문 기록 {}개, 확장 프로그램 {}개, 비밀번호 {}개, 주소 {}개."
        }
        "macOS keeps Chrome’s bookmarks, history and extensions from Sid. Drag Sid into System Settings > Privacy & Security > Full Disk Access, as the card under System Settings shows, then quit and reopen Sid: they come along at the next sync." => {
            "macOS가 Chrome의 북마크, 방문 기록, 확장 프로그램을 Sid가 읽지 못하게 막고 있습니다. 시스템 설정 아래에 뜨는 카드를 따라 Sid를 시스템 설정 > 개인정보 보호 및 보안 > 전체 디스크 접근 권한 목록으로 끌어다 놓은 다음, Sid를 종료했다가 다시 여세요. 다음 동기화 때 함께 가져옵니다."
        }
        "Sid needs it to bring Chrome’s bookmarks, history and extensions." => {
            "Sid가 Chrome의 북마크, 방문 기록, 확장 프로그램을 가져오려면 이 권한이 필요합니다."
        }
        "Chrome’s data comes along when Sid opens again." => {
            "Sid가 다시 열리면 Chrome의 데이터를 가져옵니다."
        }
        "The data of {} extensions came along from Chrome." => {
            "확장 프로그램 {}개의 데이터를 Chrome에서 가져왔습니다."
        }
        "Sid found no Chrome profile on this computer to bring." => {
            "이 컴퓨터에서 가져올 Chrome 프로필을 찾지 못했습니다."
        }
        "Add the extensions from the list under Sync status: each opens its Chrome Web Store page." => {
            "확장 프로그램은 Sync status 아래 목록에서 추가하세요. 각각 Chrome 웹 스토어 페이지가 열립니다."
        }
        _ => return None,
    })
}
