//! Korean for Sid's menus and bars, in the words Korean browsers use (Chrome, Edge, Whale).

mod account;
mod account_google;
mod account_microsoft;
mod agent;
mod aliases;
mod ask_anywhere;
mod chrome_along;
mod copy_and_time;
mod crash_reports;
mod devtools;
mod downloads;
mod extension_menu;
mod fingerprint;
mod forms;
mod gestures;
mod history_text;
mod ip_protection;
mod panel;
mod palette;
mod parallel_runs;
mod passkeys;
mod platform;
mod run_history;
mod script;
mod send_tab_fill;
mod settings;
mod small_gaps;
mod start;
mod strip;
mod tabs;
mod voice;
mod web_risk;
mod webdriver;

/// The Korean for an English menu or bar word.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // First-run setup.
        "Welcome to Sid" => "Sid에 오신 것을 환영합니다",
        "A browser with room to think." => "생각에 여유를 더하는 브라우저",
        "A place for your tabs, your work, and a little help from Sid when you need it." => {
            "탭과 할 일을 한 곳에서 관리하세요. 도움이 필요할 때는 Sid를 불러보세요."
        }
        "Make it yours." => "내 스타일로 꾸미기",
        "Choose how Sid looks and where your tabs live." => "Sid의 테마와 탭 위치를 선택하세요.",
        "Bring your bookmarks." => "북마크 가져오기",
        "Pick up where you left off with bookmarks from another browser." => {
            "다른 브라우저의 북마크를 가져와 바로 이어서 시작하세요."
        }
        "Skip setup" => "설정 건너뛰기",
        "Start browsing" => "브라우징 시작",
        "Get started" => "시작하기",
        "Theme" => "테마",
        "Light" => "라이트",
        "Dark" => "다크",
        "Tab layout" => "탭 배치",
        "Sidebar" => "사이드바",
        "Top bar" => "상단 바",
        "Live preview" => "실시간 미리보기",
        "Your bookmarks stay on this device." => "북마크는 이 기기에 저장됩니다.",
        "Choose a bookmarks export" => "북마크 파일 선택",
        "Choose a file or drop it here" => "파일을 선택하거나 여기에 놓으세요",
        "Drop one bookmarks file at a time." => "북마크 파일을 한 번에 하나씩 놓으세요.",
        "Import from a browser" => "브라우저에서 가져오기",
        "Reading bookmarks…" => "북마크 읽는 중…",
        "Ready to import from {}" => "{}에서 가져올 준비 완료",
        "Remove import" => "가져오기 취소",
        "{} of 3" => "3단계 중 {}단계",
        "Sid couldn’t open the file picker." => "파일 선택 창을 열 수 없습니다.",
        "Sid couldn’t read those bookmarks. Try another source." => {
            "북마크를 읽을 수 없습니다. 다른 파일이나 브라우저를 선택하세요."
        }
        "There are no bookmarks in that source." => "가져올 북마크가 없습니다.",
        "Sid couldn’t finish setup. Try again." => "설정을 완료할 수 없습니다. 다시 시도하세요.",
        // The app's menus.
        "Settings…" => "설정…",
        "Quit Sid" => "Sid 종료",
        "File" => "파일",
        "New Tab" => "새 탭",
        "New Window" => "새 창",
        "New Incognito Window" => "새 시크릿 창",
        "New Private Window" => "새 시크릿 창",
        "Close Tab" => "탭 닫기",
        "Close Window" => "창 닫기",
        "Share Page…" => "페이지 공유…",
        "Print…" => "인쇄…",
        "Navigate" => "이동",
        "Focus Address" => "주소창으로 이동",
        "Back" => "뒤로",
        "Forward" => "앞으로",
        "Reload" => "새로고침",
        "Reload Ignoring Cache" => "캐시 무시하고 새로고침",
        "Toggle Sid Panel" => "Sid 패널 열기/닫기",
        "Toggle Tab Sidebar" => "탭 사이드바 열기/닫기",
        "Bookmark Page" => "이 페이지 북마크",
        "Bookmark All Tabs…" => "모든 탭 북마크…",
        "Copy Page Address" => "페이지 주소 복사",
        "History" => "방문 기록",
        "View" => "보기",
        "Show or Hide Bookmarks Bar" => "북마크바 표시/숨기기",
        "Zoom In" => "확대",
        "Zoom Out" => "축소",
        "Actual Size" => "실제 크기",
        "View Page Source" => "페이지 소스 보기",
        "Task Manager" => "작업 관리자",
        // Context menus.
        "Add Folder..." => "폴더 추가...",
        // The puzzle piece's menu, as Chrome's.
        "Full access" => "전체 액세스",
        "These extensions can see and change information on this site." => {
            "이 사이트의 정보를 보고 변경할 수 있는 확장 프로그램입니다."
        }
        "Access requested" => "액세스 요청됨",
        "To give an extension access to this site, click it." => {
            "확장 프로그램을 클릭하면 이 사이트에 액세스할 수 있게 됩니다."
        }
        "No access needed" => "액세스 필요 없음",
        "These extensions don't need to see and change information on this site." => {
            "이 사이트의 정보를 보거나 변경하지 않는 확장 프로그램입니다."
        }
        "Turned off" => "사용 중지됨",
        "Turn them on in Manage Extensions." => "확장 프로그램 관리에서 다시 켤 수 있습니다.",
        "{} was added" => "{} 추가됨",
        "Pin it to keep its button on the toolbar." => "고정하면 버튼이 툴바에 표시됩니다.",
        "It works on the pages you open now." => "지금부터 여는 페이지에서 작동합니다.",
        "Pin to Toolbar" => "툴바에 고정",
        "Unpin from Toolbar" => "툴바에서 고정 해제",
        "Options" => "옵션",
        "Manage Extension" => "확장 프로그램 관리",
        // The dialog that makes a bookmark folder.
        "Inside “{}”" => "“{}” 폴더 안에",
        "At the top of your bookmarks" => "북마크 맨 위에",
        "Add to Dictionary" => "사전에 추가",
        "No Spelling Suggestions" => "추천 단어 없음",
        "Add Page..." => "페이지 추가...",
        "Add Tab to New Group" => "새 그룹에 탭 추가",
        "Add Tab to New Split View" => "새 분할 화면에 탭 추가",
        "Add Tab to Reading List" => "읽기 목록에 탭 추가",
        "Always Show Full URLs" => "항상 전체 URL 표시",
        "Always" => "항상",
        "Ask Sid About Selection" => "선택한 내용을 Sid에게 묻기",
        "Ask the Agent About This Page" => "이 페이지에 대해 에이전트에게 묻기",
        "Autofill…" => "자동 완성…",
        "Bookmark All Tabs..." => "모든 탭 북마크...",
        "Bookmarked Tabs" => "북마크한 탭",
        "Bookmarks" => "북마크",
        "Capture Page" => "페이지 캡처",
        "Capture Full Page" => "전체 페이지 캡처",
        "Clear Selection" => "선택 해제",
        "Close Group" => "그룹 닫기",
        "Close Other Tabs" => "다른 탭 닫기",
        "Close Tabs to the Right" => "오른쪽 탭 닫기",
        "Close" => "닫기",
        "Color" => "색상",
        "Container" => "컨테이너",
        "Copy Clean Link" => "추적 정보 없이 링크 복사",
        "Copy Image Address" => "이미지 주소 복사",
        "Copy Link Address" => "링크 주소 복사",
        "Copy Link" => "링크 복사",
        "Copy Link to Highlight" => "강조 표시 링크 복사",
        "Copy" => "복사",
        "Could not open Developer Tools" => "개발자 도구를 열 수 없습니다",
        "Create QR Code for This Page..." => "이 페이지의 QR 코드 만들기...",
        "Customize Start Page" => "시작 페이지 맞춤설정",
        "Cut" => "잘라내기",
        "Delete Saved Group" => "저장된 그룹 삭제",
        "Delete" => "삭제",
        "Duplicate" => "복제",
        "Edit Address" => "주소 수정",
        "Edit..." => "수정...",
        "Group Tabs with AI" => "AI로 탭 그룹 만들기",
        "Hide Bookmarks Bar" => "북마크바 숨기기",
        "Inspect" => "검사",
        "Move Tab to New Window" => "탭을 새 창으로 이동",
        "Move to Folder..." => "폴더로 이동...",
        "Move to Workspace" => "작업 공간으로 이동",
        "Rename Workspace" => "작업 공간 이름 바꾸기",
        "Mute Site" => "사이트 음소거",
        "Mute Tab" => "탭 음소거",
        "Name Window..." => "창 이름 지정...",
        "Never" => "사용 안함",
        "New Tab in Container" => "컨테이너에서 새 탭",
        "New Tab to the Right" => "오른쪽에 새 탭",
        "No Container" => "컨테이너 없음",
        "No Recently Closed Tabs" => "최근에 닫은 탭 없음",
        "No Saved Groups" => "저장된 그룹 없음",
        "On Start Page" => "시작 페이지에서만",
        "Open Image in New Tab" => "새 탭에서 이미지 열기",
        "Open Link in Incognito Window" => "시크릿 창에서 링크 열기",
        "Open Link in New Tab" => "새 탭에서 링크 열기",
        "Open Link in New Window" => "새 창에서 링크 열기",
        "Open bookmarks manager" => "북마크 관리자 열기",
        "Open in Incognito Window" => "시크릿 창에서 열기",
        "Open in New Tab" => "새 탭에서 열기",
        "Open in New Window" => "새 창에서 열기",
        "Open in Reading Mode" => "읽기 모드로 열기",
        "Open in Split View" => "분할 화면으로 열기",
        "Open its menu again." => "메뉴를 다시 열어 주세요.",
        "Paste and Go" => "붙여넣고 이동",
        "Paste" => "붙여넣기",
        "Pin" => "고정",
        "Print..." => "인쇄...",
        "Read Aloud" => "소리 내어 읽기",
        "Rewrite Selection with Sid" => "Sid로 선택 영역 다시 쓰기",
        "Recently Closed" => "최근에 닫은 탭",
        "Rename Group..." => "그룹 이름 변경...",
        "Rename..." => "이름 변경...",
        "Reopen Closed Tab" => "닫은 탭 다시 열기",
        "Save As..." => "다른 이름으로 저장...",
        "Save Page as Single File…" => "페이지를 단일 파일로 저장…",
        "Save Image As..." => "이미지를 다른 이름으로 저장...",
        "Save Link As..." => "링크를 다른 이름으로 저장...",
        "Save and Close Group" => "그룹 저장 후 닫기",
        "Saved Groups" => "저장된 그룹",
        "Search Tabs..." => "탭 검색...",
        "Search tabs" => "탭 검색",
        "Search for Selected Text" => "선택한 텍스트 검색",
        "Search Image with Google Lens" => "Google 렌즈로 이미지 검색",
        "Select All" => "모두 선택",
        "Separate Split View" => "분할 화면 해제",
        "Show Bookmark Bar" => "북마크바 표시",
        "Show Bookmarks Bar" => "북마크바 표시",
        "Show Full History" => "전체 방문 기록 보기",
        "Show Tabs Horizontally" => "탭을 가로로 표시",
        "Show Tabs Vertically" => "탭을 세로로 표시",
        "Collapse Tabs" => "탭 접기",
        "Expand Tabs" => "탭 펼치기",
        "Turn off Auto Expanding Tabs" => "탭 자동 펼치기 끄기",
        "Turn on Auto Expanding Tabs" => "탭 자동 펼치기 켜기",
        "New Tab Below" => "아래에 새 탭",
        "Close Tabs Below" => "아래 탭 닫기",
        "Tab Group" => "탭 그룹",
        "The bookmark changed" => "북마크가 변경되었습니다",
        "Ungroup" => "그룹 해제",
        "Unmute Site" => "사이트 음소거 해제",
        "Unmute Tab" => "탭 음소거 해제",
        "Unpin" => "고정 해제",
        // Group colors.
        "Blue" => "파란색",
        "Red" => "빨간색",
        "Yellow" => "노란색",
        "Green" => "초록색",
        "Pink" => "분홍색",
        "Purple" => "보라색",
        "Cyan" => "청록색",
        "Grey" => "회색",
        // The sign-in bar.
        "Save" => "저장",
        "Update" => "업데이트",
        "Never for This Site" => "이 사이트는 저장 안함",
        "Not Now" => "나중에",
        "Go Back" => "돌아가기",
        "Stop" => "중지",
        "Don't Allow" => "허용 안 함",
        "Allow Until Sid Quits" => "Sid를 종료할 때까지 허용",
        "Always Allow" => "항상 허용",
        "Needs your input" => "입력이 필요합니다",
        "Working" => "작업 중",
        // Settings pages: their sections.
        "You" => "나",
        "Sid at work" => "일하는 Sid",
        "Browsing" => "탐색",
        "Privacy" => "개인정보",
        "System" => "시스템",
        "More" => "더보기",
        "You and the Agent" => "나와 에이전트",
        "Profiles" => "프로필",
        "Memory Vault" => "메모리 보관함",
        "Sign-in" => "로그인",
        "Payment Methods and Addresses" => "결제 수단 및 주소",
        "Connected Apps" => "연결된 앱",
        "Plugins & MCPs" => "플러그인 및 MCP",
        "Command Line" => "명령줄",
        "Lasso" => "올가미",
        "Diary" => "활동 기록",
        "Appearance" => "모양",
        "Search Engine" => "검색엔진",
        "Default Browser" => "기본 브라우저",
        "On Startup" => "시작 시",
        "Start Page and Tabs" => "시작 페이지 및 탭",
        "Privacy and Security" => "개인정보 및 보안",
        "Site Settings" => "사이트 설정",
        "Performance" => "성능",
        "Downloads" => "다운로드",
        "Languages" => "언어",
        "Accessibility" => "접근성",
        "Reset Settings" => "설정 초기화",
        "Extensions" => "확장 프로그램",
        "About Sid" => "Sid 정보",
        "Settings" => "설정",
        "Hide Element" => "요소 숨기기",
        "Describe Image" => "이미지 설명",
        "Play" => "재생",
        "Media" => "미디어",
        "Sources" => "출처",
        "Reading List" => "읽기 목록",
        "Nothing here yet." => "아직 아무것도 없습니다.",
        "Preview Link" => "링크 미리보기",
        "Preview of" => "미리보기:",
        "Keep as Tab" => "탭으로 유지",
        "Close Preview" => "미리보기 닫기",
        "Use as Agent Context" => "에이전트 참고 자료로 사용",
        "Pause" => "일시정지",
        "Mute" => "음소거",
        "Unmute" => "음소거 해제",
        "Loop" => "반복",
        "Show Controls" => "컨트롤 표시",
        "Picture in Picture" => "PIP 모드",
        "Copy Video Address" => "동영상 주소 복사",
        "Copy Audio Address" => "오디오 주소 복사",
        "Show Hidden Elements" => "숨긴 요소 다시 표시",
        "Fill a saved sign-in?" => "저장된 로그인 정보를 입력할까요?",
        "Fill a saved card?" => "저장된 카드를 입력할까요?",
        "Fill a saved address?" => "저장된 주소를 입력할까요?",
        "Fill a verification code?" => "인증 코드를 입력할까요?",
        "Unlock" => "잠금 해제",
        "Unlocking…" => "잠금 해제 중…",
        "Private Window Locked" => "시크릿 창이 잠겼습니다",
        "Unlock with Touch ID or your Mac password to see its tabs." => {
            "탭을 보려면 Touch ID나 Mac 암호로 잠금을 해제하세요."
        }
        "Continue Without HTTPS" => "HTTPS 없이 계속",
        "Use Strong Password" => "강력한 비밀번호 사용",
        "Use a strong password Sid makes and saves for this site?" => {
            "Sid가 만든 강력한 비밀번호를 이 사이트에 사용하고 저장할까요?"
        }
        "Password saved." => "비밀번호를 저장했습니다.",
        "Strong password filled and saved." => "강력한 비밀번호를 입력하고 저장했습니다.",
        "Click into the new password field, then try again." => {
            "새 비밀번호 입력란을 클릭한 뒤 다시 시도해 주세요."
        }
        // Download questions.
        "Discard" => "삭제",
        "Keep" => "유지",
        "This type of file can run programs on your computer. Keep it only if you trust where it came from." => {
            "이 유형의 파일은 컴퓨터에서 프로그램을 실행할 수 있습니다. 출처를 신뢰하는 경우에만 유지하세요."
        }
        "This file came over an insecure connection (HTTP), so it could have been changed on the way." => {
            "이 파일은 안전하지 않은 연결(HTTP)로 받았기 때문에 전송 중에 변경되었을 수 있습니다."
        }
        _ => {
            return settings::word(english)
                .or_else(|| panel::word(english))
                .or_else(|| palette::word(english))
                .or_else(|| parallel_runs::word(english))
                .or_else(|| start::word(english))
                .or_else(|| script::word(english))
                .or_else(|| history_text::word(english))
                .or_else(|| web_risk::word(english))
                .or_else(|| webdriver::word(english))
                .or_else(|| devtools::word(english))
                .or_else(|| crash_reports::word(english))
                .or_else(|| aliases::word(english))
                .or_else(|| ip_protection::word(english))
                .or_else(|| account::word(english))
                .or_else(|| account_google::word(english))
                .or_else(|| account_microsoft::word(english))
                .or_else(|| small_gaps::word(english))
                .or_else(|| voice::word(english))
                .or_else(|| platform::word(english))
                .or_else(|| fingerprint::word(english))
                .or_else(|| extension_menu::word(english))
                .or_else(|| send_tab_fill::word(english))
                .or_else(|| copy_and_time::word(english))
                .or_else(|| downloads::word(english))
                .or_else(|| gestures::word(english))
                .or_else(|| run_history::word(english))
                .or_else(|| ask_anywhere::word(english))
                .or_else(|| passkeys::word(english))
                .or_else(|| chrome_along::word(english))
                .or_else(|| strip::word(english))
                .or_else(|| forms::word(english))
                .or_else(|| agent::word(english));
        }
    })
}

