//! Bounded Myers shortest edit scripts. Retain one diagonal frontier per edit depth.
use std::ops::Range;

/// Maximum insertions plus deletions before we return totals alone. A file added or removed
/// whole is exempt: its only minimal script needs no search.
pub const MAX_DISTANCE: usize = 1024;
/// One contiguous edit, with zero-based half-open line and byte offsets on both sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// Removed lines.
    pub old: Range<usize>,
    /// Added lines.
    pub new: Range<usize>,
    /// Removed bytes.
    pub before: Range<usize>,
    /// Added bytes.
    pub after: Range<usize>,
}

/// Returns a minimal script or None on resource exhaustion. LF belongs to the preceding line.
pub fn edits(old: &[u8], new: &[u8]) -> Option<Vec<Edit>> {
    let lines = |b: &[u8]| {
        b.iter().filter(|&&x| x == b'\n').count()
            + usize::from(!b.is_empty() && !b.ends_with(b"\n"))
    };
    if lines(old).max(lines(new)) > 2_000_000 {
        return None;
    }
    let a: Vec<_> = old.split_inclusive(|&c| c == 10).collect();
    let b: Vec<_> = new.split_inclusive(|&c| c == 10).collect();
    if a.is_empty() || b.is_empty() {
        return Some(whole(&a, &b, old, new));
    }
    if a.len().abs_diff(b.len()) > MAX_DISTANCE {
        return None;
    }
    let mut trace = Vec::new();
    let mut v = vec![0; 2 * MAX_DISTANCE + 3];
    let mut work = 256_000_000usize;
    for depth in 0..=MAX_DISTANCE {
        for k in (MAX_DISTANCE + 1 - depth..=MAX_DISTANCE + 1 + depth).step_by(2) {
            let prev = previous(&v, k, depth);
            let mut x = v[prev] + usize::from(prev < k);
            let mut y = x + MAX_DISTANCE + 1 - k;
            while x < a.len() && y < b.len() {
                work = work.checked_sub(a[x].len().min(b[y].len()) + 1)?;
                if a[x] != b[y] {
                    break;
                }
                x += 1;
                y += 1;
            }
            v[k] = x;
            if x >= a.len() && y >= b.len() {
                return Some(backtrack(&trace, &a, &b));
            }
        }
        trace.push(v.clone());
    }
    None
}

/// With one side empty, the unique minimal script removes or adds every line at once.
fn whole(a: &[&[u8]], b: &[&[u8]], old: &[u8], new: &[u8]) -> Vec<Edit> {
    if a.is_empty() && b.is_empty() {
        return Vec::new();
    }
    vec![Edit {
        old: 0..a.len(),
        new: 0..b.len(),
        before: 0..old.len(),
        after: 0..new.len(),
    }]
}

fn previous(v: &[usize], k: usize, d: usize) -> usize {
    let origin = MAX_DISTANCE + 1;
    if k == origin - d || (k != origin + d && v[k - 1] < v[k + 1]) {
        k + 1
    } else {
        k - 1
    }
}

fn offsets(lines: &[&[u8]]) -> Vec<usize> {
    let mut positions = vec![0];
    for line in lines {
        positions.push(positions[positions.len() - 1] + line.len());
    }
    positions
}

fn backtrack(trace: &[Vec<usize>], a: &[&[u8]], b: &[&[u8]]) -> Vec<Edit> {
    let (mut x, mut y) = (a.len(), b.len());
    let mut ranges: Vec<Edit> = Vec::new();
    let (left, right) = (offsets(a), offsets(b));
    for (d, v) in trace.iter().enumerate().rev() {
        let k = x + MAX_DISTANCE + 1 - y;
        let prev = previous(v, k, d + 1);
        x = v[prev];
        y = x + MAX_DISTANCE + 1 - prev;
        let end_x = x + usize::from(prev < k);
        let end_y = y + usize::from(prev > k);
        if let Some(last) = ranges.last_mut()
            && last.old.start == end_x
            && last.new.start == end_y
        {
            last.old.start = x;
            last.new.start = y;
            last.before.start = left[x];
            last.after.start = right[y];
            continue;
        }
        ranges.push(Edit {
            old: x..end_x,
            new: y..end_y,
            before: left[x]..left[end_x],
            after: right[y]..right[end_y],
        });
    }
    ranges.reverse();
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    fn distance(a: &[u8], b: &[u8]) -> usize {
        if a.is_empty() || b.is_empty() {
            a.len() + b.len()
        } else if a[0] == b[0] {
            distance(&a[1..], &b[1..])
        } else {
            1 + distance(&a[1..], b).min(distance(a, &b[1..]))
        }
    }
    #[test]
    fn all_short_binary_strings() {
        let alphabet: Vec<Vec<u8>> = (1..64)
            .map(|mut bits| {
                let mut v = vec![];
                while bits > 1 {
                    v.push(bits % 2);
                    bits /= 2
                }
                v
            })
            .collect();
        for a in &alphabet {
            for b in &alphabet {
                let lines = |v: &Vec<u8>| v.iter().flat_map(|&x| [x, 10]).collect::<Vec<_>>();
                let (old, new) = (lines(a), lines(b));
                let script = edits(&old, &new).unwrap();
                assert_eq!(
                    script
                        .iter()
                        .map(|e| e.old.len() + e.new.len())
                        .sum::<usize>(),
                    distance(a, b)
                );
                let mut result = old;
                for e in script.into_iter().rev() {
                    result.splice(e.before, new[e.after].iter().copied());
                }
                assert_eq!(result, new);
            }
        }
    }
    #[test]
    fn final_newline_and_budget() {
        assert_eq!(edits(b"a", b"a\n").unwrap()[0].after, 0..2);
        assert!(edits(b"a\n", &vec![10; MAX_DISTANCE + 2]).is_none());
    }
    #[test]
    fn whole_files_need_no_search() {
        let added = vec![10; MAX_DISTANCE + 1];
        let script = edits(b"", &added).unwrap();
        assert_eq!(script.len(), 1);
        assert_eq!(script[0].new, 0..MAX_DISTANCE + 1);
        assert_eq!(script[0].after, 0..added.len());
        assert_eq!(edits(b"x\ny", b"").unwrap()[0].old, 0..2);
        assert!(edits(b"", b"").unwrap().is_empty());
    }
}
