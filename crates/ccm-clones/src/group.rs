//! Hashing spans of kept lines and grouping spans with equal text.
use crate::prepare::{Prepared, window_count};
use std::cmp::Ordering;
use std::ops::Range;

/// A run of `len` kept lines of one source, with the hash of its normalized text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    /// FNV-1a 64 of the lines joined with `\n`.
    pub(crate) hash: u64,
    /// Index into the sources slice.
    pub(crate) source: usize,
    /// First kept line.
    pub(crate) start: usize,
    /// Number of kept lines.
    pub(crate) len: usize,
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Hashes `len` kept lines from `start`, joined with `\n`, with FNV-1a 64.
///
/// We write the hash by hand so that it never changes between runs or releases.
pub(crate) fn text_hash(lines: &Prepared, start: usize, len: usize) -> u64 {
    let mut hash = FNV_OFFSET;
    for index in start..start + len {
        if index > start {
            hash = feed(hash, b'\n');
        }
        for &byte in lines.line(index).as_bytes() {
            hash = feed(hash, byte);
        }
    }
    hash
}

fn feed(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

/// Hashes every window with at least `min_chars` non-whitespace characters.
pub(crate) fn hash_windows(
    prepared: &[Prepared],
    min_lines: usize,
    min_chars: usize,
) -> Vec<Span> {
    let mut windows = Vec::new();
    for (source, lines) in prepared.iter().enumerate() {
        for start in 0..window_count(lines.len(), min_lines) {
            if lines.weight(start, min_lines) < min_chars {
                continue;
            }
            windows.push(Span {
                hash: text_hash(lines, start, min_lines),
                source,
                start,
                len: min_lines,
            });
        }
    }
    windows
}

/// Sorts `spans` and returns the ranges of spans with equal text.
///
/// Spans are ordered by hash, length, text, source and start. Inside a range they are
/// therefore in (source, start) order. We compare the text itself, so two spans whose
/// hashes collide never share a range.
pub(crate) fn equal_runs(spans: &mut [Span], prepared: &[Prepared]) -> Vec<Range<usize>> {
    spans.sort_unstable_by(|a, b| compare(a, b, prepared));
    let mut runs = Vec::new();
    let mut begin = 0;
    for index in 1..=spans.len() {
        if index == spans.len() || !same_text(&spans[begin], &spans[index], prepared) {
            runs.push(begin..index);
            begin = index;
        }
    }
    runs
}

fn compare(a: &Span, b: &Span, prepared: &[Prepared]) -> Ordering {
    a.hash
        .cmp(&b.hash)
        .then(a.len.cmp(&b.len))
        .then_with(|| compare_lines(a, b, prepared))
        .then(a.source.cmp(&b.source))
        .then(a.start.cmp(&b.start))
}

fn same_text(a: &Span, b: &Span, prepared: &[Prepared]) -> bool {
    a.hash == b.hash && a.len == b.len && compare_lines(a, b, prepared) == Ordering::Equal
}

/// Compares the lines of two spans of equal length, one line at a time.
fn compare_lines(a: &Span, b: &Span, prepared: &[Prepared]) -> Ordering {
    let (left, right) = (&prepared[a.source], &prepared[b.source]);
    for offset in 0..a.len.min(b.len) {
        let order = left
            .line(a.start + offset)
            .cmp(right.line(b.start + offset));
        if order != Ordering::Equal {
            return order;
        }
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    fn prepare(text: &str) -> Prepared {
        let code = vec![true; crate::prepare::physical_line_count(text.as_bytes())];
        let source = Source {
            path: "x",
            text: text.as_bytes(),
            code: &code,
        };
        Prepared::new(&source, 2)
    }

    #[test]
    fn hash_is_fnv1a_of_joined_lines() {
        let lines = prepare("a\nb\n");
        // FNV-1a 64 of "a\nb", computed independently.
        let mut expected = FNV_OFFSET;
        for &byte in b"a\nb" {
            expected = (expected ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
        }
        assert_eq!(text_hash(&lines, 0, 2), expected);
        assert_eq!(text_hash(&lines, 0, 0), 0xcbf2_9ce4_8422_2325);
    }

    #[test]
    fn colliding_hashes_with_different_text_stay_apart() {
        let prepared = [prepare("alpha\nbeta\n"), prepare("gamma\ndelta\n")];
        let span = |source| Span {
            hash: 7,
            source,
            start: 0,
            len: 2,
        };
        let mut spans = [span(1), span(0)];
        let runs = equal_runs(&mut spans, &prepared);
        assert_eq!(runs, [0..1, 1..2]);
    }

    #[test]
    fn equal_text_shares_one_run_in_source_order() {
        let prepared = [prepare("alpha\nbeta\n"), prepare("alpha\nbeta\n")];
        let span = |source| Span {
            hash: 7,
            source,
            start: 0,
            len: 2,
        };
        let mut spans = [span(1), span(0)];
        let runs = equal_runs(&mut spans, &prepared);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0], 0..2);
        assert_eq!(spans[0].source, 0);
    }
}