/// Korean words to find a Settings page by, from its id.
pub(super) fn search_terms(page: &str) -> Option<&'static str> {
    settings::terms(page)
}

/// The texts the scripts of the Settings pages write, each with its Korean.
pub(super) fn script_words() -> &'static [(&'static str, &'static str)] {
    script::WORDS
}

/// The Korean for a message of Settings' status line that has a name or a path in it.
pub(super) fn message(english: &str) -> Option<String> {
    settings::message(english)
}

/// The Korean for a title with a count or a name in it, by its English pattern.
pub(super) fn sentence(english: &str) -> Option<String> {
    let count = |rest: &str, end: &str| rest.strip_suffix(end).map(str::to_owned);
    if let Some(korean) = tabs::sentence(english) {
        return Some(korean);
    }
    if let Some(language) = english.strip_prefix("Translate to ") {
        return Some(format!("번역: {language}"));
    }
    if let Some(language) = english.strip_prefix("Translate Selection to ") {
        return Some(format!("선택한 텍스트 번역: {language}"));
    }
    if let Some(rest) = english.strip_prefix("Open All (") {
        for (end, korean) in [
            (") in New Window", "새 창에서 모두 열기"),
            (") in Incognito Window", "시크릿 창에서 모두 열기"),
            (") in New Tab Group", "새 탭 그룹으로 모두 열기"),
            (")", "모두 열기"),
        ] {
            if let Some(number) = count(rest, end) {
                return Some(format!("{korean}({number})"));
            }
        }
    }
    for (start, end, korean) in [
        ("Close ", " Tabs", "탭 {}개 닫기"),
        ("Add ", " Tabs to New Group…", "탭 {}개를 새 그룹에 추가…"),
        ("Mute ", " Tabs", "탭 {}개 음소거"),
        ("Unmute ", " Tabs", "탭 {}개 음소거 해제"),
        ("Keep ", "?", "{}을(를) 유지할까요?"),
    ] {
        if let Some(middle) = english
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(end))
        {
            return Some(korean.replace("{}", middle));
        }
    }
    let (title, tabs) = english.rsplit_once(" (")?;
    let number = tabs.strip_suffix(" tabs)")?;
    Some(format!("{title}(탭 {number}개)"))
}

