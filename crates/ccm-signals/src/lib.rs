//! Lexical security risk signals in source text.
//!
//! We look for API names, settings and secret shapes that often deserve a reviewer's
//! attention. A finding is a signal, not a proven vulnerability. A finding may be harmless in
//! context, and a real problem may produce no finding at all. The rules are neither complete
//! nor precise; they only tell a reviewer where to look.
//!
//! The scanner works on bytes, one physical line at a time. It does not parse the language. It
//! does not know whether a name sits in a string literal or a trailing comment on a code line,
//! and it does not follow values across lines. The caller tells it which lines are code; API
//! rules apply only to those lines, while secret rules apply to every line.
//!
//! Labels never contain a secret value or any text from a string literal. A label is the
//! matched API name or a fixed short phrase, so findings are safe to print and store.

mod checks;
mod families;
mod matchers;
mod rules;
mod secrets;

pub use rules::rules;

/// How much attention a rule asks for, from least to most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Worth knowing during review, such as an `unsafe` block.
    Info,
    /// A weak practice that is rarely exploitable on its own.
    Low,
    /// A risky API or setting that is often exploitable with untrusted input.
    Medium,
    /// An API that is dangerous in almost any use, or a likely leaked secret.
    High,
}

impl Severity {
    /// Returns the lowercase name: `"info"`, `"low"`, `"medium"` or `"high"`.
    pub fn name(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
        }
    }
}

/// A static description of one signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    /// A stable kebab-case identifier, such as `"c-strcpy"`.
    pub id: &'static str,
    /// One sentence that says what the rule saw.
    pub title: &'static str,
    /// The closest Common Weakness Enumeration number, when one fits.
    pub cwe: Option<u32>,
    /// How much attention the signal asks for.
    pub severity: Severity,
    /// A concrete suggestion for the reviewer.
    pub hint: &'static str,
}

/// One signal at one place in the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The index of the rule in [`rules()`].
    pub rule: usize,
    /// The zero-based physical line.
    pub line: usize,
    /// The zero-based byte column where the match starts.
    pub column: usize,
    /// The matched API name or a fixed short phrase; never a secret or literal text.
    pub label: String,
}

/// Limits that bound the work on untrusted input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The scan stops after this many findings.
    pub max_findings: usize,
    /// Only this many leading bytes of each line are examined.
    pub max_line_bytes: usize,
}

impl Default for Options {
    /// Returns 200 findings and 4096 bytes per line.
    fn default() -> Options {
        Options {
            max_findings: 200,
            max_line_bytes: 4096,
        }
    }
}

/// A match found inside one line, before it becomes a [`Finding`].
pub(crate) struct Hit {
    /// The identifier of the rule that matched.
    pub rule: &'static str,
    /// The byte column of the match.
    pub column: usize,
    /// The fixed label to report.
    pub label: &'static str,
}

/// Scans `text` written in `language` and returns the signals found.
///
/// `language` is a CCM language name such as `"C"`, `"Python"` or `"TypeScript"`; an unknown
/// name gets only the secret rules. `code[i]` tells whether physical line `i` is a code line;
/// a missing entry counts as code. Lines split on `\n`, and a final line without a newline
/// counts. The result is sorted by line, column and rule, holds at most one finding per rule
/// and line, and stops at `options.max_findings`. Any bytes are accepted; the scan never fails.
pub fn scan(text: &[u8], language: &str, code: &[bool], options: &Options) -> Vec<Finding> {
    let family = families::family_of(language);
    let mut findings = Vec::new();
    let mut hits = Vec::new();
    let mut lower = Vec::new();
    for (number, raw) in text.split(|&byte| byte == b'\n').enumerate() {
        if findings.len() >= options.max_findings {
            break;
        }
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let line = &raw[..raw.len().min(options.max_line_bytes)];
        lower.clear();
        lower.extend(line.iter().map(u8::to_ascii_lowercase));
        hits.clear();
        secrets::scan_line(line, &lower, &mut hits);
        if code.get(number).copied().unwrap_or(true) {
            families::scan_line(family, line, &lower, &mut hits);
        }
        append_line(&hits, number, options.max_findings, &mut findings);
    }
    findings
}

/// Adds the hits of one line to `findings` in (column, rule) order, one per rule.
fn append_line(hits: &[Hit], line: usize, limit: usize, findings: &mut Vec<Finding>) {
    let mut ordered: Vec<(usize, usize, &'static str)> = hits
        .iter()
        .filter_map(|hit| Some((hit.column, rules::index_of(hit.rule)?, hit.label)))
        .collect();
    ordered.sort_unstable();
    let mut seen: Vec<usize> = Vec::new();
    for (column, rule, label) in ordered {
        if findings.len() >= limit {
            return;
        }
        if seen.contains(&rule) {
            continue;
        }
        seen.push(rule);
        findings.push(Finding {
            rule,
            line,
            column,
            label: label.to_string(),
        });
    }
}
