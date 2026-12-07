//! The scripts of the Settings pages in Korean. They are written in English, so for Korean their
//! source is changed before the page is made: each string literal whose text is one the table of
//! `ko::script` knows gets the Korean in its place, between the same quotes. Nothing else of a
//! script changes, so what a script compares or sends is never touched.

/// `source` with the content of each of its string literals that is a key of `words` replaced by
/// the value of the key.
pub(super) fn translate(source: &str, words: &[(&str, &str)]) -> String {
    let mut scanner = Scanner {
        chars: source.chars().collect(),
        spans: Vec::new(),
    };
    scanner.code(0, false);
    let mut edits: Vec<(usize, usize, &str)> = scanner
        .spans
        .iter()
        .filter_map(|&(start, end)| {
            let content: String = scanner.chars[start..end].iter().collect();
            words
                .iter()
                .find(|(english, _)| *english == content)
                .map(|(_, korean)| (start, end, *korean))
        })
        .collect();
    edits.sort_by_key(|&(start, end, _)| (start, std::cmp::Reverse(end)));
    let mut out = String::with_capacity(source.len());
    let mut copied = 0;
    for (start, end, korean) in edits {
        // A literal inside a template literal that was replaced is gone with it.
        if start < copied {
            continue;
        }
        out.extend(&scanner.chars[copied..start]);
        out.push_str(korean);
        copied = end;
    }
    out.extend(&scanner.chars[copied..]);
    out
}

struct Scanner {
    chars: Vec<char>,
    /// The content of each string literal: where it starts and ends in `chars`.
    spans: Vec<(usize, usize)>,
}

impl Scanner {
    fn at(&self, at: usize) -> Option<char> {
        self.chars.get(at).copied()
    }

    /// Reads code from `at` (inside a `${` of a template literal when `inside`, to its `}`),
    /// and gives where it stopped.
    fn code(&mut self, mut at: usize, inside: bool) -> usize {
        let mut depth = 0;
        while at < self.chars.len() {
            let c = self.chars[at];
            match (c, self.at(at + 1)) {
                ('/', Some('/')) => {
                    while at < self.chars.len() && self.chars[at] != '\n' {
                        at += 1;
                    }
                    continue;
                }
                ('/', Some('*')) => {
                    at += 2;
                    while at < self.chars.len()
                        && !(self.chars[at] == '*' && self.at(at + 1) == Some('/'))
                    {
                        at += 1;
                    }
                    at += 2;
                    continue;
                }
                ('\'' | '"', _) => {
                    at = self.string(at, c);
                    continue;
                }
                ('`', _) => {
                    at = self.template(at);
                    continue;
                }
                ('/', _) if self.regular_expression_may_start(at) => {
                    if let Some(end) = self.regular_expression(at) {
                        at = end;
                        continue;
                    }
                }
                _ => {}
            }
            if inside {
                if c == '{' {
                    depth += 1;
                } else if c == '}' {
                    if depth == 0 {
                        return at + 1;
                    }
                    depth -= 1;
                }
            }
            at += 1;
        }
        at
    }

    fn string(&mut self, start: usize, quote: char) -> usize {
        let mut at = start + 1;
        while at < self.chars.len() && self.chars[at] != quote {
            at += if self.chars[at] == '\\' { 2 } else { 1 };
        }
        self.spans.push((start + 1, at.min(self.chars.len())));
        at + 1
    }

    fn template(&mut self, start: usize) -> usize {
        let mut at = start + 1;
        while at < self.chars.len() && self.chars[at] != '`' {
            if self.chars[at] == '\\' {
                at += 2;
            } else if self.chars[at] == '$' && self.at(at + 1) == Some('{') {
                at = self.code(at + 2, true);
            } else {
                at += 1;
            }
        }
        self.spans.push((start + 1, at.min(self.chars.len())));
        at + 1
    }

