pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Email aliases" => "이메일 별칭",
        "Email alias server" => "이메일 별칭 서버",
        "Mail is forwarded through the Sid alias server. The server can see messages while forwarding them." => {
            "메일은 Sid 별칭 서버를 거쳐 전달됩니다. 서버는 전달 중에 메시지를 볼 수 있습니다."
        }
        "Set up an email alias server and sign in first." => {
            "이메일 별칭 서버를 설정하고 먼저 로그인하세요."
        }
        "Sign in to use email aliases." => "이메일 별칭을 사용하려면 로그인하세요.",
        "Enter an HTTPS email alias server address." => "HTTPS 이메일 별칭 서버 주소를 입력하세요.",
        "Updating email aliases…" => "이메일 별칭 업데이트 중…",
        "Forwarding address" => "전달받을 주소",
        "No forwarding address is verified." => "인증된 전달 주소가 없습니다.",
        "Forwarding to {}" => "{} 주소로 전달",
        "Verify address" => "주소 인증",
        "Verification pending" => "인증 대기 중",
        "Check your email at {}" => "{}의 이메일을 확인하세요",
        "Resend verification" => "인증 메일 다시 보내기",
        "{} of {} aliases used" => "별칭 {}개 사용 중 (총 {}개)",
        "Alias label" => "별칭 이름",
        "Optional label" => "별칭 이름(선택사항)",
        "Create alias" => "별칭 만들기",
        "Create a new email alias" => "새 이메일 별칭 만들기",
        "Create a new email alias for {}" => "{}의 새 이메일 별칭 만들기",
        "{} · Created {} · Forwarded {}" => "{} · 생성일 {} · 전달 {}건",
        "Turn off" => "끄기",
        "Turn on" => "켜기",
        "Delete this email alias?" => "이메일 별칭을 삭제하시겠습니까?",
        "Email alias copied." => "이메일 별칭을 복사했습니다.",
        "Fill an email address?" => "이메일 주소를 자동 입력하시겠습니까?",
        "Focus an email field to use an alias." => "별칭을 사용하려면 이메일 입력란을 선택하세요.",
        "The email field changed. Your new alias is in Settings." => {
            "이메일 입력란이 변경되었습니다. 새 별칭은 설정에서 확인할 수 있습니다."
        }
        "Use a label with at most 64 characters and no line breaks." => {
            "줄바꿈 없이 64자 이하의 별칭 이름을 입력하세요."
        }
        "That forwarding address could not be used." => "이 주소를 전달 주소로 사용할 수 없습니다.",
        "You have reached the email alias limit." => "만들 수 있는 이메일 별칭 수에 도달했습니다.",
        "That email alias is no longer available." => "이메일 별칭을 더 이상 사용할 수 없습니다.",
        "No email address is waiting for verification." => "인증 대기 중인 이메일 주소가 없습니다.",
        "Could not send verification mail. Try again later." => {
            "인증 메일을 보낼 수 없습니다. 나중에 다시 시도하세요."
        }
        "Too many email alias requests. Try again later." => {
            "이메일 별칭 요청이 너무 많습니다. 나중에 다시 시도하세요."
        }
        "Could not reach the email alias service." => "이메일 별칭 서비스에 연결할 수 없습니다.",
        "The email alias service did not accept the request." => {
            "이메일 별칭 서비스가 요청을 처리하지 못했습니다."
        }
        "https://" => "https://",
        "name@example.com" => "name@example.com",
        _ => return None,
    })
}
