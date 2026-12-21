pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // Names of languages, as Chrome's Korean writes them.
        "Macedonian" => "마케도니아어",
        "Maithili" => "마이틸리어",
        "Malagasy" => "말라가시어",
        "Malay" => "말레이어",
        "Malayalam" => "말라얄람어",
        "Maltese" => "몰타어",
        "Maori" => "마오리어",
        "Marathi" => "마라티어",
        "Meiteilon (Manipuri)" => "메이테이어(마니푸리어)",
        "Mizo" => "미조어",
        "Mongolian" => "몽골어",
        "Nepali" => "네팔어",
        "Norwegian" => "노르웨이어",
        "Nyanja (Chichewa)" => "냔자어(치체와어)",
        "Odia (Oriya)" => "오디아어(오리야어)",
        "Oromo" => "오로모어",
        "Pashto" => "파슈토어",
        "Persian" => "페르시아어",
        "Polish" => "폴란드어",
        "Portuguese" => "포르투갈어",
        "Punjabi" => "펀자브어",
        "Quechua" => "케추아어",
        "Romanian" => "루마니아어",
        "Russian" => "러시아어",
        "Samoan" => "사모아어",
        "Sanskrit" => "산스크리트어",
        "Scots Gaelic" => "스코틀랜드 게일어",
        "Sepedi" => "북부 소토어",
        "Serbian" => "세르비아어",
        "Sesotho" => "남부 소토어",
        "Shona" => "쇼나어",
        "Sindhi" => "신디어",
        "Sinhala" => "싱할라어",
        "Slovak" => "슬로바키아어",
        "Slovenian" => "슬로베니아어",
        "Somali" => "소말리어",
        "Spanish" => "스페인어",
        "Sundanese" => "순다어",
        "Swahili" => "스와힐리어",
        "Swedish" => "스웨덴어",
        "Tajik" => "타지크어",
        "Tamil" => "타밀어",
        "Tatar" => "타타르어",
        "Telugu" => "텔루구어",
        "Thai" => "태국어",
        "Tigrinya" => "티그리냐어",
        "Tsonga" => "총가어",
        "Turkish" => "튀르키예어",
        "Turkmen" => "투르크멘어",
        "Twi (Akan)" => "트위어(아칸어)",
        "Ukrainian" => "우크라이나어",
        "Urdu" => "우르두어",
        "Uyghur" => "위구르어",
        "Uzbek" => "우즈베크어",
        "Vietnamese" => "베트남어",
        "Welsh" => "웨일스어",
        "Xhosa" => "코사어",
        "Yiddish" => "이디시어",
        "Yoruba" => "요루바어",
        "Zulu" => "줄루어",
        // Languages: translation, spell check, Sid's own language and the languages you read.
        "Translate pages into" => "페이지를 번역할 언어",
        "The language offered first when you choose Translate." => {
            "번역을 선택할 때 가장 먼저 제안되는 언어입니다."
        }
        "Spell check" => "맞춤법 검사",
        "Check for spelling errors when you type on web pages." => {
            "웹페이지에 입력할 때 맞춤법 오류를 검사합니다."
        }
        "Word" => "단어",
        "Add a new word" => "새 단어 추가",
        "Add a word to Chromium’s dictionary for this profile." => {
            "이 프로필의 Chromium 사전에 단어를 추가합니다."
        }
        "Customize spell check" => "맞춤법 검사 맞춤설정",
        "The language you write in" => "내가 쓰는 언어",
        "Answers in" => "답변 언어",
        "The language Sid uses for its replies." => "Sid가 답변에 사용하는 언어입니다.",
        "Same as the system" => "시스템과 동일",
        "Sid’s language" => "Sid 표시 언어",
        "The menus, context menus and bars of Sid itself. Applies when Sid starts again; settings pages are in English for now." => {
            "Sid 자체의 메뉴, 컨텍스트 메뉴, 설정 페이지, 바에 적용됩니다. Sid를 다시 시작하면 반영됩니다."
        }
        "English (United States)" => "영어(미국)",
        "English (United Kingdom)" => "영어(영국)",
        "Portuguese (Brazil)" => "포르투갈어(브라질)",
        "Language" => "언어",
        "Language code, such as en-US" => "언어 코드(예: en-US)",
        "Add a language" => "언어 추가",
        "Add the languages you read, in the order you prefer them. Websites use this order." => {
            "읽을 수 있는 언어를 선호하는 순서대로 추가하세요. 웹사이트는 이 순서를 따릅니다."
        }
        "Your languages" => "내 언어",
        // Accessibility, and the keyboard shortcuts that sit on its page.
        "Caret browsing" => "캐럿 브라우징",
        "Press F7 to turn caret browsing on or off." => {
            "F7 키를 눌러 캐럿 브라우징을 켜거나 끄세요."
        }
        "Navigate pages with a text cursor" => "텍스트 커서로 페이지 탐색",
        "Use system captions for audio in Sid and other apps." => {
            "Sid와 다른 앱의 오디오에 시스템 자막을 사용합니다."
        }
        "Caption preferences" => "자막 환경설정",
        "Set how your trackpad navigates back and forward." => {
            "트랙패드로 뒤로 또는 앞으로 이동하는 방식을 설정합니다."
        }
        "Swipe between pages" => "페이지 쓸어넘기기",
        "Screen reader, magnification, display and spoken content." => {
            "스크린 리더, 확대, 디스플레이, 말하기 콘텐츠 설정입니다."
        }
        "Your computer’s accessibility settings" => "컴퓨터의 접근성 설정",
        "Open the Chrome Web Store." => "Chrome Web Store를 엽니다.",
        "Add accessibility features" => "접근성 기능 추가",
        "Highlight the focused object" => "포커스된 객체 강조 표시",
        "A ring around the link, button or field that has the keyboard, on pages that open afterward." => {
            "이후에 열리는 페이지에서 키보드 포커스가 있는 링크, 버튼 또는 입력란 주위에 테두리를 표시합니다."
        }
        "Reduce motion" => "동작 줄이기",
        "Panels and tabs appear without sliding, and the start page does not spin. Sid also follows your system’s Reduce motion setting." => {
            "패널과 탭이 슬라이드 없이 바로 나타나고 시작 페이지가 회전하지 않습니다. Sid는 시스템의 동작 줄이기 설정도 따릅니다."
        }
        "New keys for {}" => "{}의 새 단축키",
        "Set" => "지정",
        "Search Tabs" => "탭 검색",
        "Find in Page" => "페이지에서 찾기",
        "Bookmark All Tabs" => "모든 탭 북마크",
        "Sid Panel" => "Sid 패널",
        "Print" => "인쇄",
        "Reset every keyboard shortcut?" => "모든 단축키를 초기화할까요?",
        "Reset all shortcuts" => "모든 단축키 초기화",
        "Press Change, then the keys you want. A new shortcut works at once, in pages too." => {
            "변경을 누른 뒤 원하는 키를 누르세요. 새 단축키는 바로 적용되며, 페이지 안에서도 작동합니다."
        }
        "Changed from {}" => "{}에서 변경됨",
        "Shortcut for {}" => "{} 단축키",
        "Press the keys you want. Sid holds them here, so they do nothing else while this is open." => {
            "원하는 키를 누르세요. 이 창이 열려 있는 동안 누른 키는 다른 동작을 하지 않습니다."
        }
        "Listening for keys…" => "키 입력을 기다리는 중…",
        "Default shortcut" => "기본 단축키",
        "Keys the system keeps for itself never reach Sid." => {
            "시스템이 직접 쓰는 키는 Sid에 전달되지 않습니다."
        }
        "Hold Command, Control or Option with a key, or use a function key." => {
            "Command, Control 또는 Option 키와 함께 누르거나 기능 키를 사용하세요."
        }
        "Already used by {}." => "이미 {}에 사용 중입니다.",
        "This is the default." => "기본 단축키입니다.",
        "This is the shortcut now." => "지금 쓰고 있는 단축키입니다.",
        "Press Save to use these keys." => "이 키를 쓰려면 ‘저장’을 누르세요.",
        "Sid cannot use this key." => "Sid에서 사용할 수 없는 키입니다.",
        "“{}” is already used by {}." => "“{}” 단축키는 이미 {}에 사용 중입니다.",
        "Focus the address bar" => "주소창 선택",
        "Fill the page" => "페이지 자동 완성",
        "Ask About Selection" => "선택 영역에 대해 질문",
        "Show Tabs Vertically or Horizontally" => "탭을 세로 또는 가로로 표시",
        "Next Tab" => "다음 탭",
        "Previous Tab" => "이전 탭",
        "Undo" => "실행 취소",
        "Go to Tab" => "탭으로 이동",
        "Keyboard shortcuts" => "키보드 단축키",
        // System.
        "Show folder" => "폴더 보기",
        "Sid’s folder" => "Sid 폴더",
        "Keep Sid running after closing the last window." => {
            "마지막 창을 닫은 뒤에도 Sid를 계속 실행합니다."
        }
        "Keep Sid running" => "Sid 계속 실행",
        "Continue running background apps when Sid is closed" => {
            "Sid를 닫을 때 백그라운드 앱을 계속 실행"
        }
        "Show in folder" => "폴더에서 보기",
        "Errors recorded by the engine." => "엔진이 기록한 오류입니다.",
        "Chromium’s log" => "Chromium 로그",
        "Manage each extension’s shortcuts in this profile." => {
            "이 프로필에서 각 확장 프로그램의 단축키를 관리합니다."
        }
        "Keyboard shortcuts for extensions" => "확장 프로그램 키보드 단축키",
        "Graphics acceleration" => "그래픽 가속",
        "Applies to Chromium across all profiles." => "모든 프로필의 Chromium에 적용됩니다.",
        "Use graphics acceleration when available" => "가능한 경우 그래픽 가속 사용",
        "Open system settings" => "시스템 설정 열기",
        "The Mac's Network settings. A profile's own proxy is set in Profiles." => {
            "Mac의 네트워크 설정입니다. 프로필별 프록시는 ‘프로필’에서 설정합니다."
        }
        "Open your computer’s proxy settings" => "컴퓨터의 프록시 설정 열기",
        "View this build and profile." => "이 빌드와 프로필의 정보를 확인합니다.",
        "System information" => "시스템 정보",
        "View rendering information." => "렌더링 정보를 확인합니다.",
        "Graphics" => "그래픽",
        "View process isolation information." => "프로세스 격리 정보를 확인합니다.",
        "Sandbox" => "샌드박스",
        // Reset settings.
        "Reset settings" => "설정 초기화",
        "Restore the browser preferences for this profile and turn off Stealth mode for all Sid windows?" => {
            "이 프로필의 브라우저 환경설정을 복원하고 모든 Sid 창에서 스텔스 모드를 끌까요?"
        }
        "Restore appearance, search, startup, downloads and site permissions. Bookmarks and history are kept." => {
            "모양, 검색, 시작 시, 다운로드, 사이트 권한을 복원합니다. 북마크와 방문 기록은 유지됩니다."
        }
        "Restore settings to their original defaults" => "설정을 원래 기본값으로 복원",
        // About Sid.
        "Version {}" => "버전 {}",
        "Check for the latest published Sid release." => "게시된 최신 Sid 릴리스를 확인합니다.",
        "Check for updates" => "업데이트 확인",
        "Update Sid automatically" => "Sid 자동 업데이트",
        "Looks for a newer release when Sid starts and every few hours after that, through the profile’s proxy if it has one, downloads and checks it, and puts it in place when you quit Sid. Nothing is asked." => {
            "Sid를 시작할 때와 그 뒤 몇 시간마다, 프로필에 프록시가 있으면 해당 프록시를 통해 새 릴리스를 확인하고 내려받아 검증한 뒤 Sid를 종료할 때 적용합니다. 아무것도 묻지 않습니다."
        }
        "Sid {} is ready" => "Sid {} 준비됨",
        "It is downloaded and checked. Sid puts it in place when you quit, and opens as the new version the next time." => {
            "내려받고 검증을 마쳤습니다. Sid를 종료할 때 적용되며, 다음에 열면 새 버전으로 실행됩니다."
        }
        "Looking for a newer Sid release…" => "새 Sid 릴리스를 확인하는 중…",
        "Sid is already looking for a newer release. Settings shows what it finds." => {
            "Sid가 이미 새 릴리스를 확인하고 있습니다. 결과는 설정에 표시됩니다."
        }
        "Sid {} is downloaded and checked. Sid puts it in place when you quit." => {
            "Sid {} 버전을 내려받고 검증을 마쳤습니다. Sid를 종료할 때 적용됩니다."
        }
        "Sid {} is available, but it could not be downloaded: {}" => {
            "Sid {} 버전을 사용할 수 있지만 내려받지 못했습니다: {}"
        }
        "Sid {} is available. This copy cannot update itself; download it from the releases page." => {
            "Sid {} 버전을 사용할 수 있습니다. 이 사본은 스스로 업데이트할 수 없으니 릴리스 페이지에서 내려받으세요."
        }
        "This build has no release key built in, so update signatures are not checked. An update is compared only with the checksums published beside it." => {
            "이 빌드에는 릴리스 키가 내장되어 있지 않아 업데이트 서명을 확인하지 않습니다. 업데이트는 함께 게시된 체크섬과만 비교됩니다."
        }
        "Update signatures" => "업데이트 서명",
        "Chromium" => "Chromium",
        "Chromium Embedded Framework" => "Chromium Embedded Framework",
        "User agent" => "사용자 에이전트",
        "Sid is made possible by the Chromium open source project and other open source software." => {
            "Sid는 Chromium 오픈소스 프로젝트와 기타 오픈소스 소프트웨어 덕분에 만들어졌습니다."
        }
        "Open source licenses" => "오픈소스 라이선스",
        // The Settings page itself: its navigation, its search, and what each page says of itself.
        "Settings sections" => "설정 섹션",
        "Search settings" => "설정 검색",
        "Clear the search" => "검색어 지우기",
        "The people who use Sid, each with their own windows, history and sign-ins." => {
            "각자 자신의 창, 방문 기록, 로그인 정보를 가진 Sid 사용자입니다."
        }
        "What Sid remembers of you: your instructions, preferences and facts, and your files." => {
            "Sid가 기억하는 내 정보: 지시, 선호, 사실, 그리고 파일."
        }
        "Key Vault" => "키 보관함",
        "Cards, numbers and keys Sid uses without ever reading them." => {
            "Sid가 값을 읽지 않고 사용하는 카드, 번호, 키입니다."
        }
        "Saved passwords, and the accounts Sid signs in with." => {
            "저장된 비밀번호와 Sid가 로그인에 사용하는 계정입니다."
        }
        "The cards and addresses Sid fills in for you." => {
            "Sid가 대신 입력해 주는 카드와 주소입니다."
        }
        "Accounts Sid may use for you, such as mail and calendars." => {
            "Sid가 대신 사용할 수 있는 계정(메일, 캘린더 등)입니다."
        }
        "Skills that teach Sid, and the servers that give it tools." => {
            "Sid를 가르치는 스킬과 Sid에게 도구를 제공하는 서버입니다."
        }
        "The sid command, for your terminal and your coding agents." => {
            "터미널과 코딩 에이전트를 위한 sid 명령어입니다."
        }
        "Circle anything on a page and ask Sid about it." => {
            "페이지에서 무엇이든 동그라미로 둘러싸고 Sid에게 물어보세요."
        }
        "What you asked Sid, day by day." => "내가 Sid에게 시킨 일을 날짜별로 보여 줍니다.",
        "How Sid looks: its theme, its tabs and its type." => "Sid의 모양: 테마, 탭, 글꼴.",
        "Where what you type in the address goes, and the shortcuts that search one site." => {
            "주소창에 입력한 내용이 전달되는 곳과 특정 사이트를 검색하는 바로가기입니다."
        }
        "Whether links from other apps open in Sid." => "다른 앱의 링크를 Sid에서 열지 여부입니다.",
        "What Sid opens when it starts, and how it quits." => {
            "Sid가 시작할 때 여는 페이지와 종료 방식입니다."
        }
        "The start page, and what a new tab shows." => "시작 페이지와 새 탭에 표시되는 내용입니다.",
        "Shields, browsing data, cookies and security." => {
            "광고 및 추적기 차단, 인터넷 사용 기록, 쿠키, 보안입니다."
        }
        "What sites may do, and the devices they may use." => {
            "사이트가 할 수 있는 작업과 사용할 수 있는 기기입니다."
        }
        "Memory, energy, and how fast pages open." => "메모리, 에너지, 페이지가 열리는 속도입니다.",
        "Where downloads go, and what happens when they finish." => {
            "다운로드한 파일이 저장되는 위치와 다운로드가 끝난 후의 동작입니다."
        }
        "Sid's languages, translation and spell check." => "Sid의 언어, 번역, 맞춤법 검사입니다.",
        "Ways to read and move through pages more easily." => {
            "페이지를 더 쉽게 읽고 이동할 수 있는 방법입니다."
        }
        "Background apps, graphics, the proxy, and Sid's folders." => {
            "백그라운드 앱, 그래픽, 프록시, Sid 폴더입니다."
        }
        "Put Sid's settings back as they were." => "Sid의 설정을 원래대로 되돌립니다.",
        // Extensions, History and Bookmarks.
        "Open Store" => "스토어 열기",
        "Chrome Web Store" => "Chrome Web Store",
        "Open Manager" => "관리자 열기",
        "Manage Extensions" => "확장 프로그램 관리",
        "Open Shortcuts" => "단축키 열기",
        "Keyboard Shortcuts" => "키보드 단축키",
        "Details" => "세부정보",
        "Installed extensions" => "설치된 확장 프로그램",
        "Browser extensions installed in this profile." => {
            "이 프로필에 설치된 브라우저 확장 프로그램입니다."
        }
        "Sid's version, and its updates." => "Sid의 버전과 업데이트 정보입니다.",
        "History is empty" => "방문 기록이 없습니다",
        "Pages visited in this profile." => "이 프로필에서 방문한 페이지입니다.",
        "Folder name" => "폴더 이름",
        "Create" => "만들기",
        _ => return None,
    })
}
