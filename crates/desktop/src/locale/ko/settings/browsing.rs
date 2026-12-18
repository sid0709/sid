pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // Appearance: the theme card.
        "Rose" => "로즈",
        "Graphite" => "그래파이트",
        "Midnight" => "한밤",
        "A tint for every window, and light or dark. Changes show as you make them." => {
            "모든 창에 적용되는 색조와 라이트/다크 모드입니다. 변경하는 즉시 반영됩니다."
        }
        "Theme" => "테마",
        "Light" => "라이트",
        "Dark" => "다크",
        "Theme mode" => "테마 모드",
        "Theme colors" => "테마 색상",
        "Use one color fewer" => "색상 하나 줄이기",
        "Blend in another color" => "색상 하나 더 섞기",
        "Apply" => "적용",
        // Appearance: dark mode for web pages.
        "Dark mode for web pages" => "웹 페이지 다크 모드",
        "Draws pages that have no dark style of their own in dark colors, in every tab. Some pictures and pages can look off; turn it off if one does." => {
            "자체 다크 모드를 지원하지 않는 페이지를 모든 탭에서 어두운 색으로 표시합니다. 일부 이미지나 페이지가 이상하게 보일 수 있으니, 그럴 때는 끄세요."
        }
        // Appearance: the toolbar's buttons.
        "The buttons the toolbar shows besides back, forward and reload." => {
            "뒤로, 앞으로, 새로고침 외에 도구 모음에 표시되는 버튼입니다."
        }
        "Customize your toolbar" => "도구 모음 맞춤설정",
        "Home" => "홈",
        "The same as Show home button, below." => "아래의 ‘홈 버튼 표시’와 같은 설정입니다.",
        "Always in the toolbar. When off, it shows during a download and for a day afterward." => {
            "도구 모음에 항상 표시됩니다. 끄면 다운로드 중과 그 후 하루 동안 표시됩니다."
        }
        "Next to Back." => "뒤로 버튼 옆에 표시됩니다.",
        "Split view" => "분할 화면",
        "Before the address. A press opens a new tab beside the page." => {
            "주소창 앞에 표시됩니다. 누르면 페이지 옆에 새 탭이 열립니다."
        }
        "Opens the bookmarks." => "북마크를 엽니다.",
        "Opens the history." => "방문 기록을 엽니다.",
        "Reading list" => "읽기 목록",
        "Opens the reading list." => "읽기 목록을 엽니다.",
        "Share" => "공유",
        "Shares the page." => "페이지를 공유합니다.",
        "The extensions menu." => "확장 프로그램 메뉴입니다.",
        "Ad and tracker blocking" => "광고 및 추적기 차단",
        "The shield that shows and changes blocking on the site." => {
            "사이트의 차단 상태를 표시하고 변경하는 방패 버튼입니다."
        }
        "Agent" => "에이전트",
        "When off, the agent stays in the menu and its shortcut." => {
            "끄면 메뉴와 단축키에서는 에이전트를 계속 사용할 수 있습니다."
        }
        // Appearance: tabs, bookmarks bar, side panel, tab cards and addresses.
        "Show the sidebar" => "사이드바 표시",
        "In a sidebar" => "사이드바",
        "Across the top" => "상단 바",
        "Tabs" => "탭",
        "Show home button" => "홈 버튼 표시",
        "Disabled" => "사용 안함",
        "Always show" => "항상 표시",
        "Only show on Start Page" => "시작 페이지에서만 표시",
        "Always hide" => "항상 숨기기",
        "Bookmarks bar" => "북마크바",
        "Saved pages under the toolbar." => "도구 모음 아래에 저장된 페이지가 표시됩니다.",
        "Left" => "왼쪽",
        "Right" => "오른쪽",
        "Side panel position" => "사이드 패널 위치",
        "Where the agent panel opens, beside the page." => {
            "에이전트 패널이 페이지 옆에 열리는 위치입니다."
        }
        "Tab hover preview card" => "탭 호버 미리보기 카드",
        "Show tab preview images" => "탭 미리보기 이미지 표시",
        "A picture of the page as you last saw it." => "마지막으로 본 상태의 페이지 이미지입니다.",
        "Show tab memory usage" => "탭 메모리 사용량 표시",
        "The memory reported by Chromium’s Task Manager. The card always shows usage over 800 MB." => {
            "Chromium 작업 관리자가 보고하는 메모리입니다. 카드에는 800MB를 넘는 사용량이 항상 표시됩니다."
        }
        "Always show full addresses" => "항상 전체 주소 표시",
        "Show the whole URL in the toolbar." => "도구 모음에 전체 URL을 표시합니다.",
        // Appearance: font size, zoom and fonts.
        "Very small" => "매우 작게",
        "Small" => "작게",
        "Medium (recommended)" => "보통(권장)",
        "Large" => "크게",
        "Very large" => "매우 크게",
        "Font size" => "글꼴 크기",
        "For pages in new tabs." => "새 탭의 페이지에 적용됩니다.",
        "Minimum font size" => "최소 글꼴 크기",
        "No text in a page is drawn smaller." => {
            "페이지의 어떤 텍스트도 이 크기보다 작게 표시되지 않습니다."
        }
        "Page zoom" => "페이지 확대/축소",
        "For sites you have not zoomed. A site you zoom keeps its own." => {
            "확대/축소하지 않은 사이트에 적용됩니다. 확대/축소한 사이트는 자체 배율을 유지합니다."
        }
        "For pages in new tabs, where a page names no font of its own." => {
            "새 탭의 페이지 중 글꼴을 지정하지 않은 페이지에 적용됩니다."
        }
        "Customize fonts" => "글꼴 맞춤설정",
        "Standard font" => "표준 글꼴",
        "Chromium default" => "Chromium 기본값",
        "The quick brown fox jumps over the lazy dog" => "다람쥐 헌 쳇바퀴에 타고파",
        "Serif font" => "세리프 글꼴",
        "Sans-serif font" => "산세리프 글꼴",
        "Fixed-width font" => "고정폭 글꼴",
        // Search engine.
        "Search engine used in the address bar" => "주소창에서 사용하는 검색엔진",
        "What you type that is not an address is searched for here. Any site search below can be the default." => {
            "주소가 아닌 입력 내용은 이 검색엔진으로 검색됩니다. 아래의 사이트 검색 중 무엇이든 기본값으로 지정할 수 있습니다."
        }
        "Its name, as the address shows it." => "주소창에 표시되는 이름입니다.",
        "Shortcut" => "바로가기",
        "The shortcut you type before Tab." => "Tab 키를 누르기 전에 입력하는 바로가기입니다.",
        "Address" => "주소",
        "https://" => "https://",
        "The search address, with %s where your words go." => {
            "%s 자리에 검색어가 들어가는 검색 주소입니다."
        }
        "Add a site search" => "사이트 검색 추가",
        "Type a shortcut in the address bar and press Tab to search that site. %s in the address is where your words go." => {
            "주소창에 바로가기를 입력한 뒤 Tab 키를 누르면 해당 사이트에서 검색할 수 있습니다. 주소의 %s 자리에 검색어가 들어갑니다."
        }
        "Site search" => "사이트 검색",
        "Make Default" => "기본값으로 설정",
        "Edit…" => "수정…",
        "Edit site search" => "사이트 검색 수정",
        "Reset" => "초기화",
        "Replace your site searches with Sid’s defaults?" => {
            "사이트 검색을 Sid의 기본값으로 바꿀까요?"
        }
        "Put back the ones Sid starts with" => "Sid가 처음 제공하는 항목으로 되돌리기",
        "Search suggestions" => "검색어 추천",
        "What you type in the address is sent to the search engine, which suggests searches. Never from a private window, nor from a profile that uses a proxy." => {
            "주소창에 입력한 내용이 검색엔진으로 전송되고, 검색엔진이 검색어를 추천합니다. 시크릿 창이나 프록시를 사용하는 프로필에서는 전송되지 않습니다."
        }
        "Same as the address bar" => "주소창과 동일",
        "Search engine in private windows" => "시크릿 창의 검색엔진",
        "What private windows search with. Keep the address bar's engine to follow it." => {
            "시크릿 창에서 검색할 때 사용하는 검색엔진입니다. 주소창의 검색엔진을 따르려면 ‘주소창과 동일’로 유지하세요."
        }
        // Default browser.
        "Choose which browser opens links from other apps." => {
            "다른 앱의 링크를 열 때 사용할 브라우저를 선택하세요."
        }
        "Default web browser" => "기본 웹 브라우저",
        "Ask at launch" => "시작 시 묻기",
        "A bar offers to make Sid the default browser when you open a window." => {
            "창을 열 때 Sid를 기본 브라우저로 설정할지 묻는 알림 바가 표시됩니다."
        }
        // On startup.
        "Open the Start Page" => "시작 페이지 열기",
        "Continue where you left off" => "중단한 위치에서 계속하기",
        "Open a specific page or set of pages" => "특정 페이지 또는 페이지 모음 열기",
        "When Sid starts" => "Sid 시작 시",
        "Continue where you left off opens the windows and tabs you had open when you quit." => {
            "‘중단한 위치에서 계속하기’를 선택하면 종료할 때 열려 있던 창과 탭이 다시 열립니다."
        }
        "Page address" => "페이지 주소",
        "Add a page" => "페이지 추가",
        "Use current pages" => "현재 페이지 사용",
        "Replace this list with the websites open in this window." => {
            "이 목록을 이 창에 열려 있는 웹사이트로 바꿉니다."
        }
        "Warn before quitting" => "종료 전 경고",
        "Ask for confirmation when you quit Sid from this window." => {
            "이 창에서 Sid를 종료할 때 확인을 요청합니다."
        }
        // Start page and new tab.
        "The time, large, at the top right." => "오른쪽 상단에 크게 표시되는 시간입니다.",
        "A greeting at the top left, and the date at the top right." => {
            "왼쪽 상단의 인사말과 오른쪽 상단의 날짜입니다."
        }
        "The sites you go to most, and the ones you added." => {
            "자주 방문하는 사이트와 직접 추가한 사이트입니다."
        }
        "One" => "한 줄",
        "Two" => "두 줄",
        "Rows of shortcuts" => "바로가기 줄 수",
        "A button under the search box sends what you typed there to the agent, instead of searching." => {
            "검색창 아래의 버튼이 입력한 내용을 검색하는 대신 에이전트에게 보냅니다."
        }
        "Remove the shortcuts you added?" => "추가한 바로가기를 삭제할까요?",
        "Remove shortcuts you added to the start page." => {
            "시작 페이지에 추가한 바로가기를 삭제합니다."
        }
        "Reset shortcuts" => "바로가기 초기화",
        "The color of Sid’s mark and of the page’s accents. Lunar is the icon’s own blue." => {
            "Sid 로고와 페이지 강조 요소에 사용되는 색상입니다. 루나는 아이콘 고유의 파란색입니다."
        }
        "Motion" => "동작",
        "How the start page opens." => "시작 페이지가 열리는 방식입니다.",
        "Show the search dialog" => "검색 대화상자 열기",
        "Open a new tab" => "새 탭 바로 열기",
        "New tab" => "새 탭",
        "The New Tab button and its shortcut open the search dialog over the page, or a new tab right away." => {
            "새 탭 버튼과 단축키로 페이지 위에 검색 대화상자를 열지, 새 탭을 바로 열지 정합니다."
        }
        "New tab address" => "새 탭 주소",
        "Leave the address empty to open Sid’s Start Page." => {
            "주소를 비워 두면 Sid 시작 페이지가 열립니다."
        }
        // Privacy: clearing browsing data.
        "{} pages remembered by this profile." => "이 프로필에 기록된 페이지 {}개입니다.",
        "Browsing history" => "방문 기록",
        "Remove the list of downloads. Files stay on this computer." => {
            "다운로드 목록을 삭제합니다. 파일은 이 컴퓨터에 그대로 남습니다."
        }
        "Download history" => "다운로드 기록",
        "You may be signed out of websites." => "웹사이트에서 로그아웃될 수 있습니다.",
        "Cookies" => "쿠키",
        "Some pages may load more slowly on your next visit." => {
            "다음에 방문할 때 일부 페이지가 더 느리게 로드될 수 있습니다."
        }
        "Cached images and files" => "캐시된 이미지 및 파일",
        "Remove passwords and usernames from this profile." => {
            "이 프로필에서 비밀번호와 사용자 이름을 삭제합니다."
        }
        "Saved passwords" => "저장된 비밀번호",
        "Remove cards saved for Autofill." => "자동 완성용으로 저장된 카드를 삭제합니다.",
        "Remove addresses saved for Autofill." => "자동 완성용으로 저장된 주소를 삭제합니다.",
        "Reset each site’s choices to the profile defaults." => {
            "각 사이트의 설정을 프로필 기본값으로 초기화합니다."
        }
        "Site permissions" => "사이트 권한",
        "Last hour" => "지난 1시간",
        "Last 24 hours" => "지난 24시간",
        "Last 7 days" => "지난 7일",
        "Last 4 weeks" => "지난 4주",
        "All time" => "전체 기간",
        "Time range" => "기간",
        "Clear browsing data" => "인터넷 사용 기록 삭제",
        "Clear data" => "데이터 삭제",
        "Clear data…" => "데이터 삭제…",
        "This removes the selected data from this profile." => {
            "선택한 데이터를 이 프로필에서 삭제합니다."
        }
        "Clear browsing data?" => "인터넷 사용 기록을 삭제할까요?",
        "A recent range clears browsing and download history, and the cookies made in that time. Cached images and files stay: Chromium cannot remove its cache by date. Choose All time to clear the cache and the other categories." => {
            "최근 기간을 선택하면 방문 기록과 다운로드 기록, 그리고 그 기간에 생성된 쿠키가 삭제됩니다. 캐시된 이미지와 파일은 Chromium이 날짜별로 캐시를 삭제할 수 없으므로 그대로 남습니다. 캐시와 나머지 항목을 삭제하려면 ‘전체 기간’을 선택하세요."
        }
        // Privacy: cookies, certificates and HTTPS.
        "Block third-party cookies" => "서드 파티 쿠키 차단",
        "Limit cookies from other sites on pages you visit." => {
            "방문하는 페이지에서 다른 사이트의 쿠키를 제한합니다."
        }
        "Site address" => "사이트 주소",
        "example.com" => "example.com",
        "Sites allowed to use third-party cookies" => "서드 파티 쿠키 사용이 허용된 사이트",
        "Third-party cookies" => "서드 파티 쿠키",
        "Manage certificates and trust settings in Chromium." => {
            "Chromium에서 인증서와 신뢰 설정을 관리합니다."
        }
        "Manage certificates" => "인증서 관리",
        "Always use HTTPS" => "항상 보안 연결 사용",
        "Upgrade top-level web requests to HTTPS. Localhost remains available for local development." => {
            "최상위 웹 요청을 HTTPS로 업그레이드합니다. 로컬 개발을 위해 localhost는 계속 사용할 수 있습니다."
        }
        // Privacy: dangerous sites and private windows.
        "Warn about dangerous sites" => "위험한 사이트 경고",
        "Before a page on a public list of phishing and malware sites opens, Sid warns you and lets you go back. The lists are kept on this computer: no address you visit is sent anywhere." => {
            "피싱 및 멀웨어 사이트의 공개 목록에 있는 페이지가 열리기 전에 Sid가 경고하고 뒤로 돌아갈 수 있게 해 줍니다. 목록은 이 컴퓨터에 보관되므로 방문하는 주소는 어디로도 전송되지 않습니다."
        }
        "Dangerous-site lists" => "위험한 사이트 목록",
        "Lock private windows" => "시크릿 창 잠금",
        "When Sid is in the background, private windows hide their tabs and pages until Touch ID or your Mac password unlocks them." => {
            "Sid가 백그라운드에 있을 때 시크릿 창은 Touch ID나 Mac 암호로 잠금을 해제할 때까지 탭과 페이지를 숨깁니다."
        }
        // Privacy: browser identity and time zone.
        "Custom user agent" => "사용자 지정 사용자 에이전트",
        "Mozilla/5.0 …" => "Mozilla/5.0 …",
        "Use" => "적용",
        "Time zone" => "시간대",
        "Europe/Paris; empty for this computer's" => "Europe/Paris, 비워 두면 이 컴퓨터의 시간대",
        "Sid (as it is)" => "Sid(있는 그대로)",
        "Chrome on Windows" => "Chrome(Windows)",
        "Chrome on a Mac" => "Chrome(Mac)",
        "Safari on a Mac" => "Safari(Mac)",
        "Firefox on Windows" => "Firefox(Windows)",
        "Safari on an iPhone" => "Safari(iPhone)",
        "Custom" => "사용자 지정",
        "Browser identity" => "브라우저 식별 정보",
        "The browser this profile's pages are told they run in, in requests and to their scripts. Pages that open afterward see it." => {
            "이 프로필의 페이지가 요청과 스크립트에서 실행 환경으로 인식하는 브라우저입니다. 이후에 열리는 페이지부터 적용됩니다."
        }
        "An IANA name such as America/New_York. Empty, this computer's." => {
            "America/New_York 같은 IANA 이름입니다. 비워 두면 이 컴퓨터의 시간대를 사용합니다."
        }
        "Time zone pages see" => "페이지가 인식하는 시간대",
        // Privacy: delete data when Sid quits.
        "Delete data when Sid quits" => "Sid 종료 시 데이터 삭제",
        "Cookies and other site data, caches and the history of visits go each time Sid quits. Bookmarks, passwords, settings and open tabs stay." => {
            "Sid를 종료할 때마다 쿠키와 기타 사이트 데이터, 캐시, 방문 기록이 삭제됩니다. 북마크, 비밀번호, 설정, 열려 있는 탭은 유지됩니다."
        }
        _ => return None,
    })
}
