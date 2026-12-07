//! What makes a control, a field or a page too serious for a run to touch on its own: a payment, a
//! sign-in, a deletion, a message that goes out. One list of words (English and Korean) serves
//! the scheduled runs, which ask before any such click, and record and replay, which pause on
//! them and never keep what was typed into a secret field.
//!
//! The words are matched on what the page calls a control (its accessible name or its text), on
//! the kind of field and its autocomplete hint, and on the address of the page. They are a net,
//! not a proof: a control the net misses is still asked about by the callers' other rules.

use serde::{Deserialize, Serialize};

/// What a control or a page is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sensitivity {
    /// Pays, orders or buys, or moves money.
    Payment,
    /// Signs in, signs out or makes an account.
    Login,
    /// Deletes, closes or cancels something that stays gone.
    Delete,
    /// Sends, posts, submits or agrees.
    Send,
    /// A password, a key or a security setting.
    Account,
}

impl Sensitivity {
    /// What the person is told it is, in English words the caller translates.
    pub fn words(self) -> &'static str {
        match self {
            Self::Payment => "A payment or an order",
            Self::Login => "Signing in or out",
            Self::Delete => "A deletion",
            Self::Send => "Sending or submitting",
            Self::Account => "A password or an account setting",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Payment => "payment",
            Self::Login => "login",
            Self::Delete => "delete",
            Self::Send => "send",
            Self::Account => "account",
        }
    }
}

/// Words that are whole words (or phrases of whole words) in English text.
const ENGLISH: &[(Sensitivity, &[&str])] = &[
    (
        Sensitivity::Payment,
        &[
            "pay",
            "pay now",
            "payment",
            "payments",
            "checkout",
            "check out",
            "place order",
            "place your order",
            "order now",
            "complete order",
            "complete purchase",
            "confirm order",
            "confirm purchase",
            "submit order",
            "buy",
            "buy now",
            "purchase",
            "donate",
            "donation",
            "subscribe",
            "upgrade",
            "billing",
            "credit card",
            "transfer",
            "send money",
            "wire",
            "top up",
            "recharge",
        ],
    ),
    (
        Sensitivity::Login,
        &[
            "log in",
            "login",
            "sign in",
            "signin",
            "log out",
            "logout",
            "sign out",
            "signout",
            "sign up",
            "signup",
            "register",
            "create account",
            "create an account",
            "forgot password",
            "reset password",
        ],
    ),
    (
        Sensitivity::Delete,
        &[
            "delete",
            "remove account",
            "close account",
            "deactivate",
            "erase",
            "clear all",
            "cancel subscription",
            "cancel order",
            "terminate",
            "permanently",
            "unsubscribe",
        ],
    ),
    (
        Sensitivity::Send,
        &[
            "send",
            "submit",
            "post",
            "publish",
            "reply",
            "tweet",
            "share",
            "apply",
            "apply now",
            "i agree",
            "agree",
            "accept",
            "approve",
            "confirm",
        ],
    ),
    (
        Sensitivity::Account,
        &[
            "change password",
            "update password",
            "new password",
            "api key",
            "access token",
            "two factor",
            "2fa",
            "recovery code",
        ],
    ),
];

/// Korean words, found anywhere in a text (Korean has no spaces to cut at).
const KOREAN: &[(Sensitivity, &[&str])] = &[
    (
        Sensitivity::Payment,
        &[
            "결제",
            "결재",
            "주문",
            "구매",
            "구입",
            "입금",
            "송금",
            "이체",
            "후원",
            "기부",
            "구독",
            "충전",
            "카드 등록",
        ],
    ),
    (
        Sensitivity::Login,
        &[
            "로그인",
            "로그아웃",
            "회원가입",
            "가입하기",
            "비밀번호 찾기",
            "아이디 찾기",
        ],
    ),
    (
        Sensitivity::Delete,
        &["삭제", "탈퇴", "해지", "영구", "지우기", "비우기"],
    ),
    (
        Sensitivity::Send,
        &[
            "전송",
            "보내기",
            "발송",
            "제출",
            "게시",
            "등록",
            "신청",
            "동의",
            "승인",
        ],
    ),
    (
        Sensitivity::Account,
        &[
            "비밀번호 변경",
            "비밀번호 재설정",
            "새 비밀번호",
            "보안 설정",
            "인증키",
            "api 키",
        ],
    ),
];

