//! Secret rules, which apply to every line of every file.
//!
//! Each rule reports a fixed label. We never copy the matched value, so a finding cannot leak
//! the secret it points at.

use crate::Hit;
use crate::matchers::{is_ident, occurrences, quoted, run_length, skip_spaces, starts_with_at};

/// A secret matcher: it takes a line and its lowercase copy and returns a match column.
type SecretCheck = fn(&[u8], &[u8]) -> Option<usize>;

/// Each secret matcher with its rule and fixed label.
const CHECKS: [(SecretCheck, &str, &str); 5] = [
    (private_key, "secret-private-key", "private key"),
    (aws_key, "secret-aws-key", "AWS access key id"),
    (github_token, "secret-github-token", "GitHub token"),
    (slack_token, "secret-slack-token", "Slack token"),
    (credential, "secret-credential", "hard-coded credential"),
];

/// Runs every secret rule over one line.
///
/// `lower` is `line` in ASCII lowercase, with the same byte offsets.
pub(crate) fn scan_line(line: &[u8], lower: &[u8], hits: &mut Vec<Hit>) {
    for (check, rule, label) in CHECKS {
        if let Some(column) = check(line, lower) {
            hits.push(Hit {
                rule,
                column,
                label,
            });
        }
    }
}

/// Finds a PEM header such as `-----BEGIN RSA PRIVATE KEY-----`.
fn private_key(line: &[u8], _lower: &[u8]) -> Option<usize> {
    let kinds: [&[u8]; 5] = [b"RSA ", b"EC ", b"DSA ", b"OPENSSH ", b"ENCRYPTED "];
    occurrences(line, b"-----BEGIN ").find(|&at| {
        let mut next = at + b"-----BEGIN ".len();
        if let Some(kind) = kinds.iter().find(|kind| starts_with_at(line, next, kind)) {
            next += kind.len();
        }
        starts_with_at(line, next, b"PRIVATE KEY-----")
    })
}

/// Finds `AKIA` or `ASIA` and exactly 16 uppercase letters or digits, as a whole token.
fn aws_key(line: &[u8], _lower: &[u8]) -> Option<usize> {
    let key_byte = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
    [b"AKIA", b"ASIA"]
        .iter()
        .filter_map(|prefix| {
            occurrences(line, *prefix).find(|&at| {
                let body = at + prefix.len();
                separated(line, at)
                    && run_length(line, body, |b| b.is_ascii_alphanumeric()) == 16
                    && run_length(line, body, key_byte) == 16
            })
        })
        .min()
}

/// Finds a GitHub token prefix followed by at least 36 letters or digits.
fn github_token(line: &[u8], _lower: &[u8]) -> Option<usize> {
    let prefixes: [&[u8]; 5] = [b"ghp_", b"gho_", b"ghu_", b"ghs_", b"ghr_"];
    let body = |byte: u8| byte.is_ascii_alphanumeric();
    first_token(line, &prefixes, body, 36)
}

/// Finds a Slack token prefix followed by at least 10 letters, digits or dashes.
fn slack_token(line: &[u8], _lower: &[u8]) -> Option<usize> {
    let prefixes: [&[u8]; 5] = [b"xoxb-", b"xoxa-", b"xoxp-", b"xoxr-", b"xoxs-"];
    let body = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    first_token(line, &prefixes, body, 10)
}

/// Returns the first column where a prefix starts a token whose body has `minimum` bytes.
fn first_token(
    line: &[u8],
    prefixes: &[&[u8]],
    body: impl Fn(u8) -> bool + Copy,
    minimum: usize,
) -> Option<usize> {
    prefixes
        .iter()
        .filter_map(|prefix| {
            occurrences(line, prefix).find(|&at| {
                separated(line, at) && run_length(line, at + prefix.len(), body) >= minimum
            })
        })
        .min()
}

/// Tells whether the byte before `at` cannot continue an identifier.
fn separated(line: &[u8], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|i| line.get(i))
        .is_none_or(|&byte| !is_ident(byte))
}

/// Parts of a name that suggest it holds a credential, in lowercase.
const CREDENTIAL_NAMES: [&[u8]; 7] = [
    b"password",
    b"passwd",
    b"secret",
    b"api_key",
    b"apikey",
    b"access_token",
    b"auth_token",
];

/// Values that are obviously placeholders, in lowercase.
const PLACEHOLDERS: [&[u8]; 9] = [
    b"${",
    b"{{",
    b"<",
    b"xxx",
    b"changeme",
    b"example",
    b"dummy",
    b"placeholder",
    b"your_",
];

