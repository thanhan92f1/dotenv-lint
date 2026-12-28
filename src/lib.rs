//! Lint `.env` files without ever revealing their values.
//!
//! ```
//! use dotenv_lint::{lint, Severity};
//!
//! let report = lint("API_URL=https://example.com\nAPI_URL=x\n", None);
//! assert_eq!(report.entries.len(), 2);
//! assert!(report.diagnostics.iter().any(|d| d.code == "duplicate-key"));
//! assert_eq!(report.max_severity(), Some(Severity::Warning));
//! ```

mod parser;

pub use parser::{parse, Entry, Parsed, Quote};

use serde::Serialize;
use std::collections::BTreeMap;

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        })
    }
}

/// One finding. `line` is 1-based; 0 means the whole file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub line: usize,
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn new(
        code: &'static str,
        severity: Severity,
        line: usize,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            severity,
            line,
            message: message.into(),
        }
    }
}

/// Every diagnostic code this crate can emit, with its severity and a short description.
pub const CODES: &[(&str, Severity, &str)] = &[
    (
        "invalid-line",
        Severity::Error,
        "line is not a comment and has no '='",
    ),
    (
        "invalid-key",
        Severity::Error,
        "key is not [A-Za-z_][A-Za-z0-9_]*",
    ),
    (
        "unterminated-quote",
        Severity::Error,
        "quoted value is never closed",
    ),
    (
        "trailing-characters",
        Severity::Error,
        "text after the closing quote",
    ),
    (
        "missing-key",
        Severity::Error,
        "key from the example file is missing",
    ),
    (
        "duplicate-key",
        Severity::Warning,
        "key is defined more than once",
    ),
    (
        "unquoted-whitespace",
        Severity::Warning,
        "unquoted value contains whitespace",
    ),
    (
        "space-around-equals",
        Severity::Warning,
        "whitespace around '='",
    ),
    (
        "trailing-whitespace",
        Severity::Warning,
        "line ends with spaces or tabs",
    ),
    (
        "lowercase-key",
        Severity::Warning,
        "key contains lowercase letters",
    ),
    (
        "extra-key",
        Severity::Warning,
        "key is not present in the example file",
    ),
    (
        "byte-order-mark",
        Severity::Warning,
        "file starts with a UTF-8 BOM",
    ),
    (
        "crlf-line-endings",
        Severity::Warning,
        "file uses CRLF line endings",
    ),
    ("empty-value", Severity::Info, "key has an empty value"),
    (
        "missing-final-newline",
        Severity::Info,
        "file does not end with a newline",
    ),
];

/// Result of linting one file.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub entries: Vec<Entry>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Report {
    /// Highest severity among the diagnostics, if any.
    pub fn max_severity(&self) -> Option<Severity> {
        self.diagnostics.iter().map(|d| d.severity).max()
    }

    /// Number of diagnostics with the given severity.
    pub fn count(&self, severity: Severity) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    }
}

/// Lint `text`; when `example` is given, also compare the key sets.
pub fn lint(text: &str, example: Option<&str>) -> Report {
    let parsed = parse(text);
    let mut diagnostics = parsed.diagnostics;

    let mut first: BTreeMap<&str, usize> = BTreeMap::new();
    for e in &parsed.entries {
        if let Some(prev) = first.get(e.key.as_str()) {
            diagnostics.push(Diagnostic::new(
                "duplicate-key",
                Severity::Warning,
                e.line,
                format!(
                    "{} is already defined on line {prev}; loaders disagree on which one wins",
                    e.key
                ),
            ));
        } else {
            first.insert(&e.key, e.line);
        }
    }

    if let Some(example) = example {
        let ex = parse(example);
        let mut ex_keys: BTreeMap<&str, usize> = BTreeMap::new();
        for e in &ex.entries {
            ex_keys.entry(&e.key).or_insert(e.line);
        }
        for (key, line) in &ex_keys {
            if !first.contains_key(key) {
                diagnostics.push(Diagnostic::new(
                    "missing-key",
                    Severity::Error,
                    0,
                    format!("{key} is defined in the example file (line {line}) but missing here"),
                ));
            }
        }
        for (key, line) in &first {
            if !ex_keys.contains_key(key) {
                diagnostics.push(Diagnostic::new(
                    "extra-key",
                    Severity::Warning,
                    *line,
                    format!("{key} is not defined in the example file"),
                ));
            }
        }
    }

    diagnostics.sort_by(|a, b| a.line.cmp(&b.line).then(a.code.cmp(b.code)));
    Report {
        entries: parsed.entries,
        diagnostics,
    }
}

/// Mask a value for display: never shows any character of it.
pub fn mask(value: &str) -> String {
    let n = value.chars().count();
    if n == 0 {
        "(empty)".to_string()
    } else {
        format!("****** ({n} chars)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(r: &Report) -> Vec<&'static str> {
        r.diagnostics.iter().map(|d| d.code).collect()
    }

    #[test]
    fn clean_file_has_no_findings() {
        let r = lint("# comment\nA=1\nexport B=\"two words\"\nC='x y'\n", None);
        assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
        assert_eq!(r.entries.len(), 3);
    }

    #[test]
    fn duplicates_reported_on_later_line() {
        let r = lint("A=1\nB=2\nA=3\n", None);
        let d = &r.diagnostics[0];
        assert_eq!((d.code, d.line), ("duplicate-key", 3));
        assert!(d.message.contains("line 1"));
    }

    #[test]
    fn example_drift() {
        let r = lint("A=1\nEXTRA=2\n", Some("A=\nNEEDED=\n"));
        assert_eq!(codes(&r), vec!["missing-key", "extra-key"]);
        assert_eq!(r.max_severity(), Some(Severity::Error));
    }

    #[test]
    fn messages_never_contain_values() {
        let secret = "s3cr3t-value-xyz";
        let text = format!("A={secret} more\nA={secret}\nB = \"{secret}\" tail\n");
        let r = lint(&text, Some("C=1\n"));
        assert!(!r.diagnostics.is_empty());
        for d in &r.diagnostics {
            assert!(!d.message.contains(secret), "{}", d.message);
        }
    }

    #[test]
    fn mask_hides_content() {
        assert_eq!(mask("hunter2"), "****** (7 chars)");
        assert_eq!(mask(""), "(empty)");
    }

    #[test]
    fn every_emitted_code_is_documented() {
        let text = "\u{feff}bad line\n1X=1\nA=\"open\nlower=1\r\nB = x y \nB=\nC='a'b\n";
        let r = lint(text, Some("Z=1"));
        for d in &r.diagnostics {
            let (_, sev, _) = CODES.iter().find(|(c, _, _)| *c == d.code).unwrap();
            assert_eq!(*sev, d.severity, "{}", d.code);
        }
    }
}