#[cfg(test)]
mod tests {
    use super::{sentence, word};

    /// The words the menus' sources name, after `t("`, `Entry::item("` and the like.
    fn named_words() -> Vec<&'static str> {
        let sources = [
            include_str!("../keymap.rs"),
            include_str!("../chrome/popup/native/page.rs"),
            include_str!("../chrome/popup/native/tabs.rs"),
            include_str!("../chrome/popup/native/bookmarks.rs"),
        ];
        let mut words = Vec::new();
        for source in sources {
            for start in [
                "t(\"",
                "Entry::item(\"",
                "Entry::disabled(\"",
                "Entry::Submenu(\"",
            ] {
                for (at, _) in source.match_indices(start) {
                    // `shortcut("r"` is no call of `t`.
                    let joined = source[..at]
                        .chars()
                        .next_back()
                        .is_some_and(|before| before.is_alphanumeric() || before == '_');
                    let rest = &source[at + start.len()..];
                    if let Some(end) = rest.find('"')
                        && !joined
                        && &rest[..end] != "Sid"
                    {
                        words.push(&rest[..end]);
                    }
                }
            }
        }
        words
    }

    #[test]
    fn every_menu_word_has_its_korean() {
        let missing: Vec<_> = named_words()
            .into_iter()
            .filter(|english| word(english).is_none())
            .collect();
        assert!(missing.is_empty(), "no Korean for {missing:?}");
    }

    #[test]
    fn menus_have_korean_words_and_patterns() {
        assert_eq!(word("New Tab"), Some("새 탭"));
        assert_eq!(word("Something new"), None);
        assert_eq!(sentence("Close 3 Tabs").as_deref(), Some("탭 3개 닫기"));
        assert_eq!(
            sentence("Open All (12) in New Window").as_deref(),
            Some("새 창에서 모두 열기(12)")
        );
        assert_eq!(sentence("Open All (2)").as_deref(), Some("모두 열기(2)"));
        assert_eq!(sentence("Work (4 tabs)").as_deref(), Some("Work(탭 4개)"));
        assert_eq!(
            sentence("Translate to Korean").as_deref(),
            Some("번역: Korean")
        );
        assert_eq!(sentence("A plain title"), None);
    }
}