/// The text as words separated by single spaces, lower case, with marks and symbols turned into
/// spaces and the ends padded, so that `" log in "` finds a whole phrase.
fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push(' ');
    let mut gap = true;
    for character in text.chars() {
        if character.is_alphanumeric() {
            out.extend(character.to_lowercase());
            gap = false;
        } else if !gap {
            out.push(' ');
            gap = true;
        }
    }
    if !gap {
        out.push(' ');
    }
    out
}

/// What a control is about from what the page calls it, when it is a serious kind. The most
/// serious kind wins (a payment before a send).
pub fn of_name(name: &str) -> Option<Sensitivity> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let spaced = spaced(name);
    let lowered = name.to_lowercase();
    [
        Sensitivity::Payment,
        Sensitivity::Delete,
        Sensitivity::Account,
        Sensitivity::Login,
        Sensitivity::Send,
    ]
    .into_iter()
    .find(|kind| {
        let english = ENGLISH
            .iter()
            .find(|(candidate, _)| candidate == kind)
            .is_some_and(|(_, words)| {
                words
                    .iter()
                    .any(|word| spaced.contains(&format!(" {word} ")))
            });
        english
            || KOREAN
                .iter()
                .find(|(candidate, _)| candidate == kind)
                .is_some_and(|(_, words)| words.iter().any(|word| lowered.contains(word)))
    })
}

/// What a page is about from the parts of its address, when it is a serious kind: a checkout, a
/// sign-in, an account deletion.
pub fn of_url(url: &str) -> Option<Sensitivity> {
    let Ok(parsed) = url::Url::parse(url) else {
        return None;
    };
    let mut kinds = Vec::new();
    for segment in parsed
        .path_segments()
        .into_iter()
        .flatten()
        .map(str::to_lowercase)
    {
        let token = segment
            .split(|character: char| !character.is_alphanumeric())
            .collect::<Vec<_>>();
        let has = |word: &str| token.contains(&word);
        if has("checkout") || has("payment") || has("payments") || has("pay") || has("billing") {
            kinds.push(Sensitivity::Payment);
        } else if has("login") || has("signin") || has("logout") || has("signup") || has("register")
        {
            kinds.push(Sensitivity::Login);
        } else if has("delete") || has("deactivate") || has("unsubscribe") {
            kinds.push(Sensitivity::Delete);
        } else if has("password") || has("security") {
            kinds.push(Sensitivity::Account);
        }
    }
    [
        Sensitivity::Payment,
        Sensitivity::Delete,
        Sensitivity::Account,
        Sensitivity::Login,
    ]
    .into_iter()
    .find(|kind| kinds.contains(kind))
}

/// Long words found anywhere in what a field is called.
const SECRET_WORDS: &[&str] = &[
    "password",
    "passwd",
    "passcode",
    "passphrase",
    "card number",
    "cardnumber",
    "card no",
    "security code",
    "verification code",
    "one time",
    "onetime",
    "social security",
    "secret",
    "private key",
    "api key",
    "access token",
    "auth code",
    "authenticator",
    "비밀번호",
    "암호",
    "인증번호",
    "인증 번호",
    "인증코드",
    "인증 코드",
    "카드번호",
    "카드 번호",
    "보안코드",
    "보안 코드",
    "주민",
    "계좌",
    "유효기간",
    "일회용",
];

/// Short words, which count only as whole words (`pin` in "Enter your PIN", not in "spinner").
const SECRET_TOKENS: &[&str] = &[
    "pin", "otp", "cvv", "cvc", "csc", "ssn", "2fa", "mfa", "iban", "pwd", "totp", "token",
];

/// Autocomplete hints that name a secret.
const SECRET_AUTOCOMPLETE: &[&str] = &[
    "current-password",
    "new-password",
    "one-time-code",
    "cc-number",
    "cc-csc",
    "cc-exp",
    "cc-exp-month",
    "cc-exp-year",
    "cc-type",
    "cc-name",
    "cc-given-name",
    "cc-family-name",
];

