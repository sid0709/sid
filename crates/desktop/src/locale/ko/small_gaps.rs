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
        _ => return None,
    })
}
