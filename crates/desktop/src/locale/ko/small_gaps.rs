pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "This tab was unloaded to save memory" => {
            "메모리를 확보하기 위해 이 탭을 일시 중지했습니다"
        }
        "Clears the entire cache for any time range. Some pages may load more slowly on your next visit." => {
            "기간에 관계없이 캐시 전체를 삭제합니다. 다음에 방문할 때 일부 페이지가 느리게 로드될 수 있습니다."
        }
        "A recent range limits browsing history, download history and cookies to that period. Choose All time to remove saved data and reset site permissions." => {
            "최근 기간을 선택하면 해당 기간의 방문 기록, 다운로드 기록, 쿠키만 삭제합니다. 저장된 데이터를 삭제하고 사이트 권한을 초기화하려면 ‘전체 기간’을 선택하세요."
        }
        "The profile's cache is not reachable." => "프로필의 캐시에 접근할 수 없습니다.",
        "HTTP error {}" => "HTTP 오류 {}",
        "could not save the new copy" => "새 목록을 저장할 수 없음",
        "Could not update {} ({}). The last copy is used." => {
            "{} 목록을 업데이트할 수 없습니다({}). 마지막으로 저장한 목록을 사용합니다."
        }
        "Could not update {} ({}). This list is unavailable." => {
            "{} 목록을 업데이트할 수 없습니다({}). 이 목록을 사용할 수 없습니다."
        }
        "Open Sid profile archive" => "Sid 프로필 보관 파일 열기",
        "{} bookmarks, {} history pages, {} reading list pages and {} start page shortcuts" => {
            "북마크 {}개, 방문 기록 {}개, 읽기 목록 {}개, 시작 페이지 바로가기 {}개"
        }
        "Its settings and keyboard shortcuts replace this profile’s too." => {
            "이 프로필의 설정과 키보드 단축키도 복사본의 내용으로 교체합니다."
        }
        "It has no settings, so this profile’s settings stay." => {
            "복사본에 설정이 없어 이 프로필의 설정을 유지합니다."
        }
        "The copy has {}.\n\nThis profile’s {} will be removed. {}\n\nCookies and saved passwords are kept. This cannot be undone." => {
            "복사본에는 {}가 있습니다.\n\n현재 프로필에서 {}를 삭제합니다. {}\n\n쿠키와 저장된 비밀번호는 유지됩니다. 이 작업은 되돌릴 수 없습니다."
        }
        "This archive was made by a newer version of Sid (archive format {}). Update Sid to open it." => {
            "더 최신 버전의 Sid에서 만든 보관 파일입니다(형식 {}). 파일을 열려면 Sid를 업데이트하세요."
        }
        "Sid did not close properly" => "Sid가 정상적으로 종료되지 않았습니다",
        "Restore the windows and tabs from your last session?" => {
            "마지막 세션의 창과 탭을 복원할까요?"
        }
        "Don’t restore" => "복원 안 함",
        "Quit Sid?" => "Sid를 종료할까요?",
        "Quit" => "종료",
        "Allow {} to {}?" => "{}에 다음 권한을 허용할까요? {}",
        "use your microphone" => "마이크 사용",
        "use your camera" => "카메라 사용",
        "move and zoom your camera" => "카메라 이동 및 확대/축소",
        "know your location" => "위치 확인",
        "show notifications" => "알림 표시",
        "read your clipboard" => "클립보드 읽기",
        "download multiple files" => "여러 파일 다운로드",
        "see your local fonts" => "기기에 설치된 글꼴 보기",
        "use your MIDI devices" => "MIDI 기기 사용",
        "manage its windows" => "사이트 창 관리",
        "edit a file or folder you selected" => "선택한 파일 또는 폴더 편집",
        "detect when your device is idle" => "기기의 유휴 상태 확인",
        "access cookies and site data across sites" => "다른 사이트의 쿠키 및 사이트 데이터에 접근",
        "Could not open a new window" => "새 창을 열 수 없습니다",
        "Could not open Developer Tools" => "개발자 도구를 열 수 없습니다",
        "Could not create QR code" => "QR 코드를 만들 수 없습니다",
        "The address may be too long." => "주소가 너무 길 수 있습니다.",
        "Could not read page source" => "페이지 소스를 읽을 수 없습니다",
        "The page did not return its source." => "페이지에서 소스를 반환하지 않았습니다.",
        "Nothing to group" => "그룹으로 묶을 탭이 없습니다",
        "Open at least two tabs that are not in a group." => {
            "그룹에 속하지 않은 탭을 두 개 이상 여세요."
        }
        "Could not group the tabs" => "탭을 그룹으로 묶을 수 없습니다",
        "No groups found" => "묶을 그룹을 찾을 수 없습니다",
        "The model found no tabs that belong together." => "모델이 함께 묶을 탭을 찾지 못했습니다.",
        "Could not move the tab" => "탭을 이동할 수 없습니다",
        "Could not preview the link" => "링크를 미리 볼 수 없습니다",
        "Tab groups" => "탭 그룹",
        "Could not share this page" => "이 페이지를 공유할 수 없습니다",
        "Only web pages can be shared." => "웹 페이지에서만 공유할 수 있습니다.",
        "Could not open a browser window" => "브라우저 창을 열 수 없습니다",
        "Could not open the profile picker" => "프로필 선택 화면을 열 수 없습니다",
        "Could not open the profile" => "프로필을 열 수 없습니다",
        "Could not describe the image" => "이미지를 설명할 수 없습니다",
        "Could not save the page" => "페이지를 저장할 수 없습니다",
        "Enter a valid bookmark address" => "올바른 북마크 주소를 입력하세요",
        "Could not open Extensions" => "확장 프로그램 페이지를 열 수 없습니다",
        "Could not open the extension" => "확장 프로그램을 열 수 없습니다",
        "Could not open the side panel" => "사이드 패널을 열 수 없습니다",
        "Could not open the note" => "메모를 열 수 없습니다",
        "Could not translate the page" => "페이지를 번역할 수 없습니다",
        "Could not translate the selection" => "선택한 텍스트를 번역할 수 없습니다",
        "Translation into {}" => "{} 번역",
        "Page captured" => "페이지를 캡처했습니다",
        "Could not capture the page" => "페이지를 캡처할 수 없습니다",
        "Chromium drew no picture." => "Chromium에서 이미지를 생성하지 못했습니다.",
        "There is no downloads folder to keep the picture in." => {
            "이미지를 저장할 다운로드 폴더가 없습니다."
        }
        "Could not capture the selected area" => "선택한 영역을 캡처할 수 없습니다",
        "Select some text first" => "먼저 텍스트를 선택하세요",
        "Could not read the selection" => "선택한 텍스트를 읽을 수 없습니다",
        "Sid {} is available." => "Sid {} 버전을 사용할 수 있습니다.",
        "Sid {} is ready to install." => "Sid {} 버전을 설치할 준비가 됐습니다.",
        "Go back to Sid {}?" => "Sid {} 버전으로 돌아갈까요?",
        "Install update" => "업데이트 설치",
        "Open releases" => "릴리스 페이지 열기",
        "Later" => "나중에",
        "Restart Sid" => "Sid 다시 시작",
        "This sends the supplied arguments to the server." => "입력한 인수를 서버로 전송합니다.",
        "Run {} on the selected MCP server?" => "선택한 MCP 서버에서 {}을(를) 실행할까요?",
        "Copy result" => "결과 복사",
        "Use in Agent Panel" => "에이전트 패널에서 사용",
        "Drag this file to another app" => "이 파일을 다른 앱으로 드래그",
        "Run" => "실행",
        "Guest mode" => "게스트 모드",
        "A window with nothing of any profile in it: no sign-ins, history or bookmarks, and nothing is kept" => {
            "게스트 창에서는 프로필의 로그인 정보, 방문 기록, 북마크를 사용하지 않습니다. 창을 닫으면 탐색 데이터가 삭제됩니다."
        }
        "Choose a browser bookmarks export or bookmarks data file" => {
            "브라우저에서 내보낸 북마크 또는 북마크 데이터 파일 선택"
        }
        "Choose a folder on your PATH" => "PATH에 등록된 폴더 선택",
        "Choose download folder" => "다운로드 폴더 선택",
        "Autofill" => "자동 완성",
        "Choose what to fill on {}." => "{}에 자동으로 입력할 항목을 선택하세요.",
        "Fill a saved entry?" => "저장된 항목을 자동으로 입력할까요?",
        "No enabled saved entries match this page." => {
            "이 페이지에서 자동으로 입력할 수 있는 저장 항목이 없습니다."
        }
        "Import Passwords" => "비밀번호 가져오기",
        "Open its menu again." => "해당 북마크의 메뉴를 다시 여세요.",
        "Mouse gestures" => "마우스 제스처",
        "Hold the right mouse button and drag the mouse to go back, forward, or open and close a tab. A plain right click still opens the page menu. The page shows the path of the mouse while you drag." => {
            "마우스 오른쪽 버튼을 누른 채 드래그하면 뒤로 또는 앞으로 이동하거나 탭을 열고 닫을 수 있습니다. 오른쪽 버튼만 클릭하면 페이지 메뉴가 열립니다. 드래그하는 동안 포인터의 이동 경로가 표시됩니다."
        }
        "Drag distance" => "드래그 거리",
        "How far the mouse must move before it counts as a gesture. A shorter drag is a plain right click." => {
            "제스처로 인식하는 데 필요한 최소 이동 거리입니다. 이보다 짧게 드래그하면 오른쪽 클릭으로 처리됩니다."
        }
        "Short" => "짧게",
        "Normal" => "보통",
        "Long" => "길게",
        "Longer" => "더 길게",
        "One stroke" => "한 방향",
        "Two strokes" => "두 방향",
        "What each gesture does" => "제스처별 동작",
        "Drag the way the arrows point. Two arrows are two strokes in a row, such as down and then right." => {
            "화살표 방향으로 드래그하세요. 화살표가 두 개면 아래로 이동한 뒤 오른쪽으로 이동하는 식으로 두 방향을 이어서 그립니다."
        }
        "Reset gestures" => "제스처 초기화",
        "Go back to the four strokes Sid starts with: back, forward, new tab and close tab." => {
            "뒤로, 앞으로, 새 탭, 탭 닫기의 기본 제스처 네 가지로 되돌립니다."
        }
        "What the gesture does" => "제스처 동작",
        "Close tab" => "탭 닫기",
        "Reopen closed tab" => "닫은 탭 다시 열기",
        "Previous tab" => "이전 탭",
        "Next tab" => "다음 탭",
        "Scroll to top" => "페이지 맨 위로 이동",
        "Scroll to bottom" => "페이지 맨 아래로 이동",
        // The panel of a site.
        "Site Information" => "사이트 정보",
        "Sid Start Page" => "Sid 시작 페이지",
        "This is a Sid page" => "Sid 페이지입니다",
        "This page is not on the web" => "웹에 있는 페이지가 아닙니다",
        "Connection is secure" => "연결이 안전합니다",
        "Connection is partly secure" => "연결이 부분적으로 안전합니다",
        "Connection is not fully secure" => "연결이 완전히 안전하지는 않습니다",
        "Connection is not secure" => "연결이 안전하지 않습니다",
        "Reset permissions" => "권한 재설정",
        "Cookies and site data" => "쿠키 및 사이트 데이터",
        "Site settings" => "사이트 설정",
        "Information you send to this site, such as passwords or card numbers, is private." => {
            "비밀번호나 카드 번호처럼 이 사이트로 보내는 정보는 비공개로 유지됩니다."
        }
        "Not secure: loaded without encryption (HTTP)" => {
            "안전하지 않음: 암호화 없이 불러왔습니다(HTTP)"
        }
        "Don’t enter anything private on this site, because others on the network could read it." => {
            "네트워크의 다른 사람이 읽을 수 있으므로 이 사이트에 개인 정보를 입력하지 마세요."
        }
        "Secure connection ({})" => "보안 연결({})",
        "Partly secure: images or media came without encryption" => {
            "부분적으로 안전함: 이미지나 미디어를 암호화 없이 가져왔습니다"
        }
        "Not fully secure: scripts came without encryption" => {
            "완전히 안전하지 않음: 스크립트를 암호화 없이 가져왔습니다"
        }
        "Certificate issued to {}" => "인증서 발급 대상: {}",
        "Issued by {}" => "발급 기관: {}",
        "Expired on {}" => "{}에 만료됨",
        "Not valid until {}" => "{}부터 유효",
        "Valid from {} to {}" => "{}부터 {}까지 유효",
        "an unknown date" => "알 수 없는 날짜",
        "Third-party cookies are allowed." => "서드 파티 쿠키가 허용되어 있습니다.",
        "Third-party cookies are allowed on this site." => {
            "이 사이트에서는 서드 파티 쿠키가 허용되어 있습니다."
        }
        "Third-party cookies are blocked on this site." => {
            "이 사이트에서는 서드 파티 쿠키가 차단되어 있습니다."
        }
        _ => return None,
    })
}
