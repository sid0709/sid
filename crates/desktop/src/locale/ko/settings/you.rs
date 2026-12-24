pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // AI features: the switch, and what each feature is set to.
        "Use AI features" => "AI 기능 사용",
        "The agent panel, the Full Agent, Lasso, Group Tabs with AI and Ask in the address bar. Off, none of them shows and no model is called." => {
            "에이전트 패널, 풀 에이전트, 올가미, AI로 탭 그룹 만들기, 주소창에서 묻기. 끄면 어느 것도 표시되지 않고 모델도 호출되지 않습니다."
        }
        "On" => "켜짐",
        "Agent panel and Full Agent" => "에이전트 패널 및 풀 에이전트",
        "Lasso on selected text" => "선택한 텍스트에서 올가미",
        "Lasso on an area of the page" => "페이지 영역에서 올가미",
        "Ask in the address bar" => "주소창에서 묻기",
        "What the agent may do" => "에이전트가 할 수 있는 작업",
        "Not set" => "설정되지 않음",
        "Provider key" => "제공업체 키",
        "The agent's permission is chosen in the agent panel or under the Full Agent's composer: Read only, Step by step, Ask first or Auto. Payments and deletions are asked about every time in Ask first, and every important step in Step by step." => {
            "에이전트의 권한은 에이전트 패널이나 Full Agent 입력란 아래에서 ‘읽기 전용’, ‘단계마다 확인’, ‘먼저 묻기’, ‘자동’ 중에서 선택합니다. ‘먼저 묻기’에서는 결제와 삭제를 매번 묻고, ‘단계마다 확인’에서는 중요한 단계마다 묻습니다."
        }
        "AI features" => "AI 기능",
        // You and the Agent: the model each job uses, the runs and the panel.
        "Any model OpenRouter lists. The checks between its batches use the runner's own decision model." => {
            "OpenRouter 목록에 있는 모든 모델을 사용할 수 있습니다. 작업 묶음 사이의 확인에는 실행기 자체의 판단 모델을 사용합니다."
        }
        "Model that drives the page" => "페이지를 조작하는 모델",
        "Think before each step" => "단계마다 먼저 생각하기",
        "The driving model thinks before it answers. Better at hard tasks, but slower at every step and costs more. Off, it answers at once." => {
            "조작을 맡는 모델이 답하기 전에 먼저 생각합니다. 어려운 작업에는 유리하지만 단계마다 느려지고 비용이 늘어납니다. 끄면 바로 답합니다."
        }
        "The driving model" => "조작을 맡는 모델",
        "Use the driving model" => "조작을 맡는 모델 사용",
        "CAPTCHA reader" => "CAPTCHA 판독 모델",
        "Reads a CAPTCHA picture when the agent solves a human check in Auto mode: the characters of an image, or what its pictures show. The driving model still ticks, types and clicks. Choose a model that reads images. Unset, Gemini 4 Neon reads it." => {
            "Auto 모드에서 에이전트가 사람 인증을 풀 때 CAPTCHA 그림을 읽습니다. 이미지의 문자 또는 그림이 무엇을 보여 주는지 읽어 줍니다. 체크박스 누르기, 입력, 클릭은 조작 모델이 계속 맡습니다. 이미지를 읽을 수 있는 모델을 선택하세요. 설정하지 않으면 Gemini 4 Neon이 읽습니다."
        }
        "Gemini 4 Neon" => "Gemini 4 Neon",
        "Use Gemini 4 Neon" => "Gemini 4 Neon 사용",
        "Writes the plan before each run (where it starts, when it is done, its milestones), the chat's answers and the plan of a web search. Every run waits for it before it starts, so a fast model is best. Unset, the driving model does it." => {
            "각 실행 전의 계획(시작 위치, 완료 조건, 중간 목표), 채팅 답변, 웹 검색 계획을 작성합니다. 모든 실행은 이 모델의 작업이 끝나야 시작되므로 빠른 모델이 가장 좋습니다. 설정하지 않으면 조작을 맡는 모델이 작성합니다."
        }
        "Model that plans" => "계획을 세우는 모델",
        "As before" => "이전과 동일",
        "Unset" => "설정 해제",
        "Answers in words that need no page: a conversation, a short look at your mail or calendar. Unset, as before." => {
            "페이지가 필요 없는 텍스트 답변: 대화, 메일이나 캘린더를 간단히 살펴보기. 설정하지 않으면 이전과 동일하게 처리됩니다."
        }
        "Quick answers" => "빠른 답변",
        "Answers that need careful thought: a comparison, a plan, a long piece of writing, a careful reading of several messages. The chat's Auto lets the router choose between quick and deep at no extra call." => {
            "신중하게 생각해야 하는 답변: 비교, 계획, 긴 글, 여러 메시지를 꼼꼼히 읽는 일. 채팅의 ‘자동’을 쓰면 추가 호출 없이 라우터가 빠른 답변과 심층 답변 중에서 선택합니다."
        }
        "Deep answers" => "심층 답변",
        "None" => "없음",
        "Draws a picture you ask for (“draw a cat”), saved in Downloads and shown in the chat. Choose a model whose output includes images; with an OpenAI key or your own server, an images model such as gpt-image-1. Unset, no picture is drawn." => {
            "“고양이 그려 줘”처럼 요청한 그림을 그려 다운로드 폴더에 저장하고 채팅에 표시합니다. 출력에 이미지가 포함되는 모델을 선택하세요. OpenAI 키나 직접 운영하는 서버를 쓰는 경우에는 gpt-image-1 같은 이미지 모델을 선택하세요. 설정하지 않으면 그림을 그리지 않습니다."
        }
        "Pictures" => "그림",
        "Writes the summary of a long run's history when it is folded. Unset, the driving model." => {
            "긴 실행의 기록을 압축할 때 그 요약을 작성합니다. 설정하지 않으면 조작을 맡는 모델이 작성합니다."
        }
        "Summaries" => "요약",
        "Checks" => "확인",
        "The decision model that checks the screen and routes each request: a model of the Decisions API. Empty, the runner's default." => {
            "화면을 확인하고 각 요청을 라우팅하는 판단 모델: Decisions API의 모델입니다. 비워 두면 실행기의 기본값을 사용합니다."
        }
        "Model server" => "모델 서버",
        "An OpenAI-compatible server of your own, such as Ollama (http://localhost:11434/v1) or LM Studio. Set, every model call goes there, with the models named above, and nothing goes to OpenRouter or OpenAI. A key, if it needs one, comes from SID_LOCAL_MODEL_KEY." => {
            "Ollama(http://localhost:11434/v1)나 LM Studio처럼 직접 운영하는 OpenAI 호환 서버입니다. 설정하면 모든 모델 호출이 위에서 지정한 모델을 사용해 이 서버로 전달되며, OpenRouter나 OpenAI로는 아무것도 전송되지 않습니다. 키가 필요한 경우 SID_LOCAL_MODEL_KEY에서 가져옵니다."
        }
        "The model that searches the web for a fact, through OpenRouter. Empty, Perplexity's Sonar." => {
            "OpenRouter를 통해 웹에서 사실을 검색하는 모델입니다. 비워 두면 Perplexity의 Sonar를 사용합니다."
        }
        "Each run's task, steps and pictures are kept in the runs folder." => {
            "각 실행의 작업, 단계, 이미지는 runs 폴더에 보관됩니다."
        }
        "Runs" => "실행 기록",
        "Beside the page in this window (⌘K)." => "이 창에서 페이지 옆에 표시됩니다(⌘K).",
        "Show the agent panel" => "에이전트 패널 표시",
        "How Sid works for you: its key, its models and its runs." => {
            "Sid가 나를 위해 일하는 방식: 모델 키, 모델, 실행 기록."
        }
        // Profiles: add, manage and import.
        "Add…" => "추가…",
        "A profile starts empty with its own history, bookmarks and sign-ins." => {
            "프로필은 빈 상태로 시작하며 방문 기록, 북마크, 로그인 정보를 따로 보관합니다."
        }
        "Add a profile" => "프로필 추가",
        "Open the Profiles window" => "프로필 창 열기",
        "The Profiles window can open, rename, recolor and delete profiles." => {
            "프로필 창에서 프로필을 열고, 이름과 색상을 바꾸고, 삭제할 수 있습니다."
        }
        "Manage profiles" => "프로필 관리",
        "Import…" => "가져오기…",
        "Bring browsing data from another browser into a Sid profile." => {
            "다른 브라우저의 인터넷 사용 기록을 Sid 프로필로 가져옵니다."
        }
        "Import from Chrome, Edge, Safari or Firefox" => {
            "Chrome, Edge, Safari 또는 Firefox에서 가져오기"
        }
        // Profiles: sync and transfer.
        "WebDAV archive address" => "WebDAV 아카이브 주소",
        "https://example.com/sid.profile" => "https://example.com/sid.profile",
        "WebDAV username" => "WebDAV 사용자 이름",
        "Username (optional)" => "사용자 이름(선택사항)",
        "WebDAV password" => "WebDAV 비밀번호",
        "Sync with WebDAV" => "WebDAV로 동기화",
        "Merge and sync" => "병합 및 동기화",
        "Sync carries bookmarks, history, reading list and shortcuts. Settings stay on each computer." => {
            "동기화 대상은 북마크, 방문 기록, 읽기 목록, 바로가기입니다. 설정은 각 컴퓨터에 그대로 남습니다."
        }
        "Archive passphrase" => "아카이브 암호",
        "Export an encrypted copy" => "암호화된 사본 내보내기",
        "Export…" => "내보내기…",
        "The copy holds bookmarks, history, reading list, start page shortcuts, this profile’s settings (search, start page, toolbar, downloads and each site’s choices) and your keyboard shortcuts." => {
            "사본에는 북마크, 방문 기록, 읽기 목록, 시작 페이지 바로가기, 이 프로필의 설정(검색, 시작 페이지, 도구 모음, 다운로드, 사이트별 설정), 키보드 단축키가 들어 있습니다."
        }
        "Cookies are not in it: Chromium keeps them encrypted with a key that stays on this computer, so they cannot be moved. You will sign in to websites again." => {
            "쿠키는 포함되지 않습니다. Chromium이 쿠키를 이 컴퓨터에만 있는 키로 암호화해서 보관하므로 옮길 수 없습니다. 웹사이트에 다시 로그인하게 됩니다."
        }
        "Saved passwords, cards and addresses are not in it: export passwords from Autofill settings (it asks for Touch ID or your Mac password), and add cards and addresses again. The Vault is not in it either: its files can be larger than an archive holds." => {
            "저장된 비밀번호, 카드, 주소는 포함되지 않습니다. 비밀번호는 자동 완성 설정에서 내보내고(Touch ID나 Mac 암호로 확인합니다), 카드와 주소는 다시 추가하세요. 보관함도 포함되지 않습니다. 보관함의 파일이 아카이브에 담을 수 있는 크기보다 클 수 있기 때문입니다."
        }
        "Merge with this profile" => "이 프로필에 병합",
        "Replace this profile’s data" => "이 프로필의 데이터 교체",
        "What to do with this profile’s data" => "이 프로필의 데이터 처리 방법",
        "Import an encrypted copy" => "암호화된 사본 가져오기",
        "Merge adds what is missing and keeps every setting you changed here. Replace asks before it removes anything." => {
            "병합은 없는 항목을 추가하고 여기서 변경한 설정은 모두 유지합니다. 교체는 무언가를 삭제하기 전에 먼저 묻습니다."
        }
        "Sync and transfer…" => "동기화 및 전송…",
        "Use the same passphrase of at least 12 characters on each device." => {
            "각 기기에서 12자 이상의 같은 암호를 사용하세요."
        }
        "Sync and transfer" => "동기화 및 전송",
        "Keep bookmarks, history, reading list and shortcuts on your devices in an encrypted archive." => {
            "암호화된 아카이브로 북마크, 방문 기록, 읽기 목록, 바로가기를 기기 간에 동일하게 유지합니다."
        }
        "Sync" => "동기화",
        // Memory Vault.
        "Memory vault" => "메모리 보관함",
        // The Memory Vault's memories (docs/diary-memory-keys.md).
        "Memories" => "메모리",
        "What the agent remembers for you, and keeps to in every task." => {
            "에이전트가 당신에 대해 기억하고 모든 작업에서 따르는 것입니다."
        }
        "Keep memories by themselves" => "메모리 자동 저장",
        "After each task, Sid keeps what will matter later from what you said: how it should work for you, what you like, and facts about you. It never keeps a password, a code, or a card or account number." => {
            "작업이 끝날 때마다 Sid가 당신이 한 말 중 나중에도 필요한 것을 저장합니다. Sid가 일하는 방식, 좋아하는 것, 당신에 관한 사실입니다. 비밀번호, 인증 코드, 카드·계좌 번호는 저장하지 않습니다."
        }
        "Add a memory" => "메모리 추가",
        "Kind" => "종류",
        "Memory" => "메모리",
        "Aisle seats on flights." => "비행기는 통로 좌석.",
        "Instruction" => "지시",
        "Preference" => "선호",
        "Fact" => "사실",
        "Instructions" => "지시",
        "Preferences" => "선호",
        "Facts" => "사실",
        "Kept by Sid" => "Sid가 저장함",
        "Kept by Sid on {}" => "{}에 Sid가 저장함",
        "Written by you" => "직접 작성함",
        "From your earlier vault: {}" => "이전 보관함에서 옮김: {}",
        "On {} only" => "{}에서만",
        "Pinned" => "고정됨",
        "Edit the memory" => "메모리 수정",
        "A memory you edit is pinned: Sid keeps it as you wrote it." => {
            "직접 수정한 메모리는 고정되어, Sid가 쓴 그대로 유지합니다."
        }
        "Delete this memory?" => "이 메모리를 삭제할까요?",
        "That looks like a password, a code or a card or account number. Keep it in the Key Vault instead." => {
            "비밀번호, 인증 코드, 카드·계좌 번호처럼 보입니다. 키 보관함에 보관하세요."
        }
        "The Memory Vault already holds that." => "메모리 보관함에 이미 있습니다.",
        "The Memory Vault is full. Delete a memory first." => {
            "메모리 보관함이 가득 찼습니다. 먼저 메모리를 삭제하세요."
        }
        // The Key Vault (docs/diary-memory-keys.md).
        "The Key Vault belongs to regular profiles." => "키 보관함은 일반 프로필에만 있습니다.",
        "Values Sid uses for you without ever reading them: each key is a tool of the agent's, typed into a page only on the sites you name, and asked about as you choose. The values stay in this computer's keychain and are never shown here." => {
            "Sid가 값을 읽지 않고 대신 사용하는 값입니다. 키마다 에이전트의 도구가 되어, 지정한 사이트에서만 페이지에 입력되고, 정한 대로 먼저 묻습니다. 값은 이 컴퓨터의 키체인에만 있고 여기에는 표시되지 않습니다."
        }
        "Keys" => "키",
        "Personal Visa" => "개인 Visa",
        "Sites" => "사이트",
        "shop.example, pay.example" => "shop.example, pay.example",
        "When to ask" => "묻는 때",
        "Name on the card" => "카드 소유자 이름",
        "Add a key" => "키 추가",
        "A card's number, expiry, code and name, or one value for any other kind. Fill in the values its kind takes." => {
            "카드는 번호·만료일·보안 코드·이름을, 다른 종류는 값 하나를 입력하세요. 종류에 맞는 값만 채우면 됩니다."
        }
        "Payment card" => "결제 카드",
        "API key" => "API 키",
        "Identity or account number" => "신분증 또는 계좌 번호",
        "Other secret" => "기타 비밀값",
        "As its kind does" => "종류에 따라",
        "Ask me each time" => "매번 묻기",
        "Ask me once a task" => "작업마다 한 번 묻기",
        "Don't ask on its sites" => "지정한 사이트에서는 묻지 않기",
        "Value (an API key, a number or a text)" => "값 (API 키, 번호, 텍스트)",
        "Expiry (MM/YY)" => "만료일 (MM/YY)",
        "Security code" => "보안 코드",
        "Any https page" => "모든 https 페이지",
        "On {}" => "{}에서",
        "Asked each time" => "매번 물음",
        "Asked once a task" => "작업마다 한 번 물음",
        "Not asked on its sites" => "지정한 사이트에서는 묻지 않음",
        "Used {} times" => "{}번 사용됨",
        "Where the key is used" => "키를 쓰는 곳",
        "With no site named, the key may be used on any https page, and you are asked each time." => {
            "사이트를 지정하지 않으면 모든 https 페이지에서 쓸 수 있고, 매번 먼저 묻습니다."
        }
        "Delete this key and its values?" => "이 키와 값을 삭제할까요?",
        // What the Memory Vault's writer changed after a task, in the chat.
        "Remembered" => "기억함",
        "Memory updated" => "메모리 수정됨",
        "Forgotten" => "잊음",
        "Taken back" => "되돌림",
        // Sign-in: the switches, the saved sign-ins and their form.
        "Fill saved sign-ins" => "저장된 로그인 정보 입력",
        "Use Autofill from a site's page menu to fill a saved sign-in." => {
            "사이트의 페이지 메뉴에서 자동 완성을 사용해 저장된 로그인 정보를 입력하세요."
        }
        "Offer to save passwords" => "비밀번호 저장 제안",
        "Offer to save a sign-in an HTTPS page sends, and a strong password for a new one." => {
            "HTTPS 페이지가 전송한 로그인 정보를 저장하도록 제안하고, 새 로그인 정보에는 강력한 비밀번호를 제안합니다."
        }
        "Site" => "사이트",
        "https://example.com" => "https://example.com",
        "Username" => "사용자 이름",
        "Password" => "비밀번호",
        "Verification code setup key (optional; empty removes it)" => {
            "인증 코드 설정 키(선택사항, 비워 두면 삭제됨)"
        }
        "Add a sign-in" => "로그인 정보 추가",
        "Check" => "확인",
        "Sends only the first five characters of each password’s SHA-1 hash to Have I Been Pwned, through the profile’s proxy when it has one." => {
            "각 비밀번호의 SHA-1 해시 중 처음 5자만 Have I Been Pwned에 전송하며, 프로필에 프록시가 있으면 그 프록시를 거칩니다."
        }
        "Check for breached passwords" => "유출된 비밀번호 확인",
        "From a CSV file another browser or password manager exported. Sign-ins already saved are kept." => {
            "다른 브라우저나 비밀번호 관리자가 내보낸 CSV 파일에서 가져옵니다. 이미 저장된 로그인 정보는 유지됩니다."
        }
        "Import passwords" => "비밀번호 가져오기",
        "To a CSV file other browsers import, after Touch ID or your Mac password. The file is not encrypted." => {
            "Touch ID나 Mac 암호로 확인한 뒤 다른 브라우저에서 가져올 수 있는 CSV 파일로 내보냅니다. 파일은 암호화되지 않습니다."
        }
        "Export passwords" => "비밀번호 내보내기",
        "Refresh" => "새로고침",
        "Update the list" => "목록 업데이트",
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store; showing, copying or exporting them asks for Touch ID or your Mac password." => {
            "로그인 정보는 HTTPS 사이트에 연결됩니다. 비밀번호는 시스템의 자격 증명 저장소로 보호되며, 표시하거나 복사하거나 내보낼 때는 Touch ID나 Mac 암호로 확인합니다."
        }
        "Saved sign-ins" => "저장된 로그인 정보",
        // Payment methods.
        "Fill payment methods" => "결제 수단 입력",
        "Choose an entry from Autofill in the page menu." => {
            "페이지 메뉴의 자동 완성에서 항목을 선택하세요."
        }
        "Name on card" => "카드에 표시된 이름",
        "Card number" => "카드 번호",
        "Expiry month" => "만료 월",
        "MM" => "MM",
        "Expiry year" => "만료 연도",
        "YYYY" => "YYYY",
        "Add a card" => "카드 추가",
        "Payment methods" => "결제 수단",
        // Addresses.
        "Fill addresses" => "주소 입력",
        "Name" => "이름",
        "Street and number" => "도로명 및 번호",
        "Organization" => "조직",
        "City" => "도시",
        "State or region" => "주 또는 지역",
        "Postal code" => "우편번호",
        "Two-letter country code" => "두 글자 국가 코드",
        "Phone" => "전화번호",
        "Email" => "이메일",
        "Add an address" => "주소 추가",
        "Addresses" => "주소",
        // Connected apps.
        "Connect Google" => "Google 연결",
        "Choose which permissions to grant. Gmail and Calendar are read-only. Sheets can create and update files used with Sid." => {
            "허용할 권한을 선택하세요. Gmail과 캘린더는 읽기 전용입니다. Google Sheets에서는 Sid로 사용하는 파일을 만들고 수정할 수 있습니다."
        }
        "Google" => "Google",
        "Manage Google access for this profile." => "이 프로필의 Google 액세스 권한을 관리합니다.",
        "Accounts" => "계정",
        "Connect additional tools from Plugins & MCPs." => {
            "플러그인 및 MCP에서 추가 도구를 연결합니다."
        }
        // Plugins & MCPs: the skills and the servers.
        "MCP servers" => "MCP 서버",
        "Built-in ({})" => "기본 제공({})",
        "Import" => "가져오기",
        "Short instructions Sid can use on a run. Enable the ones you want it to consider. The ones that read your signed-in sites with no tab are on until you turn them off." => {
            "Sid가 실행 중에 사용할 수 있는 짧은 지침입니다. Sid가 고려했으면 하는 항목은 사용 설정하세요. 로그인된 사이트를 탭 없이 읽는 스킬은 끄기 전까지 켜져 있습니다."
        }
        "Skills" => "스킬",
        "Server name" => "서버 이름",
        "Server URL" => "서버 URL",
        "https://example.com/mcp" => "https://example.com/mcp",
        "Bearer token" => "Bearer 토큰",
        "Bearer token (optional)" => "Bearer 토큰(선택사항)",
        "Connect" => "연결",
        "Use a Streamable HTTP endpoint." => "Streamable HTTP 엔드포인트를 사용하세요.",
        "Add an HTTP server" => "HTTP 서버 추가",
        "Absolute executable path" => "실행 파일 절대 경로",
        "/path/to/program" => "/path/to/program",
        "Arguments" => "인수",
        "[\"--flag\"]" => "[\"--flag\"]",
        "Launch and connect" => "실행 및 연결",
        "Sid launches the selected program on this computer when you connect and run tools." => {
            "연결하고 도구를 실행할 때 Sid가 이 컴퓨터에서 선택한 프로그램을 실행합니다."
        }
        "Add a local program" => "로컬 프로그램 추가",
        "Discover tools and run a selected tool with JSON arguments." => {
            "도구를 검색하고 선택한 도구를 JSON 인수로 실행합니다."
        }
        "MCPs" => "MCP",
        // Command Line.
        "Install command…" => "명령 설치…",
        "Sid command" => "Sid 명령",
        "Open websites" => "웹사이트 열기",
        "Open Settings" => "설정 열기",
        "Print usage or the installed version" => "사용법 또는 설치된 버전 출력",
        // Lasso.
        "Enable on text selection" => "텍스트 선택 시 사용",
        "Drag over text, then click the blue dot." => {
            "텍스트를 드래그한 다음 파란색 점을 클릭하세요."
        }
        "Option twice" => "Option 두 번",
        "Control twice" => "Control 두 번",
        "Command twice" => "Command 두 번",
        "Shift twice" => "Shift 두 번",
        "Off" => "꺼짐",
        "Hotkey" => "단축키",
        "Press the selected key twice and draw a circle." => {
            "선택한 키를 두 번 누르고 동그라미를 그리세요."
        }
        "Enable on lasso selection" => "올가미 선택 시 사용",
        "Drag over text, or press the hotkey twice and draw a circle, to ask the agent about it or run a shortcut." => {
            "텍스트를 드래그하거나 단축키를 두 번 누르고 동그라미를 그리면 선택한 내용에 대해 에이전트에게 물어보거나 단축 기능을 실행할 수 있습니다."
        }
        "Select and take action" => "선택하고 실행",
        "Restore" => "복원",
        "Restore the default Lasso shortcuts?" => "기본 올가미 단축 기능을 복원할까요?",
        "Puts back Summarize, Translate, Copy code and Search image if you took them out." => {
            "Summarize, Translate, Copy code, Search image 중 삭제한 항목을 다시 추가합니다."
        }
        "Restore the default shortcuts" => "기본 단축 기능 복원",
        "Text selection" => "텍스트 선택",
        "Prompt" => "프롬프트",
        "Copy the answer" => "답변 복사",
        "Use {language} in the prompt to insert your preferred language." => {
            "프롬프트에 {language}를 사용하면 선호하는 언어가 삽입됩니다."
        }
        "Remove shortcut" => "단축 기능 삭제",
        "Edit shortcut" => "단축 기능 수정",
        "Add shortcut" => "단축 기능 추가",
        "Lasso selection" => "올가미 선택",
        "Customize Ask Sid prompts" => "Sid에게 묻기 프롬프트 맞춤설정",
        "Text selection prompt" => "텍스트 선택 프롬프트",
        "What should Sid do?" => "Sid가 무엇을 할까요?",
        "Lasso selection prompt" => "올가미 선택 프롬프트",
        // Diary.
        "What the agent saw, said and did at each step." => {
            "에이전트가 각 단계에서 본 것, 말한 것, 한 일입니다."
        }
        "Steps and screens of each run" => "각 실행의 단계와 화면",
        "No orders yet" => "아직 지시가 없습니다",
        "What you ask the agent appears here, with a summary of each day." => {
            "에이전트에게 지시한 내용이 날짜별 요약과 함께 여기에 표시됩니다."
        }
        "Your orders are kept in regular profiles." => "지시 기록은 일반 프로필에만 남습니다.",
        "{} order" => "지시 {}개",
        "{} orders" => "지시 {}개",
        "Summary" => "요약",
        "Orders came after this summary." => "이 요약 뒤에 들어온 지시가 있습니다.",
        "Not summarized yet" => "아직 요약되지 않음",
        "A day is summarized once it is over, and today when you open the Diary." => {
            "지난 날짜는 하루가 끝나면, 오늘은 활동 기록을 열 때 요약됩니다."
        }
        "Your words, as you gave them" => "내가 한 말 그대로",
        // The names of the theme tints.
        "Sunset" => "노을",
        "Chestnut" => "밤색",
        "Mist" => "안개",
        "Sage" => "세이지",
        "Lilac" => "라일락",
        // Profiles drawn in GPUI: what a profile's row says of it.
        "The agent works in this profile" => "에이전트가 이 프로필에서 작업합니다",
        "This window" => "이 창",
        "Through {}" => "{} 경유",
        _ => return None,
    })
}
