pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "IP protection" => "IP 보호",
        "The relay hides your IP address from sites. Its operator can see your IP address and your destination." => {
            "릴레이는 사이트에 내 IP 주소를 숨깁니다. 릴레이 운영자는 내 IP 주소와 접속 대상을 볼 수 있습니다."
        }
        "Protection mode" => "보호 모드",
        "Trackers only" => "추적기만",
        "All browsing traffic" => "모든 브라우징 트래픽",
        "All browsing traffic is blocked if the relay is unavailable." => {
            "릴레이를 사용할 수 없으면 모든 브라우징 트래픽을 차단합니다."
        }
        "Profile proxy is active" => "프로필 프록시 사용 중",
        "Turn off the profile proxy before using IP protection." => {
            "IP 보호를 사용하려면 먼저 프로필 프록시를 끄세요."
        }
        "Turn off IP protection before using a profile proxy." => {
            "프로필 프록시를 사용하려면 먼저 IP 보호를 끄세요."
        }
        "Sign in to turn on IP protection." => "IP 보호를 켜려면 로그인하세요.",
        "Connect directly when the relay is unavailable" => "릴레이를 사용할 수 없으면 직접 연결",
        "Known trackers can see your IP address when a direct connection is used." => {
            "직접 연결하면 추적기가 내 IP 주소를 볼 수 있습니다."
        }
        "IP protection status" => "IP 보호 상태",
        "Waiting for a connection" => "연결 대기 중",
        "Waiting for a relay token" => "릴레이 토큰 대기 중",
        "Connected to the Sid relay" => "Sid 릴레이에 연결됨",
        "Could not connect to the Sid relay" => "Sid 릴레이에 연결할 수 없음",
        "Direct connection in use" => "직접 연결 사용 중",
        "{} KB relayed" => "{}KB 중계됨",
        "IP protection relay" => "IP 보호 릴레이",
        "Use the HTTPS endpoint of the Sid relay." => "Sid 릴레이의 HTTPS 주소를 사용하세요.",
        "Set up an HTTPS relay before turning on IP protection." => {
            "IP 보호를 켜기 전에 HTTPS 릴레이를 설정하세요."
        }
        "Enter an HTTPS relay address without a path." => {
            "경로가 없는 HTTPS 릴레이 주소를 입력하세요."
        }
        "Could not save IP protection settings." => "IP 보호 설정을 저장할 수 없습니다.",
        _ => return None,
    })
}