    /// Whether a `/` at `at` begins a regular expression and not a division: it does where a
    /// value can begin.
    fn regular_expression_may_start(&self, at: usize) -> bool {
        let mut before = at;
        while before > 0 && self.chars[before - 1].is_whitespace() {
            before -= 1;
        }
        let Some(last) = before.checked_sub(1).map(|index| self.chars[index]) else {
            return true;
        };
        if "(,=:[!&|?{};".contains(last) {
            return true;
        }
        let mut word_start = before;
        while word_start > 0
            && (self.chars[word_start - 1].is_alphanumeric()
                || matches!(self.chars[word_start - 1], '_' | '$'))
        {
            word_start -= 1;
        }
        let word: String = self.chars[word_start..before].iter().collect();
        matches!(word.as_str(), "return" | "typeof" | "case")
    }

    /// Where the regular expression that starts at `start` ends, if it is one.
    fn regular_expression(&self, start: usize) -> Option<usize> {
        let mut at = start + 1;
        let mut in_class = false;
        while at < self.chars.len() {
            match self.chars[at] {
                '\\' => at += 1,
                '[' => in_class = true,
                ']' => in_class = false,
                '/' if !in_class => {
                    at += 1;
                    while self.at(at).is_some_and(char::is_alphabetic) {
                        at += 1;
                    }
                    return Some(at);
                }
                '\n' => return None,
                _ => {}
            }
            at += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::translate;

    const WORDS: &[(&str, &str)] = &[
        ("Remove", "삭제"),
        ("Remove the ${title} key", "${title} 키 삭제"),
        ("Checking…", "확인 중…"),
    ];

    #[test]
    fn only_the_content_of_a_string_literal_that_is_a_known_text_changes() {
        let source = r#"
            const a = 'Remove'; // 'Remove' in a comment stays
            const b = "Remove all";
            const c = `Remove the ${title} key`;
            const d = op === 'Remove' ? `${count ? 'Checking…' : 'Remove'}` : x;
            const e = /['"]Remove['"]/.test(y) && z / 2;
            label.textContent = "Checking…";
        "#;
        let translated = translate(source, WORDS);
        assert!(translated.contains("const a = '삭제'; // 'Remove' in a comment stays"));
        assert!(translated.contains(r#"const b = "Remove all";"#));
        assert!(translated.contains("const c = `${title} 키 삭제`;"));
        assert!(translated.contains("op === '삭제' ? `${count ? '확인 중…' : '삭제'}`"));
        assert!(translated.contains(r#"/['"]Remove['"]/.test(y) && z / 2;"#));
        assert!(translated.contains(r#"label.textContent = "확인 중…";"#));
    }

    #[test]
    fn a_script_with_no_known_text_is_as_it_was() {
        let source = "const x = 'a'; let y = `b${x}c`; // done\n";
        assert_eq!(translate(source, WORDS), source);
    }

    #[test]
    fn every_text_of_the_table_is_found_in_a_script_and_changes_it() {
        let vault = format!(
            "(() => {{\n{}{}{}{}{}}})();\n",
            include_str!("../pages/settings/vault/setup.js"),
            include_str!("../pages/settings/vault/rows.js"),
            include_str!("../pages/settings/vault/menus.js"),
            include_str!("../pages/settings/vault/dialogs.js"),
            include_str!("../pages/settings/vault.js"),
        );
        let scripts = [
            include_str!("../pages/settings.js"),
            include_str!("../pages/settings/agent.js"),
            include_str!("../pages/settings/find.js"),
            include_str!("../pages/settings/inplace.js"),
            include_str!("../pages/settings/theme.js"),
            include_str!("../pages/settings/diagnostics/dino.js"),
            include_str!("../pages/settings/diagnostics/graphics.js"),
            include_str!("../window/context_page/read_aloud.js"),
            vault.as_str(),
        ];
        for (english, korean) in crate::locale::ko::script_words() {
            let found = scripts
                .iter()
                .any(|source| translate(source, &[(english, korean)]) != *source);
            assert!(found, "no script has {english:?} as the text of a string");
        }
    }
}