/// Finds a credential-like name assigned a quoted literal of at least 8 bytes.
fn credential(line: &[u8], lower: &[u8]) -> Option<usize> {
    CREDENTIAL_NAMES
        .iter()
        .flat_map(|name| occurrences(lower, name))
        .filter_map(|at| credential_at(line, lower, at))
        .min()
}

/// Checks one occurrence of a credential name at `at`; returns where its identifier starts.
fn credential_at(line: &[u8], lower: &[u8], at: usize) -> Option<usize> {
    let before = line.get(..at)?;
    let start = at
        - before
            .iter()
            .rev()
            .take_while(|&&byte| is_ident(byte))
            .count();
    let mut next = at + run_length(line, at, is_ident);
    if matches!(line.get(next), Some(b'"' | b'\'')) {
        next += 1;
    }
    next = separator_end(line, skip_spaces(line, next))?;
    let value = quoted(line, skip_spaces(line, next))?;
    let content = lower.get(value)?;
    (content.len() >= 8 && !is_placeholder(content)).then_some(start)
}

/// Returns the index after an assignment separator: `=`, `:`, `:=` or `=>`, but not `==`.
fn separator_end(line: &[u8], at: usize) -> Option<usize> {
    match (line.get(at), line.get(at + 1)) {
        (Some(b'='), Some(b'=')) => None,
        (Some(b'='), Some(b'>')) | (Some(b':'), Some(b'=')) => Some(at + 2),
        (Some(b'=' | b':'), _) => Some(at + 1),
        _ => None,
    }
}

/// Tells whether a lowercase value is an obvious placeholder.
fn is_placeholder(content: &[u8]) -> bool {
    let repeated = content.iter().all(|&byte| Some(&byte) == content.first());
    repeated
        || PLACEHOLDERS
            .iter()
            .any(|mark| content.windows(mark.len()).any(|w| w == *mark))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lower(line: &[u8]) -> Vec<u8> {
        line.to_ascii_lowercase()
    }

    #[test]
    fn aws_keys_need_exactly_sixteen_characters() {
        let key = concat!("id = AKIA", "Q3XZ7RT2LMNB4KWP");
        assert_eq!(aws_key(key.as_bytes(), &[]), Some(5));
        let long = concat!("AKIA", "Q3XZ7RT2LMNB4KWPZ");
        assert_eq!(aws_key(long.as_bytes(), &[]), None);
        let glued = concat!("XAKIA", "Q3XZ7RT2LMNB4KWP");
        assert_eq!(aws_key(glued.as_bytes(), &[]), None);
        let lowercase = concat!("AKIA", "q3xz7rt2lmnb4kwp");
        assert_eq!(aws_key(lowercase.as_bytes(), &[]), None);
    }

    #[test]
    fn private_key_headers_accept_known_kinds() {
        let header = concat!("-----BEGIN OPENSSH ", "PRIVATE KEY-----");
        assert_eq!(private_key(header.as_bytes(), &[]), Some(0));
        let public = "-----BEGIN PUBLIC KEY-----";
        assert_eq!(private_key(public.as_bytes(), &[]), None);
    }

    #[test]
    fn credentials_skip_placeholders_and_comparisons() {
        let cases: [(&str, Option<usize>); 8] = [
            ("db_password = \"k9#Lq2vR!x\"", Some(0)),
            ("\"apiKey\": \"Zr8mQ2pLw7Tn\"", Some(1)),
            ("password = \"short\"", None),
            ("password = \"${DB_PASSWORD}\"", None),
            ("password = \"changeme123\"", None),
            ("password = \"aaaaaaaaaa\"", None),
            ("if password == \"k9#Lq2vR!x\":", None),
            ("password = os.environ[\"PASSWORD_VALUE\"]", None),
        ];
        for (line, expected) in cases {
            let line = line.as_bytes();
            assert_eq!(credential(line, &lower(line)), expected, "{line:?}");
        }
    }

    #[test]
    fn tokens_need_their_minimum_length() {
        let github = format!("token: ghp_{}", "a1".repeat(18));
        assert_eq!(github_token(github.as_bytes(), &[]), Some(7));
        assert_eq!(github_token(b"ghp_short", &[]), None);
        let slack = concat!("xoxb-", "1234-abcdEF");
        assert_eq!(slack_token(slack.as_bytes(), &[]), Some(0));
        assert_eq!(slack_token(b"xoxb-123", &[]), None);
    }
}
