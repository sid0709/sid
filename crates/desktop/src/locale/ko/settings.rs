//! Korean for the Settings pages and the pages inside them (history, bookmarks, downloads, the
//! system pages), in the words Chrome, Edge and Whale use in their Settings.
//!
//! A text is looked up by its English as the source writes it, exactly, so a changed English
//! sentence has no Korean until its entry here changes with it. The tests
//! `locale::coverage::every_text_has_its_korean` (reads the source) and
//! `pages::settings::korean::korean_settings_pages_have_a_korean_for_every_word` (draws the pages)
//! say which are missing. Names of products and technologies stay as they are, and their entries
//! say so (`"Chromium" => "Chromium"`). `more.rs` holds what drawing the pages once does not reach
//! and the messages of the status line.

mod annotations;
mod automation;
mod browsing;
mod codecs;
mod collections;
mod common;
mod connect;
mod extensions;
mod limits;
mod more;
mod privacy;
mod system;
mod web_apps;
mod you;

/// The Korean for an English text of a Settings page.
pub(super) fn word(english: &str) -> Option<&'static str> {
    common::word(english)
        .or_else(|| connect::word(english))
        .or_else(|| more::word(english))
        .or_else(|| you::word(english))
        .or_else(|| browsing::word(english))
        .or_else(|| privacy::word(english))
        .or_else(|| system::word(english))
        .or_else(|| extensions::word(english))
        .or_else(|| codecs::word(english))
        .or_else(|| extensions::word(english))
        .or_else(|| limits::word(english))
        .or_else(|| collections::word(english))
        .or_else(|| annotations::word(english))
        .or_else(|| web_apps::word(english))
        .or_else(|| automation::word(english))
}

/// Korean words to find a Settings page by, beside the English words of its entry.
pub(super) fn terms(page: &str) -> Option<&'static str> {
    Some(match page {
        "agent" => "에이전트 모델 키 api openrouter 실행 패널 ai 요금제 구독 claude chatgpt codex",
        "profiles" => {
            "프로필 사용자 여러 명 추가 가져오기 크롬 엣지 사파리 북마크 방문 기록 동기화 병합 webdav 내보내기 암호화"
        }
        "memory" => {
            "메모리 보관함 메모 파일 폴더 가져오기 분석 이력서 자기소개서 개인 정보 이름 이메일 전화 주소 비공개"
        }
        "sign-in" => "로그인 비밀번호 저장 계정 강력한 비밀번호 키체인 유출",
        "autofill" => "자동 완성 결제 수단 카드 신용카드 주소 이름 우편번호 전화 이메일 배송 청구",
        "connected-apps" => {
            "연결된 앱 계정 gmail 구글 메일 캘린더 일정 권한 연결 해제 로그인 슬랙 노션 유튜브 드라이브 문서 시트"
        }
        "plugins" => "플러그인 mcp 스킬 서버 도구 가져오기",
        "command-line" => "명령줄 터미널 sid 명령 설치 다른 프로그램 mcp 자동화",
        "lasso" => "올가미 선택 드래그 원 그리기 단축키 요약 번역 코드 복사 이미지 검색",
        "diary" => "활동 기록 일지 에이전트 실행 날짜 실패",
        "appearance" => {
            "모양 테마 색조 다크 모드 라이트 글꼴 크기 확대 축소 탭 사이드바 홈 버튼 도구 모음 북마크바 미리보기"
        }
        "search" => "검색엔진 구글 덕덕고 빙 주소창 사이트 검색 바로가기 키워드 추천 검색어 기본값",
        "defaultBrowser" => "기본 브라우저 링크 열기 기본값으로 설정",
        "onStartup" => "시작 시 시작 페이지 이전 세션 이어서 특정 페이지 종료 경고",
        "start-page" => "시작 페이지 인사 시계 바로가기 새 탭 에이전트 검색창 색상",
        "privacy" => {
            "개인정보 보안 인터넷 사용 기록 삭제 쿠키 캐시 광고 추적기 차단 시크릿 스텔스 화면 캡처 안전 확인 위험한 사이트"
        }
        "content" => {
            "사이트 설정 권한 카메라 마이크 위치 알림 클립보드 자바스크립트 이미지 팝업 pdf 소리 확대 자동 재생"
        }
        "webapps" => "웹 앱 사이트를 앱으로 설치 바로가기 독 시작 메뉴 독립 창 pwa",
        "performance" => {
            "성능 메모리 절약 에너지 절약 비활성 탭 미리 로드 배터리 전원 리소스 제한 네트워크 속도 제한 느린 3g 4g 프로세서 cpu 속도 절전 스크립트 메모리 힙 자바스크립트"
        }
        "downloads" => "다운로드 위치 폴더 저장 위치 묻기 자동으로 열기 일시중지 다시 시작",
        "languages" => "언어 번역 맞춤법 검사 사전 표시 언어 한국어 영어",
        "tor" => "tor 토르 창 비공개 익명 onion 양파 프록시 socks 네트워크 다운로드",
        "gestures" => "마우스 제스처 오른쪽 버튼 드래그 뒤로 앞으로 새 탭 탭 닫기 새로고침 동작",
        "accessibility" => "접근성 캐럿 브라우징 텍스트 커서 자막 쓸어넘기기 동작 줄이기 단축키",
        "system" => "시스템 백그라운드 앱 그래픽 가속 gpu 프록시 네트워크 폴더 로그",
        "reset" => "설정 초기화 기본값 복원",
        "extensions" => "확장 프로그램 부가 기능",
        "help" => "정보 버전 업데이트 확인 릴리스 사용자 에이전트 라이선스",
        "history" => "방문 기록 최근 방문 삭제",
        "bookmarks" => "북마크 즐겨찾기 폴더 북마크바",
        _ => return None,
    })
}

/// The Korean for a message of the status line of Settings that has a name or a path in it.
pub(super) fn message(english: &str) -> Option<String> {
    more::message(english)
        .or_else(|| collections::message(english))
        .or_else(|| annotations::message(english))
        .or_else(|| web_apps::message(english))
}
