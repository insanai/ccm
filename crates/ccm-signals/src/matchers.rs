//! Small byte matchers shared by the API and secret rules.

/// What must follow an API name for it to count as a match.
#[derive(Clone, Copy)]
pub(crate) enum Call {
    /// Optional whitespace, then `(`.
    Paren,
    /// Nothing; the name alone is the signal.
    Bare,
    /// `(`, or whitespace and the start of an argument, as in Ruby `system "ls"`.
    ParenOrArgument,
}

/// An API name to look for, and the rule it reports.
pub(crate) struct Needle {
    /// The literal text, such as `strcpy` or `pickle.loads`.
    pub text: &'static str,
    /// The identifier of the rule to report.
    pub rule: &'static str,
    /// What must follow the text.
    pub call: Call,
    /// Whether the text may end a longer member path, as in `child_process.execSync`.
    pub member_ok: bool,
}

/// Returns a needle that must be called with parentheses.
pub(crate) const fn call(text: &'static str, rule: &'static str) -> Needle {
    Needle {
        text,
        rule,
        call: Call::Paren,
        member_ok: false,
    }
}

/// Returns a needle that matches the name alone.
pub(crate) const fn bare(text: &'static str, rule: &'static str) -> Needle {
    Needle {
        text,
        rule,
        call: Call::Bare,
        member_ok: false,
    }
}

/// Tells whether `byte` can continue an identifier.
pub(crate) fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Returns the first index at or after `from` where `needle` occurs in `hay`.
pub(crate) fn find_from(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from > hay.len() {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|i| i + from)
}

/// Tells whether `needle` occurs anywhere in `hay`.
pub(crate) fn contains(hay: &[u8], needle: &[u8]) -> bool {
    find_from(hay, needle, 0).is_some()
}

/// Iterates over every start index of `needle` in `hay`, left to right.
pub(crate) fn occurrences<'a>(
    hay: &'a [u8],
    needle: &'a [u8],
) -> impl Iterator<Item = usize> + 'a {
    let mut from = 0;
    std::iter::from_fn(move || {
        let at = find_from(hay, needle, from)?;
        from = at + 1;
        Some(at)
    })
}

/// Tells whether a token may start at `at`.
///
/// The previous byte must not continue an identifier or a `$` variable. Unless `member_ok`
/// holds, it must not be `.` or `->` either, so `obj.eval(` is not the global `eval`.
pub(crate) fn starts_token(line: &[u8], at: usize, member_ok: bool) -> bool {
    let Some(&previous) = at.checked_sub(1).and_then(|i| line.get(i)) else {
        return true;
    };
    if is_ident(previous) || previous == b'$' {
        return false;
    }
    let arrow = previous == b'>' && at >= 2 && line.get(at - 2) == Some(&b'-');
    member_ok || (previous != b'.' && !arrow)
}

/// Tells whether a token ends right before `at`.
pub(crate) fn ends_token(line: &[u8], at: usize) -> bool {
    line.get(at).is_none_or(|&byte| !is_ident(byte))
}

/// Returns the first index at or after `at` that is not ASCII whitespace.
pub(crate) fn skip_spaces(line: &[u8], mut at: usize) -> usize {
    while line.get(at).is_some_and(u8::is_ascii_whitespace) {
        at += 1;
    }
    at
}

/// Tells whether `text` occurs in `line` at `at`.
pub(crate) fn starts_with_at(line: &[u8], at: usize, text: &[u8]) -> bool {
    line.get(at..).is_some_and(|rest| rest.starts_with(text))
}

/// Returns the index after `word` when it stands at `at` and ends a token there.
pub(crate) fn word_at(line: &[u8], at: usize, word: &[u8]) -> Option<usize> {
    let end = at + word.len();
    (starts_with_at(line, at, word) && ends_token(line, end)).then_some(end)
}

/// Returns `at`, moved past a leading `/bin/` or `/usr/bin/` directory.
pub(crate) fn skip_bin_directory(line: &[u8], at: usize) -> usize {
    for directory in [&b"/usr/bin/"[..], b"/bin/"] {
        if starts_with_at(line, at, directory) {
            return at + directory.len();
        }
    }
    at
}

/// Counts the bytes from `start` on that satisfy `accept`.
pub(crate) fn run_length(line: &[u8], start: usize, accept: impl Fn(u8) -> bool) -> usize {
    line.get(start..).map_or(0, |rest| {
        rest.iter().take_while(|&&byte| accept(byte)).count()
    })
}

