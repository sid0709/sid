pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // Privacy: tracking, the safety check, ads and trackers, stealth mode.
        "Do Not Track" => "추적 안 함",
        "Websites decide how to respond to the request." => {
            "요청에 어떻게 응답할지는 웹사이트가 결정합니다."
        }
        "Send a “Do Not Track” request" => "“추적 안 함” 요청 보내기",
        "Manage permissions and site exceptions." => "권한과 사이트 예외를 관리합니다.",
        "Open a private session that clears its browsing data when closed." => {
            "닫을 때 인터넷 사용 기록이 삭제되는 시크릿 세션을 엽니다."
        }
        "New incognito window" => "새 시크릿 창",
        "Turn on" => "켜기",
        "Review" => "검토",
        "Some of these need a look: they have a button." => {
            "일부 항목은 확인이 필요하며, 해당 항목에는 버튼이 있습니다."
        }
        "Safety check" => "안전 확인",
        "Ads and trackers are stopped before they load." => {
            "광고와 추적기가 로드되기 전에 차단됩니다."
        }
        "Cookies from other sites are blocked, except on the sites you listed." => {
            "다른 사이트의 쿠키는 차단되며, 목록에 추가한 사이트에서는 예외입니다."
        }
        "Web addresses are upgraded to HTTPS." => "웹 주소가 HTTPS로 업그레이드됩니다.",
        "Secure connections" => "보안 연결",
        "A page that phishing and malware lists name is not opened without a warning." => {
            "피싱 및 멀웨어 목록에 있는 페이지는 경고 없이는 열리지 않습니다."
        }
        "Dangerous-site warning" => "위험한 사이트 경고",
        "Sid keeps itself up to date: it downloads a newer release and installs it when you quit." => {
            "Sid는 새 릴리스를 스스로 내려받고 종료할 때 설치하여 항상 최신 상태를 유지합니다."
        }
        "Update check" => "업데이트 확인",
        "No saved sign-in has a weak, reused or breached password." => {
            "저장된 로그인 정보 중 비밀번호가 취약하거나 재사용되었거나 유출된 항목이 없습니다."
        }
        "No site has been given your camera, microphone or location for good." => {
            "카메라, 마이크 또는 위치 사용이 영구적으로 허용된 사이트가 없습니다."
        }
        "Camera, microphone and location" => "카메라, 마이크 및 위치",
        "Block ads and trackers" => "광고 및 추적기 차단",
        "Before they are downloaded, with Brave's own blocker and the lists it starts with: pages load faster and with less memory. The shield beside the address turns it off for one site." => {
            "다운로드되기 전에 Brave의 자체 차단 기능과 기본 목록으로 차단하므로 페이지가 더 빠르게 로드되고 메모리를 덜 사용합니다. 주소창 옆의 방패 아이콘으로 사이트별로 끌 수 있습니다."
        }
        "EasyList, EasyPrivacy, uBlock Origin Unbreak and Cookie notices, checked once a day." => {
            "EasyList, EasyPrivacy, uBlock Origin Unbreak, 쿠키 알림 목록을 하루에 한 번 확인합니다."
        }
        "Update Now" => "지금 업데이트",
        "Lists" => "목록",
        "What the blocker stopped in this profile's normal windows, by day. Only counts and the hosts that were blocked are kept, for 90 days at most; private windows add nothing." => {
            "이 프로필의 일반 창에서 차단된 항목을 일별로 보여 줍니다. 횟수와 차단된 호스트만 최대 90일 동안 보관되며, 시크릿 창에서는 아무것도 기록되지 않습니다."
        }
        "Nothing has been counted yet. {}" => "아직 집계된 항목이 없습니다. {}",
        "Report" => "보고서",
        "Stealth mode" => "스텔스 모드",
        "Asks macOS to leave Sid windows out of supported screenshots, recordings, and screen sharing. The menu bar and Dock still show. The agent still sees its pages." => {
            "macOS에 Sid 창을 지원되는 스크린샷, 화면 녹화, 화면 공유에서 제외하도록 요청합니다. 메뉴 막대와 Dock은 계속 표시됩니다. 에이전트는 자신의 페이지를 계속 볼 수 있습니다."
        }
        // Site Settings.
        "Choices of the profile {}" => "{} 프로필의 설정",
        "Each profile keeps its own site choices." => {
            "각 프로필은 사이트별 설정을 따로 보관합니다."
        }
        "Open System Settings" => "시스템 설정 열기",
        "Sites ask before they use it, and choose the device then. Whether Sid may use it at all is set in the system." => {
            "사이트는 사용하기 전에 먼저 허용을 요청하며, 사용할 기기는 그때 선택합니다. Sid가 이를 사용할 수 있는지 여부 자체는 시스템에서 설정합니다."
        }
        "Camera" => "카메라",
        "Microphone" => "마이크",
        "Block autoplay" => "자동 재생 차단",
        "Video and sound play only after you click or type on the page. For every profile; applies when Sid starts again." => {
            "동영상과 소리는 페이지에서 클릭하거나 입력한 후에만 재생됩니다. 모든 프로필에 적용되며, Sid를 다시 시작하면 반영됩니다."
        }
        "Allow" => "허용",
        "JavaScript" => "JavaScript",
        "Images" => "이미지",
        "Pop-ups and redirects" => "팝업 및 리디렉션",
        "Open in Sid" => "Sid에서 열기",
        "Download" => "다운로드",
        "PDF documents" => "PDF 문서",
        "Download saves a PDF to your download folder instead of showing it in the tab." => {
            "다운로드를 선택하면 PDF를 탭에 표시하지 않고 다운로드 폴더에 저장합니다."
        }
        "Ask each time or block without asking. A site with its own choice keeps it." => {
            "매번 묻거나 묻지 않고 차단합니다. 자체 설정이 있는 사이트는 그 설정을 유지합니다."
        }
        "When a site asks" => "사이트가 요청할 때",
        "Location" => "위치",
        "Notifications" => "알림",
        "Clipboard" => "클립보드",
        "Automatic downloads" => "자동 다운로드",
        "MIDI devices" => "MIDI 기기",
        "File editing" => "파일 수정",
        "Fonts on your computer" => "컴퓨터의 글꼴",
        "Window management" => "창 관리",
        "Device use" => "기기 사용 여부",
        "Cookies and site data across sites" => "사이트 간 쿠키 및 사이트 데이터",
        "Sound" => "소리",
        "What sites may do without asking. A site with its own choice keeps it." => {
            "사이트가 묻지 않고 할 수 있는 동작입니다. 자체 설정이 있는 사이트는 그 설정을 유지합니다."
        }
        "On every page" => "모든 페이지에서",
        "Permission" => "권한",
        "Use default" => "기본값 사용",
        "Site choice" => "사이트별 설정",
        "Site exception" => "사이트 예외",
        "Forget all" => "모두 초기화",
        "Remove all custom site choices?" => "사이트별 맞춤 설정을 모두 삭제할까요?",
        "Reset site permission, cookie and zoom exceptions." => {
            "사이트 권한, 쿠키, 확대/축소 예외를 초기화합니다."
        }
        "Forget every site’s choices" => "모든 사이트의 설정 초기화",
        "Choose a different permission for this website." => {
            "이 웹사이트에 다른 권한을 지정합니다."
        }
        "Add a site" => "사이트 추가",
        "Zoom percent" => "확대/축소 비율(%)",
        "Add a zoom exception" => "확대/축소 예외 추가",
        "Set the page zoom for a particular site." => {
            "특정 사이트의 페이지 확대/축소를 설정합니다."
        }
        "Zoom" => "확대/축소",
        "Visited sites and site exceptions appear here." => {
            "방문한 사이트와 사이트 예외가 여기에 표시됩니다."
        }
        "No sites yet" => "아직 사이트 없음",
        "All sites" => "모든 사이트",
        // Performance.
        "Inactive tabs appearance" => "비활성 탭 모양",
        "Show a dotted circle around the site icon when a tab is inactive." => {
            "탭이 비활성 상태일 때 사이트 아이콘 주위에 점선으로 된 원을 표시합니다."
        }
        "Choose whether to show preview images and memory usage." => {
            "미리보기 이미지와 메모리 사용량을 표시할지 선택합니다."
        }
        "Tab hover preview card appearance" => "탭 호버 미리보기 카드 모양",
        "Sid keeps these sites active even when their tabs are hidden." => {
            "탭이 백그라운드에 있어도 Sid는 이 사이트를 활성 상태로 유지합니다."
        }
        "Always keep these sites active" => "다음 사이트를 항상 활성 상태로 유지",
        "Memory Saver" => "메모리 절약 모드",
        "Sid pauses hidden tabs and asks Chromium to reclaim unused memory. Tabs resume when opened. Pinned tabs and pages playing media stay active." => {
            "Sid는 백그라운드 탭을 일시정지하고 Chromium에 사용하지 않는 메모리를 확보하도록 요청합니다. 탭을 열면 재개됩니다. 고정된 탭과 미디어를 재생 중인 페이지는 활성 상태로 유지됩니다."
        }
        "2 hours" => "2시간",
        "4 hours" => "4시간",
        "6 hours" => "6시간",
        "Discard inactive tabs" => "비활성 탭 메모리 해제",
        "Sid frees the page of a tab that has been hidden for this long and loads it again when the tab is opened. Pinned tabs, playing media and kept-active sites stay loaded." => {
            "Sid는 선택한 시간 동안 백그라운드에 있던 탭의 메모리를 해제하고, 탭을 열면 다시 로드합니다. 고정된 탭, 미디어를 재생 중인 탭, 활성 상태로 유지하도록 설정한 사이트는 로드된 상태로 유지됩니다."
        }
        "After 1 day" => "1일 후",
        "After 1 week" => "1주 후",
        "After 1 month" => "1개월 후",
        "Close inactive tabs" => "비활성 탭 닫기",
        "Sid moves tabs that nobody has viewed for this long to the recently closed list, where they can be reopened." => {
            "Sid는 선택한 기간 동안 아무도 보지 않은 탭을 최근에 닫은 탭 목록으로 이동하며, 여기에서 다시 열 수 있습니다."
        }
        "Preload pages" => "페이지 미리 로드",
        "Sid preloads pages which makes browsing and searching faster. Each profile keeps its own choice; a profile that uses a proxy preloads nothing." => {
            "Sid가 페이지를 미리 로드하여 더 빠르게 탐색하고 검색할 수 있습니다. 각 프로필은 자체 설정을 유지하며, 프록시를 사용하는 프로필은 아무것도 미리 로드하지 않습니다."
        }
        "Standard" => "표준",
        "Extended" => "확장",
        "Preloading level" => "미리 로드 수준",
        "Extended preloading loads more pages and may use more data." => {
            "확장된 미리 로드는 더 많은 페이지를 로드하며 데이터를 더 많이 사용할 수 있습니다."
        }
        // Downloads.
        "Change…" => "변경…",
        "Ask where to save each file" => "각 파일의 저장 위치 확인",
        "Choose the destination when you download a file." => {
            "파일을 다운로드할 때 저장할 위치를 선택합니다."
        }
        "Ask where to save each file before downloading" => {
            "다운로드 전에 각 파일의 저장 위치 확인"
        }
        "Show downloads when they’re done" => "완료 시 다운로드 표시",
        "Open the Downloads page after a file finishes." => {
            "파일 다운로드가 끝나면 다운로드 페이지를 엽니다."
        }
        "Show in Finder" => "Finder에서 보기",
        "Open the folder" => "폴더 열기",
        // Languages: translation, then the names of the languages (Chrome's translation list).
        "Use Google Translate" => "Google 번역 사용",
        "Enable Translate commands. Page text is sent to Google when you use them." => {
            "번역 명령을 사용 설정합니다. 이 명령을 사용하면 페이지 텍스트가 Google로 전송됩니다."
        }
        "Afrikaans" => "아프리칸스어",
        "Albanian" => "알바니아어",
        "Amharic" => "암하라어",
        "Arabic" => "아랍어",
        "Armenian" => "아르메니아어",
        "Assamese" => "아삼어",
        "Aymara" => "아이마라어",
        "Azerbaijani" => "아제르바이잔어",
        "Bambara" => "밤바라어",
        "Basque" => "바스크어",
        "Belarusian" => "벨라루스어",
        "Bengali" => "벵골어",
        "Bhojpuri" => "호즈푸리어",
        "Bosnian" => "보스니아어",
        "Bulgarian" => "불가리아어",
        "Burmese (Myanmar)" => "미얀마어(버마어)",
        "Catalan" => "카탈로니아어",
        "Cebuano" => "세부아노어",
        "Chinese (Simplified)" => "중국어(간체)",
        "Chinese (Traditional)" => "중국어(번체)",
        "Corsican" => "코르시카어",
        "Croatian" => "크로아티아어",
        "Czech" => "체코어",
        "Danish" => "덴마크어",
        "Dhivehi" => "디베히어",
        "Dogri" => "도그리어",
        "Dutch" => "네덜란드어",
        "English" => "영어",
        "Esperanto" => "에스페란토어",
        "Estonian" => "에스토니아어",
        "Ewe" => "에웨어",
        "Filipino" => "필리핀어",
        "Finnish" => "핀란드어",
        "French" => "프랑스어",
        "Frisian" => "프리지아어",
        "Galician" => "갈리시아어",
        "Georgian" => "조지아어",
        "German" => "독일어",
        "Greek" => "그리스어",
        "Guarani" => "과라니어",
        "Gujarati" => "구자라트어",
        "Haitian Creole" => "아이티 크리올어",
        "Hausa" => "하우사어",
        "Hawaiian" => "하와이어",
        "Hebrew" => "히브리어",
        "Hindi" => "힌디어",
        "Hmong" => "몽어",
        "Hungarian" => "헝가리어",
        "Icelandic" => "아이슬란드어",
        "Igbo" => "이그보어",
        "Ilocano" => "일로카노어",
        "Indonesian" => "인도네시아어",
        "Irish" => "아일랜드어",
        "Italian" => "이탈리아어",
        "Japanese" => "일본어",
        "Javanese" => "자바어",
        "Kannada" => "칸나다어",
        "Kazakh" => "카자흐어",
        "Khmer" => "크메르어",
        "Kinyarwanda" => "르완다어",
        "Konkani" => "콘칸어",
        "Korean" => "한국어",
        "Krio" => "크리오어",
        "Kurdish (Kurmanji)" => "쿠르드어(쿠르만지)",
        "Kurdish (Sorani)" => "쿠르드어(소라니)",
        "Kyrgyz" => "키르기스어",
        "Lao" => "라오어",
        "Latin" => "라틴어",
        "Latvian" => "라트비아어",
        "Lingala" => "링갈라어",
        "Lithuanian" => "리투아니아어",
        "Luganda" => "루간다어",
        "Luxembourgish" => "룩셈부르크어",
        _ => return None,
    })
}
