//! Korean for the extension pages and the menu of extensions: the Chrome runtime switch, the
//! installed list, and what an extension may do, in the words Chrome's own prompt uses.

/// The Korean for an English text of the extensions.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The page.
        "Use Chrome runtime (needed for extensions)" => "Chrome 런타임 사용(확장 프로그램에 필요)",
        "Pages are made in Chrome's own style, which runs extensions. A change applies when Sid starts again." => {
            "페이지를 Chrome 고유의 방식으로 만들며, 이 방식에서 확장 프로그램이 실행됩니다. 변경 사항은 Sid를 다시 시작하면 적용됩니다."
        }
        "Extensions are not running: this system cannot make pages of Chrome style, or Sid was started with SID_RUNTIME_STYLE=alloy." => {
            "확장 프로그램이 실행되지 않습니다. 이 시스템에서는 Chrome 방식의 페이지를 만들 수 없거나 Sid가 SID_RUNTIME_STYLE=alloy로 시작되었습니다."
        }
        "Extensions do not run while this is off. Turn it on and start Sid again." => {
            "이 설정이 꺼져 있으면 확장 프로그램이 실행되지 않습니다. 켠 뒤 Sid를 다시 시작하세요."
        }
        "Find extensions and add them to Sid." => "확장 프로그램을 찾아 Sid에 추가하세요.",
        "Turn extensions on or off, remove them and see their errors. Turn on Developer mode there to load an unpacked extension." => {
            "확장 프로그램을 켜거나 끄고, 삭제하고, 오류를 확인합니다. 압축 해제된 확장 프로그램을 로드하려면 그곳에서 개발자 모드를 켜세요."
        }
        "The keys of the extensions that have commands." => {
            "명령이 있는 확장 프로그램의 단축키입니다."
        }
        "Find extensions in the Chrome Web Store." => {
            "Chrome Web Store에서 확장 프로그램을 찾아보세요."
        }
        // One extension.
        "Pinned to the toolbar" => "도구 모음에 고정됨",
        "Loaded from a folder" => "폴더에서 로드됨",
        "Allowed in private windows" => "시크릿 창에서 허용됨",
        "Can read and change every site" => "모든 사이트에서 읽고 변경할 수 있음",
        "Can read and change {}" => "{}에서 읽고 변경할 수 있음",
        "Pin to toolbar" => "도구 모음에 고정",
        // The status line.
        "Extensions change when Sid starts again." => {
            "확장 프로그램 설정은 Sid를 다시 시작하면 바뀝니다."
        }
        "Chromium would not change the toolbar's extensions." => {
            "Chromium에서 도구 모음의 확장 프로그램을 바꾸지 못했습니다."
        }
        // The menu of extensions in the toolbar.
        "Extensions need the Chrome runtime. Turn it on in Settings." => {
            "확장 프로그램을 쓰려면 Chrome 런타임이 필요합니다. 설정에서 켜세요."
        }
        "Chrome runtime settings" => "Chrome 런타임 설정",
        "Extensions are not available on Linux yet." => {
            "Linux에서는 아직 확장 프로그램을 사용할 수 없습니다."
        }
        "None yet in this profile. Find extensions in the Chrome Web Store." => {
            "이 프로필에는 아직 없습니다. Chrome Web Store에서 확장 프로그램을 찾아보세요."
        }
        "Could not open the extension" => "확장 프로그램을 열 수 없습니다",
        // What an extension may do (Chrome's own prompt says these).
        "Use the page you are on when you press its button" => "버튼을 누르면 현재 페이지를 사용",
        "Read and change your bookmarks" => "북마크 읽기 및 변경",
        "Delete your browsing data" => "인터넷 사용 기록 삭제",
        "Read what you copy" => "복사한 내용 읽기",
        "Change what you copy" => "복사한 내용 변경",
        "Change what sites may do, such as show pop-ups" => "사이트 권한(예: 팝업 표시) 변경",
        "Read and change your cookies" => "쿠키 읽기 및 변경",
        "Read and change anything on the pages you visit" => {
            "방문하는 페이지의 모든 내용 읽기 및 변경"
        }
        "Block content on pages" => "페이지의 콘텐츠 차단",
        "See which pages it blocked content on" => "콘텐츠를 차단한 페이지 확인",
        "Block content on the sites it can reach" => "접근 가능한 사이트의 콘텐츠 차단",
        "Manage your downloads" => "다운로드 관리",
        "Open the files you downloaded" => "다운로드한 파일 열기",
        "Read the icons of the sites you visit" => "방문한 사이트의 아이콘 읽기",
        "Know where you are" => "내 위치 확인",
        "Read and change your browsing history" => "방문 기록 읽기 및 변경",
        "Know the account you sign in with" => "로그인한 계정 확인",
        "Manage your other extensions" => "다른 확장 프로그램 관리",
        "Talk to other programs on this computer" => "이 컴퓨터의 다른 프로그램과 통신",
        "Show notifications" => "알림 표시",
        "Save pages you visit" => "방문한 페이지 저장",
        "Change your privacy settings" => "개인정보 보호 설정 변경",
        "Control how Sid connects to the internet" => "Sid의 인터넷 연결 방식 제어",
        "Read the tabs you closed lately" => "최근에 닫은 탭 확인",
        "Show a panel beside the page" => "페이지 옆에 패널 표시",
        "Read your computer's processor use" => "컴퓨터의 프로세서 사용량 확인",
        "Read your displays' details" => "디스플레이 정보 확인",
        "Read your computer's memory use" => "컴퓨터의 메모리 사용량 확인",
        "Read your disks' details" => "디스크 정보 확인",
        "Capture the page you are on" => "현재 페이지 캡처",
        "Manage your tab groups" => "탭 그룹 관리",
        "See the address and title of the pages you have open" => {
            "열려 있는 페이지의 주소와 제목 확인"
        }
        "See the sites you visit most" => "자주 방문하는 사이트 확인",
        "See the pages you visit" => "방문하는 페이지 확인",
        "See the requests pages make" => "페이지가 보내는 요청 확인",
        "Answer a site's request to sign in" => "사이트의 로그인 요청에 응답",
        "Block or change the requests pages make" => "페이지가 보내는 요청 차단 또는 변경",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn every_thing_an_extension_may_do_has_its_korean() {
        for text in engine_cef::extension_permission_texts() {
            assert!(word(text).is_some(), "no Korean for {text:?}");
        }
    }
}
