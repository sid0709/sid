//! Settings > Connected Apps: the apps Sid's agent uses with the browser's own sign-ins, and the
//! words the harness gives the page (its parts' titles, each app's line).

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Checking your sign-ins…" => "로그인 상태를 확인하는 중…",
        "{} connected" => "{}개 연결됨",
        "Sid's agent uses each app with the sign-in this browser already holds. Sign in once, and it is connected." => {
            "Sid의 에이전트는 이 브라우저에 이미 로그인된 상태로 각 앱을 사용합니다. 한 번 로그인하면 연결됩니다."
        }
        "Search apps" => "앱 검색",
        "No matching apps." => "일치하는 앱이 없습니다.",
        "All" => "전체",
        "Chat and social" => "채팅 및 소셜",
        "Work" => "업무",
        "Design" => "디자인",
        "Not signed in" => "로그인 안 됨",
        "Signed in" => "로그인됨",
        "Add an account" => "계정 추가",
        "Checking…" => "확인 중…",
        "Connected" => "연결됨",
        "Connected · {}" => "연결됨 · {}",
        "Let Sid's agent use {}" => "Sid의 에이전트가 {} 사용",
        "Google API access" => "Google API 액세스",
        "Not connected" => "연결 안 됨",
        "Apps" => "앱",
        "Your servers" => "내 서버",
        "MCP servers you added by their address. A server that asks for a sign-in opens it in a tab." => {
            "주소로 직접 추가한 MCP 서버입니다. 로그인을 요구하는 서버는 탭에서 로그인 화면을 엽니다."
        }
        "The servers you add, and the apps you connect, are in Connected Apps." => {
            "직접 추가한 서버와 연결한 앱은 ‘연결된 앱’에 있습니다."
        }
        // The catalog's lines (`sid_harness::connect::catalog`).
        "Issues, projects and cycles." => "이슈, 프로젝트, 사이클을 다룹니다.",
        "Jira's issues and Confluence's pages." => "Jira 이슈와 Confluence 페이지를 다룹니다.",
        "Your boards, items and updates." => "보드, 아이템, 업데이트를 다룹니다.",
        "The actions of the apps you connected to Zapier." => {
            "Zapier에 연결한 앱의 작업을 실행합니다."
        }
        "Conversations with your customers." => "고객과의 대화를 다룹니다.",
        "Payments, customers and invoices." => "결제, 고객, 인보이스를 다룹니다.",
        "Invoices, orders and transactions." => "인보이스, 주문, 거래를 다룹니다.",
        "Payments, orders and your catalog." => "결제, 주문, 상품 목록을 다룹니다.",
        "Find, make and change designs." => "디자인을 찾고, 만들고, 바꿉니다.",
        "Read your design files." => "디자인 파일을 읽습니다.",
        "Your sites, pages and collections." => "사이트, 페이지, 컬렉션을 다룹니다.",
        "Your Wix sites and what is on them." => "Wix 사이트와 그 내용을 다룹니다.",
        "Errors, issues and releases." => "오류, 이슈, 릴리스를 다룹니다.",
        "Projects, deployments and logs." => "프로젝트, 배포, 로그를 다룹니다.",
        "Sites, deploys and forms." => "사이트, 배포, 폼을 다룹니다.",
        "Projects, databases and functions." => "프로젝트, 데이터베이스, 함수를 다룹니다.",
        // A server's sign-in.
        "Asking the server how to sign in…" => "서버에 로그인 방법을 묻는 중…",
        "Finish the sign-in that is open first." => "열려 있는 로그인을 먼저 끝내세요.",
        "The server's address is not one Sid signs in to." => {
            "Sid가 로그인할 수 있는 서버 주소가 아닙니다."
        }
        "The server asks for a sign-in, but Sid found no description of where it is." => {
            "서버가 로그인을 요구하지만 Sid가 로그인 위치에 대한 설명을 찾지 못했습니다."
        }
        "The server's sign-in registers no new apps: it needs a client registered for Sid by hand, or a key." => {
            "이 서버의 로그인은 새 앱을 등록하지 않습니다. Sid용으로 직접 등록한 클라이언트나 키가 필요합니다."
        }
        "The server's sign-in does not say it protects the code with PKCE (S256), so Sid does not use it." => {
            "이 서버의 로그인은 PKCE(S256)로 코드를 보호한다고 밝히지 않아 Sid가 사용하지 않습니다."
        }
        "The sign-in was declined." => "로그인이 거부되었습니다.",
        "The sign-in timed out." => "로그인 시간이 초과되었습니다.",
        "The sign-in has run out: sign in to the server again." => {
            "로그인이 만료되었습니다. 서버에 다시 로그인하세요."
        }
        "The server issued no access token." => "서버가 액세스 토큰을 발급하지 않았습니다.",
        // What the harness gives the page.
        "Signed in with Sid" => "Sid에서 로그인됨",
        "Search and read your mail." => "메일을 검색하고 읽습니다.",
        "Read your documents." => "문서를 읽습니다.",
        "Read, make and fill in spreadsheets." => "스프레드시트를 읽고, 만들고, 채웁니다.",
        "Look up the people you know." => "아는 사람의 정보를 찾습니다.",
        "Search videos, and read their transcripts and comments." => {
            "동영상을 검색하고 자막과 댓글을 읽습니다."
        }
        "Read and post in your workspaces." => "워크스페이스에서 메시지를 읽고 올립니다.",
        "Read and post on X." => "X에서 글을 읽고 올립니다.",
        "Find, read and write your pages." => "페이지를 찾고, 읽고, 씁니다.",
        "See your events, and fill in new ones for you to save." => {
            "일정을 보고, 새 일정은 채워 두어 직접 저장하게 합니다."
        }
        "Find your files, and read them." => "파일을 찾아서 읽습니다.",
        "Read your presentations." => "프레젠테이션을 읽습니다.",
        _ => return None,
    })
}
