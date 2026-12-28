//! A tolerant parser for the common `.env` dialect (docker compose, python-dotenv,
//! dotenv for Node, godotenv): `KEY=value`, optional `export`, `#` comments,
//! single, double and backtick quotes, multi-line quoted values.

use crate::{Diagnostic, Severity};
use serde::Serialize;

/// How a value was quoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quote {
    None,
    Single,
    Double,
    Backtick,
}

/// One `KEY=value` assignment. The value is kept for programmatic use but is
/// skipped during serialization so reports never leak it.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub key: String,
    #[serde(skip)]
    pub value: String,
    /// Line where the assignment starts (1-based).
    pub line: usize,
    pub quote: Quote,
    pub exported: bool,
}

/// Parser output: entries plus syntax diagnostics.
#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub entries: Vec<Entry>,
    pub diagnostics: Vec<Diagnostic>,
}

fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(c) if c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

/// Parse `.env` text.
pub fn parse(text: &str) -> Parsed {
    let mut out = Parsed::default();
    let text = match text.strip_prefix('\u{feff}') {
        Some(rest) => {
            out.diagnostics.push(Diagnostic::new(
                "byte-order-mark",
                Severity::Warning,
                1,
                "file starts with a UTF-8 byte order mark; some loaders read it as part of the first key",
            ));
            rest
        }
        None => text,
    };
    if !text.is_empty() && !text.ends_with('\n') {
        out.diagnostics.push(Diagnostic::new(
            "missing-final-newline",
            Severity::Info,
            0,
            "file does not end with a newline",
        ));
    }

    let mut lines: Vec<&str> = text.split('\n').collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    let mut crlf_seen = false;
    let lines: Vec<&str> = lines
        .into_iter()
        .enumerate()
        .map(|(i, l)| match l.strip_suffix('\r') {
            Some(s) => {
                if !crlf_seen {
                    crlf_seen = true;
                    out.diagnostics.push(Diagnostic::new(
                        "crlf-line-endings",
                        Severity::Warning,
                        i + 1,
                        "file uses CRLF line endings; values may end with a stray carriage return",
                    ));
                }
                s
            }
            None => l,
        })
        .collect();

    let mut i = 0;
    while i < lines.len() {
        let lineno = i + 1;
        let raw = lines[i];
        i += 1;
        let trimmed = raw.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            if !trimmed.is_empty() && raw.ends_with([' ', '\t']) {
                out.diagnostics.push(trailing(lineno));
            }
            continue;
        }
        let (body, exported) = match trimmed.strip_prefix("export") {
            Some(rest) if rest.starts_with([' ', '\t']) => (rest.trim_start(), true),
            _ => (trimmed, false),
        };
        let Some(eq) = body.find('=') else {
            out.diagnostics.push(Diagnostic::new(
                "invalid-line",
                Severity::Error,
                lineno,
                "expected KEY=VALUE, a comment or a blank line",
            ));
            continue;
        };
        let key_raw = &body[..eq];
        let key = key_raw.trim_end();
        let rest = &body[eq + 1..];
        let mut spaced = key_raw.len() != key.len();
        if rest.starts_with([' ', '\t']) && !rest.trim().is_empty() {
            spaced = true;
        }
        if !valid_key(key) {
            out.diagnostics.push(Diagnostic::new(
                "invalid-key",
                Severity::Error,
                lineno,
                format!(
                    "invalid key {:?}: use letters, digits and '_', not starting with a digit",
                    key
                ),
            ));
            continue;
        }
        if spaced {
            out.diagnostics.push(Diagnostic::new(
                "space-around-equals",
                Severity::Warning,
                lineno,
                format!("whitespace around '=' for {key}; shells and some loaders reject it"),
            ));
        }
        if key.chars().any(|c| c.is_ascii_lowercase()) {
            out.diagnostics.push(Diagnostic::new(
                "lowercase-key",
                Severity::Warning,
                lineno,
                format!("{key} contains lowercase letters; environment variables are conventionally upper case"),
            ));
        }
        let value_src = rest.trim_start();
        let quote = match value_src.chars().next() {
            Some('"') => Quote::Double,
            Some('\'') => Quote::Single,
            Some('`') => Quote::Backtick,
            _ => Quote::None,
        };
        let mut last_line = raw;
        let mut broken = false;
        let value = if quote == Quote::None {
            let v = strip_inline_comment(value_src).trim_end();
            if v.contains([' ', '\t']) {
                out.diagnostics.push(Diagnostic::new(
                    "unquoted-whitespace",
                    Severity::Warning,
                    lineno,
                    format!("value of {key} contains whitespace but is not quoted"),
                ));
            }
            v.to_string()
        } else {
            let qc = value_src.chars().next().unwrap_or('"');
            let mut buf = String::new();
            let mut current = &value_src[1..];
            loop {
                match scan_quoted(current, qc, quote == Quote::Double, &mut buf) {
                    Some(after) => {
                        let after = after.trim_start();
                        if !after.is_empty() && !after.starts_with('#') {
                            out.diagnostics.push(Diagnostic::new(
                                "trailing-characters",
                                Severity::Error,
                                i,
                                format!("unexpected text after the closing quote of {key}"),
                            ));
                        }
                        break Some(buf);
                    }
                    None if i < lines.len() => {
                        buf.push('\n');
                        current = lines[i];
                        last_line = lines[i];
                        i += 1;
                    }
                    None => {
                        out.diagnostics.push(Diagnostic::new(
                            "unterminated-quote",
                            Severity::Error,
                            lineno,
                            format!("the quoted value of {key} is never closed"),
                        ));
                        broken = true;
                        break None;
                    }
                }
            }
            .unwrap_or_default()
        };
        if last_line.ends_with([' ', '\t']) {
            out.diagnostics.push(trailing(i));
        }
        if value.is_empty() && !broken {
            out.diagnostics.push(Diagnostic::new(
                "empty-value",
                Severity::Info,
                lineno,
                format!("{key} has an empty value"),
            ));
        }
        out.entries.push(Entry {
            key: key.to_string(),
            value,
            line: lineno,
            quote,
            exported,
        });
    }
    out
}

