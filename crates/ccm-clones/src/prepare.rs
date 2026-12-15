//! Normalized code lines of one source.
use crate::Source;
use std::ops::Range;

/// The kept code lines of one source, in normalized form, with their physical positions.
pub(crate) struct Prepared {
    /// Every kept line in normalized form, one after another.
    text: String,
    /// The byte range of each kept line in `text`.
    spans: Vec<Range<usize>>,
    /// The zero-based physical line of each kept line.
    physical: Vec<usize>,
    /// Prefix sums of non-whitespace characters, so a window weight costs two lookups.
    chars: Vec<usize>,
    /// For each window start: true when that window is a kept member of an equal-text group.
    pub(crate) kept: Vec<bool>,
}

impl Prepared {
    /// Normalizes the code lines of `source`. The caller has checked the code flags.
    pub(crate) fn new(source: &Source<'_>, min_lines: usize) -> Self {
        let mut prepared = Self {
            text: String::new(),
            spans: Vec::new(),
            physical: Vec::new(),
            chars: vec![0],
            kept: Vec::new(),
        };
        for (index, line) in physical_lines(source.text).enumerate() {
            if source.code.get(index) != Some(&true) {
                continue;
            }
            let start = prepared.text.len();
            normalize_into(line, &mut prepared.text);
            if prepared.text.len() == start {
                continue;
            }
            let weight = prepared.text[start..]
                .chars()
                .filter(|c| !c.is_whitespace())
                .count();
            let total = prepared.chars.last().copied().unwrap_or(0) + weight;
            prepared.chars.push(total);
            prepared.spans.push(start..prepared.text.len());
            prepared.physical.push(index);
        }
        prepared.kept = vec![false; window_count(prepared.len(), min_lines)];
        prepared
    }

    /// Returns the number of kept code lines.
    pub(crate) fn len(&self) -> usize {
        self.spans.len()
    }

    /// Returns kept line `index` in normalized form.
    pub(crate) fn line(&self, index: usize) -> &str {
        &self.text[self.spans[index].clone()]
    }

    /// Returns the zero-based physical line of kept line `index`.
    pub(crate) fn physical(&self, index: usize) -> usize {
        self.physical[index]
    }

    /// Returns the non-whitespace characters in `len` kept lines from `start`.
    pub(crate) fn weight(&self, start: usize, len: usize) -> usize {
        self.chars[start + len] - self.chars[start]
    }
}

/// Returns the number of windows of `min_lines` lines in `lines` lines.
pub(crate) fn window_count(lines: usize, min_lines: usize) -> usize {
    lines.saturating_sub(min_lines.saturating_sub(1))
}

/// Counts physical lines: we split on `\n`, and a final unterminated line counts.
pub(crate) fn physical_line_count(text: &[u8]) -> usize {
    let newlines = text.iter().filter(|&&byte| byte == b'\n').count();
    newlines + usize::from(text.last().is_some_and(|&byte| byte != b'\n'))
}

/// Yields the physical lines of `text` without their `\n`.
fn physical_lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|&byte| byte == b'\n')
        .take(physical_line_count(text))
}

/// Appends the normalized form of `line` to `out`.
///
/// We decode lossy UTF-8, trim, and collapse each run of ASCII whitespace to one space.
fn normalize_into(line: &[u8], out: &mut String) {
    let decoded = String::from_utf8_lossy(line);
    let mut pending_space = false;
    for c in decoded.trim().chars() {
        if c.is_ascii_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(line: &str) -> String {
        let mut out = String::new();
        normalize_into(line.as_bytes(), &mut out);
        out
    }

    #[test]
    fn counts_physical_lines() {
        assert_eq!(physical_line_count(b""), 0);
        assert_eq!(physical_line_count(b"\n"), 1);
        assert_eq!(physical_line_count(b"a"), 1);
        assert_eq!(physical_line_count(b"a\nb"), 2);
        assert_eq!(physical_line_count(b"a\nb\n"), 2);
        assert_eq!(physical_line_count(b"a\r\n\r\nb"), 3);
    }

    #[test]
    fn normalizes_whitespace() {
        assert_eq!(normalize("  let \t x  =\r"), "let x =");
        assert_eq!(normalize(" \t "), "");
        assert_eq!(normalize("a\u{a0}\u{a0}b"), "a\u{a0}\u{a0}b");
    }

    #[test]
    fn keeps_only_code_lines() {
        let text = b"one\n  \ntwo\nskip\n";
        let source = Source {
            path: "a",
            text,
            code: &[true, true, true, false],
        };
        let prepared = Prepared::new(&source, 1);
        assert_eq!(prepared.len(), 2);
        assert_eq!(prepared.line(1), "two");
        assert_eq!(prepared.physical(1), 2);
        assert_eq!(prepared.weight(0, 2), 6);
        assert_eq!(prepared.kept.len(), 2);
    }
}