/// Returns the content of the quoted literal that opens at `at`, without its quotes.
///
/// The literal must close on the same line. A backslash escapes the next byte.
pub(crate) fn quoted(line: &[u8], at: usize) -> Option<std::ops::Range<usize>> {
    let quote = *line.get(at)?;
    if !matches!(quote, b'"' | b'\'' | b'`') {
        return None;
    }
    let start = at + 1;
    let mut index = start;
    while let Some(&byte) = line.get(index) {
        if byte == quote {
            return Some(start..index);
        }
        index += if byte == b'\\' { 2 } else { 1 };
    }
    None
}

/// Returns the first string literal argument of a call whose name ends right before `end`.
pub(crate) fn first_string_argument(line: &[u8], end: usize) -> Option<&[u8]> {
    let open = skip_spaces(line, end);
    if line.get(open) != Some(&b'(') {
        return None;
    }
    let range = quoted(line, skip_spaces(line, open + 1))?;
    line.get(range)
}

/// Returns the column of the first place where `needle` matches in `line`.
pub(crate) fn find_needle(line: &[u8], needle: &Needle) -> Option<usize> {
    let text = needle.text.as_bytes();
    let dotted = text.first() == Some(&b'.');
    occurrences(line, text).find(|&at| {
        let end = at + text.len();
        (dotted || starts_token(line, at, needle.member_ok))
            && ends_token(line, end)
            && call_follows(line, end, needle.call)
    })
}

/// Tells whether the bytes from `end` on satisfy `call`.
fn call_follows(line: &[u8], end: usize, call: Call) -> bool {
    let next = skip_spaces(line, end);
    match call {
        Call::Bare => true,
        Call::Paren => line.get(next) == Some(&b'('),
        Call::ParenOrArgument => match line.get(next) {
            Some(b'(') => true,
            Some(&byte) => next > end && starts_argument(byte),
            None => false,
        },
    }
}

/// Tells whether `byte` can start a Ruby argument written without parentheses.
fn starts_argument(byte: u8) -> bool {
    is_ident(byte) || matches!(byte, b'"' | b'\'' | b'`' | b'$' | b'@' | b':' | b'[' | b'%')
}

/// Returns the column of `key` when a setting assigns it `value`.
///
/// The key may close a quote, and `:` or `=` separates it from the value, with optional
/// spaces around. `==` is a comparison and does not count.
pub(crate) fn find_setting(line: &[u8], key: &str, value: &str) -> Option<usize> {
    let key = key.as_bytes();
    occurrences(line, key).find(|&at| {
        if !starts_token(line, at, true) || !ends_token(line, at + key.len()) {
            return false;
        }
        let mut next = at + key.len();
        if matches!(line.get(next), Some(b'"' | b'\'')) {
            next += 1;
        }
        next = skip_spaces(line, next);
        if !matches!(line.get(next), Some(b'=' | b':')) || line.get(next + 1) == Some(&b'=') {
            return false;
        }
        word_at(line, skip_spaces(line, next + 1), value.as_bytes()).is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needles_respect_identifier_boundaries() {
        let needle = call("strcpy", "c-strcpy");
        assert_eq!(find_needle(b"  strcpy (a, b);", &needle), Some(2));
        assert_eq!(find_needle(b"my_strcpy(a, b);", &needle), None);
        assert_eq!(find_needle(b"strcpy_s(a, n, b);", &needle), None);
        assert_eq!(find_needle(b"s.strcpy(a, b);", &needle), None);
        assert_eq!(find_needle(b"p->strcpy(a, b);", &needle), None);
        assert_eq!(find_needle(b"std::strcpy(a, b);", &needle), Some(5));
        assert_eq!(find_needle(b"strcpy", &needle), None);
    }

    #[test]
    fn ruby_calls_may_omit_parentheses() {
        let needle = Needle {
            text: "system",
            rule: "rb-system",
            call: Call::ParenOrArgument,
            member_ok: false,
        };
        assert_eq!(find_needle(b"system \"ls\"", &needle), Some(0));
        assert_eq!(find_needle(b"system(cmd)", &needle), Some(0));
        assert_eq!(find_needle(b"system", &needle), None);
        assert_eq!(find_needle(b"system == x", &needle), None);
    }

    #[test]
    fn settings_reject_comparisons() {
        assert_eq!(
            find_setting(b"run(cmd, shell=True)", "shell", "True"),
            Some(9)
        );
        assert_eq!(find_setting(b"if shell == True:", "shell", "True"), None);
        assert_eq!(find_setting(b"shell=Truely", "shell", "True"), None);
        assert_eq!(
            find_setting(b"{'verify': False}", "verify", "False"),
            Some(2)
        );
    }

    #[test]
    fn quoted_literals_honor_escapes() {
        assert_eq!(quoted(br#""a\"b" x"#, 0), Some(1..5));
        assert_eq!(quoted(b"'open", 0), None);
        assert_eq!(quoted(b"x", 0), None);
        assert_eq!(first_string_argument(b"f ( 'md5')", 1), Some(&b"md5"[..]));
    }
}