fn trailing(line: usize) -> Diagnostic {
    Diagnostic::new(
        "trailing-whitespace",
        Severity::Warning,
        line,
        "line ends with whitespace",
    )
}

/// Unquoted values end at ` #` (a `#` preceded by whitespace).
fn strip_inline_comment(v: &str) -> &str {
    let bytes = v.as_bytes();
    for (idx, b) in bytes.iter().enumerate() {
        if *b == b'#' && (idx == 0 || bytes[idx - 1] == b' ' || bytes[idx - 1] == b'\t') {
            return &v[..idx];
        }
    }
    v
}

/// Scan until the closing quote. Returns the text after it, or `None` when the
/// line ends first (value continues on the next line).
fn scan_quoted<'a>(s: &'a str, q: char, escapes: bool, buf: &mut String) -> Option<&'a str> {
    let mut chars = s.char_indices();
    while let Some((idx, c)) = chars.next() {
        if c == q {
            return Some(&s[idx + c.len_utf8()..]);
        }
        if escapes && c == '\\' {
            match chars.next() {
                Some((_, 'n')) => buf.push('\n'),
                Some((_, 't')) => buf.push('\t'),
                Some((_, 'r')) => buf.push('\r'),
                Some((_, other)) => buf.push(other),
                None => buf.push('\\'),
            }
            continue;
        }
        buf.push(c);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(p: &Parsed) -> Vec<(&'static str, usize)> {
        p.diagnostics.iter().map(|d| (d.code, d.line)).collect()
    }

    #[test]
    fn values_and_quotes() {
        let p = parse("A=plain # comment\nB=\"x\\ny\"\nC='$NOT \\n'\nexport D=`tick`\nE=a#b\n");
        let v: Vec<(&str, &str)> = p
            .entries
            .iter()
            .map(|e| (e.key.as_str(), e.value.as_str()))
            .collect();
        assert_eq!(
            v,
            vec![
                ("A", "plain"),
                ("B", "x\ny"),
                ("C", "$NOT \\n"),
                ("D", "tick"),
                ("E", "a#b")
            ]
        );
        assert!(p.entries[3].exported);
        assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    }

    #[test]
    fn multiline_double_quoted() {
        let p = parse("KEY=\"-----BEGIN-----\nabc\n-----END-----\"\nNEXT=1\n");
        assert_eq!(p.entries.len(), 2);
        assert_eq!(p.entries[0].value, "-----BEGIN-----\nabc\n-----END-----");
        assert_eq!(p.entries[1].line, 4);
    }

    #[test]
    fn syntax_errors() {
        let p = parse("JUSTAKEY\n9LIVES=1\nA-B=1\nX=\"unterminated\n");
        assert_eq!(
            codes(&p),
            vec![
                ("invalid-line", 1),
                ("invalid-key", 2),
                ("invalid-key", 3),
                ("unterminated-quote", 4)
            ]
        );
    }

    #[test]
    fn whitespace_problems() {
        let p = parse("A = 1\nB=two words\nC=1 \n");
        assert_eq!(
            codes(&p),
            vec![
                ("space-around-equals", 1),
                ("unquoted-whitespace", 2),
                ("trailing-whitespace", 3)
            ]
        );
    }

    #[test]
    fn trailing_characters_after_quote() {
        let p = parse("A=\"x\"y\nB=\"x\" # ok\n");
        assert_eq!(codes(&p), vec![("trailing-characters", 1)]);
    }

    #[test]
    fn file_level_checks() {
        let p = parse("\u{feff}A=1\r\nb=2");
        assert_eq!(
            codes(&p),
            vec![
                ("byte-order-mark", 1),
                ("missing-final-newline", 0),
                ("crlf-line-endings", 1),
                ("lowercase-key", 2)
            ]
        );
        assert_eq!(p.entries[0].value, "1");
    }

    #[test]
    fn empty_value_is_info() {
        let p = parse("A=\nB=\"\"\n");
        assert!(p
            .diagnostics
            .iter()
            .all(|d| d.code == "empty-value" && d.severity == Severity::Info));
        assert_eq!(p.diagnostics.len(), 2);
    }
}
