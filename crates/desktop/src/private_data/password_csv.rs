//! Saved sign-ins as the CSV file browsers and password managers exchange. Sid writes Chrome's
//! columns (name, url, username, password, note) and reads the exports of Chrome, Edge, Brave,
//! Firefox, Safari, Bitwarden and 1Password by their header names.

use std::collections::HashSet;

use super::{Login, secure_origin};

/// The longest password Sid keeps, as for one typed into the settings page.
const LONGEST_PASSWORD: usize = 2048;
const LONGEST_NAME: usize = 400;

/// Sign-ins as a CSV file. Anyone who opens it can read the passwords.
pub(crate) fn write(logins: &[Login]) -> String {
    let mut text = String::from("name,url,username,password,note\n");
    for login in logins {
        let name = url::Url::parse(&login.origin)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default();
        let fields = [
            name.as_str(),
            login.origin.as_str(),
            login.username.as_str(),
            login.password.as_str(),
            "",
        ];
        let line: Vec<String> = fields.into_iter().map(quote).collect();
        text.push_str(&line.join(","));
        text.push('\n');
    }
    text
}

fn quote(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) || value.trim() != value {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

/// What importing a file would add.
#[derive(Default)]
pub(crate) struct Import {
    pub logins: Vec<Login>,
    /// Rows already saved for the same site and username.
    pub already_saved: usize,
    /// Rows with no HTTPS site or no password, or too long.
    pub skipped: usize,
}

/// The sign-ins of an exported CSV file, leaving out those `saved` has for the same site and
/// username. Sign-ins belong to HTTPS sites, so rows for plain HTTP or other addresses are
/// skipped.
pub(crate) fn read(text: &str, saved: &[(String, String)]) -> Result<Import, String> {
    let rows = parse(text.trim_start_matches('\u{feff}'));
    let Some((header, rows)) = rows.split_first() else {
        return Err("The file is empty.".into());
    };
    let column = |names: &[&str]| {
        header
            .iter()
            .position(|title| names.contains(&title.trim().to_ascii_lowercase().as_str()))
    };
    let (Some(url), Some(username), Some(password)) = (
        column(&["url", "login_uri", "website", "web site", "login url"]),
        column(&["username", "login_username", "user name", "login name"]),
        column(&["password", "login_password"]),
    ) else {
        return Err("The file has no url, username and password columns: export the passwords from the other browser as CSV.".into());
    };
    // Safari's and Bitwarden's exports carry verification-code keys.
    let code = column(&["otpauth", "login_totp", "totp"]);
    let mut known: HashSet<(String, String)> = saved.iter().cloned().collect();
    let mut import = Import::default();
    for row in rows {
        if row.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        let field = |index: usize| row.get(index).map_or("", String::as_str);
        let origin = secure_origin(field(url).trim());
        let user = field(username).trim();
        let secret = field(password);
        let (Some(origin), false, true, true) = (
            origin,
            secret.is_empty(),
            secret.len() <= LONGEST_PASSWORD,
            user.len() <= LONGEST_NAME && !user.contains('\0'),
        ) else {
            import.skipped += 1;
            continue;
        };
        if !known.insert((origin.clone(), user.to_owned())) {
            import.already_saved += 1;
            continue;
        }
        let totp = code
            .map(field)
            .map(str::trim)
            .filter(|key| super::totp::Generator::parse(key).is_some())
            .map(str::to_owned);
        import.logins.push(Login {
            origin,
            username: user.to_owned(),
            password: secret.to_owned(),
            totp,
            older_sync_version: false,
        });
    }
    Ok(import)
}

/// Rows of CSV (RFC 4180): quoted fields may hold commas, doubled quotes and line breaks.
fn parse(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                _ => field.push(ch),
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn login(origin: &str, username: &str, password: &str) -> Login {
        Login {
            origin: origin.into(),
            username: username.into(),
            password: password.into(),
            totp: None,
            older_sync_version: false,
        }
    }

    /// Sign-ins as plain tuples: `Login` has no `Debug`, so a password never reaches a log.
    fn plain(logins: &[Login]) -> Vec<(String, String, String)> {
        logins
            .iter()
            .map(|login| {
                (
                    login.origin.clone(),
                    login.username.clone(),
                    login.password.clone(),
                )
            })
            .collect()
    }

    fn one(origin: &str, username: &str, password: &str) -> Vec<(String, String, String)> {
        vec![(origin.into(), username.into(), password.into())]
    }

    #[test]
    fn quoted_fields_keep_commas_quotes_and_line_breaks() {
        assert_eq!(
            parse("a,\"b,c\",\"say \"\"hi\"\"\"\r\n\"two\nlines\",,end"),
            vec![
                vec!["a".to_owned(), "b,c".into(), "say \"hi\"".into()],
                vec!["two\nlines".to_owned(), String::new(), "end".into()],
            ]
        );
    }

    #[test]
    fn an_export_reads_back_as_it_was() {
        let saved = vec![
            login("https://example.com", "ana", "p,a\"ss word "),
            login("https://mail.example.org", "", "x"),
        ];
        let text = write(&saved);
        assert!(text.starts_with("name,url,username,password,note\nexample.com,https://example.com,ana,\"p,a\"\"ss word \",\n"));
        assert_eq!(plain(&read(&text, &[]).unwrap().logins), plain(&saved));
    }

    #[test]
    fn other_browsers_columns_are_found_by_name() {
        let firefox = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\"\n\"https://a.example\",\"ana\",\"one\",,\"https://a.example\",\"{x}\"\n";
        assert_eq!(
            plain(&read(firefox, &[]).unwrap().logins),
            one("https://a.example", "ana", "one")
        );
        let safari =
            "Title,URL,Username,Password,Notes,OTPAuth\nA,https://a.example/login,ana,two,,\n";
        assert_eq!(
            plain(&read(safari, &[]).unwrap().logins),
            one("https://a.example", "ana", "two")
        );
        let bitwarden = "\u{feff}folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n,,login,A,,,0,https://a.example,ana,three,\n";
        assert_eq!(
            plain(&read(bitwarden, &[]).unwrap().logins),
            one("https://a.example", "ana", "three")
        );
        assert!(read("name,notes\nA,B\n", &[]).is_err());
    }

    #[test]
    fn verification_code_keys_come_along() {
        let safari = "Title,URL,Username,Password,Notes,OTPAuth\nA,https://a.example,ana,pw,,otpauth://totp/A:ana?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\nB,https://b.example,bo,pw,,not a key\n";
        let import = read(safari, &[]).unwrap();
        assert!(
            import.logins[0]
                .totp
                .as_deref()
                .is_some_and(|key| key.starts_with("otpauth://"))
        );
        assert!(import.logins[1].totp.is_none());
    }

    #[test]
    fn saved_insecure_and_empty_rows_are_left_out() {
        let text = "url,username,password\nhttps://a.example,ana,new\nhttps://a.example,ana,again\nhttp://b.example,bo,pw\nhttps://c.example,cy,\nhttps://d.example,di,pw\n\n";
        let import = read(text, &[("https://d.example".into(), "di".into())]).unwrap();
        assert_eq!(
            plain(&import.logins),
            one("https://a.example", "ana", "new")
        );
        assert_eq!(import.already_saved, 2);
        assert_eq!(import.skipped, 2);
    }
}
