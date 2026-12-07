//! The Developer Tools lines of Sid's diagnostics log (`diagnostics.rs`): method names, counts and
//! the front-end's own errors, for saying why a front-end that opened is blank. Never what a
//! page holds.

pub(crate) fn line(text: &str) {
    crate::diagnostics::line("devtools", text);
}