/// Whether a field holds something that must never be recorded, kept or shown: a password, a card,
/// a one-time code, a PIN. `kind` is the input's type, `autocomplete` its hint, and `labels` what
/// the page calls it (name, id, placeholder, label, accessible name).
pub fn is_secret_field(kind: &str, autocomplete: &str, labels: &[&str]) -> bool {
    if kind.eq_ignore_ascii_case("password") {
        return true;
    }
    if autocomplete
        .to_lowercase()
        .split_whitespace()
        .any(|hint| SECRET_AUTOCOMPLETE.contains(&hint))
    {
        return true;
    }
    labels.iter().any(|label| {
        let spaced = spaced(label);
        let lowered = label.to_lowercase();
        SECRET_WORDS
            .iter()
            .any(|word| lowered.contains(word) || spaced.contains(word))
            || SECRET_TOKENS
                .iter()
                .any(|word| spaced.contains(&format!(" {word} ")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_sorted_by_what_they_do() {
        for (name, kind) in [
            ("Pay now", Sensitivity::Payment),
            ("Place your order", Sensitivity::Payment),
            ("결제하기", Sensitivity::Payment),
            ("주문 완료", Sensitivity::Payment),
            ("Log in", Sensitivity::Login),
            ("Sign out", Sensitivity::Login),
            ("로그인", Sensitivity::Login),
            ("Delete account", Sensitivity::Delete),
            ("회원 탈퇴", Sensitivity::Delete),
            ("Send message", Sensitivity::Send),
            ("Submit", Sensitivity::Send),
            ("전송", Sensitivity::Send),
            ("Change password", Sensitivity::Account),
        ] {
            assert_eq!(of_name(name), Some(kind), "{name}");
        }
    }

    #[test]
    fn a_payment_outranks_a_send_in_one_name() {
        assert_eq!(of_name("Submit order"), Some(Sensitivity::Payment));
        assert_eq!(of_name("Confirm and pay"), Some(Sensitivity::Payment));
    }

    #[test]
    fn ordinary_links_are_not_sensitive() {
        for name in [
            "Weather",
            "Next page",
            "Read more",
            "Posts",
            "Passport photos",
            "Display settings",
            "취소",
            "더 보기",
            "",
        ] {
            assert_eq!(of_name(name), None, "{name}");
        }
    }

    #[test]
    fn words_are_matched_whole_so_a_longer_word_does_not_trip_a_shorter_one() {
        // "post" is a send, "posts" and "postal code" are not.
        assert_eq!(of_name("Post"), Some(Sensitivity::Send));
        assert_eq!(of_name("Posts"), None);
        assert_eq!(of_name("Postal code"), None);
        assert_eq!(of_name("Payment methods"), Some(Sensitivity::Payment));
        assert_eq!(of_name("Payroll"), None);
    }

    #[test]
    fn addresses_name_the_serious_pages() {
        assert_eq!(
            of_url("https://shop.example/cart/checkout?step=2"),
            Some(Sensitivity::Payment)
        );
        assert_eq!(
            of_url("https://example.com/account/login"),
            Some(Sensitivity::Login)
        );
        assert_eq!(
            of_url("https://example.com/settings/delete"),
            Some(Sensitivity::Delete)
        );
        assert_eq!(of_url("https://example.com/news/today"), None);
        assert_eq!(of_url("not an address"), None);
    }

    #[test]
    fn secret_fields_are_found_by_type_hint_and_name() {
        assert!(is_secret_field("password", "", &[]));
        assert!(is_secret_field("text", "one-time-code", &[]));
        assert!(is_secret_field("text", "cc-number", &["Number"]));
        assert!(is_secret_field("text", "", &["Card number"]));
        assert!(is_secret_field("tel", "", &["Enter your PIN"]));
        assert!(is_secret_field("text", "", &["otp"]));
        assert!(is_secret_field("text", "", &["인증번호"]));
        assert!(is_secret_field("text", "", &["카드번호 입력"]));
        assert!(is_secret_field("text", "", &["CVV"]));
        assert!(!is_secret_field("text", "", &["Spinner", "Search"]));
        assert!(!is_secret_field("text", "email", &["Email address"]));
        assert!(!is_secret_field("search", "", &["검색"]));
    }
}
