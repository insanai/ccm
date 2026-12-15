//! Maximal regions from groups of equal windows, and clone classes from regions.
use crate::group::{Span, equal_runs, text_hash};
use crate::prepare::Prepared;
use std::cmp::Reverse;

/// Clone class in kept-line coordinates, before conversion to physical lines.
#[derive(Debug)]
pub(crate) struct Class {
    /// Number of kept code lines in the shared region.
    pub(crate) lines: usize,
    /// Distinct (source, first kept line) pairs, sorted.
    pub(crate) members: Vec<(usize, usize)>,
}

/// Keeps the members of one equal-text group that do not overlap an earlier member.
///
/// The group is in (source, start) order. When more than `max_group` members remain, we keep
/// the first `max_group` and set `truncated`.
pub(crate) fn select_members(group: &[Span], max_group: usize, truncated: &mut bool) -> Vec<Span> {
    let mut members: Vec<Span> = Vec::new();
    for span in group {
        let overlaps = members
            .last()
            .is_some_and(|last| last.source == span.source && last.start + last.len > span.start);
        if !overlaps {
            members.push(*span);
        }
    }
    if members.len() > max_group {
        members.truncate(max_group);
        *truncated = true;
    }
    members
}

/// Extends each left-maximal pair of `group` and appends both regions to `regions`.
pub(crate) fn pair_regions(group: &[Span], prepared: &[Prepared], regions: &mut Vec<Span>) {
    for (index, a) in group.iter().enumerate() {
        for b in &group[index + 1..] {
            if !starts_region(a, b, prepared) {
                continue;
            }
            let len = region_length(a, b, prepared);
            for span in [a, b] {
                let lines = &prepared[span.source];
                regions.push(Span {
                    hash: text_hash(lines, span.start, len),
                    len,
                    ..*span
                });
            }
        }
    }
}

/// Returns false when the pair one line earlier is also a kept pair whose region covers ours.
///
/// That earlier pair is processed in its own group and extends through this pair, so starting
/// here again would only report a suffix of its region.
fn starts_region(a: &Span, b: &Span, prepared: &[Prepared]) -> bool {
    if a.start == 0 || b.start == 0 {
        return true;
    }
    let (left, right) = (&prepared[a.source], &prepared[b.source]);
    let earlier_kept = left.kept[a.start - 1] && right.kept[b.start - 1];
    let earlier_equal = left.line(a.start - 1) == right.line(b.start - 1);
    let earlier_reaches = a.source != b.source || a.start + a.len < b.start;
    !(earlier_kept && earlier_equal && earlier_reaches)
}

/// Extends a pair of equal windows one line at a time and returns the region length.
///
/// We stop at the end of either source, at the first unequal line, or when the region of `a`
/// would run into the region of `b` in the same source.
fn region_length(a: &Span, b: &Span, prepared: &[Prepared]) -> usize {
    let (left, right) = (&prepared[a.source], &prepared[b.source]);
    let mut len = a.len;
    loop {
        let (next_a, next_b) = (a.start + len, b.start + len);
        let fits = next_a < left.len() && next_b < right.len();
        let apart = a.source != b.source || next_a < b.start;
        if !fits || !apart || left.line(next_a) != right.line(next_b) {
            return len;
        }
        len += 1;
    }
}

/// Groups regions with equal text into classes and sorts the classes.
///
/// Inside a class we list each region once and drop a region that overlaps an earlier one in
/// the same source. We drop classes with fewer than two members.
pub(crate) fn form_classes(regions: &mut [Span], prepared: &[Prepared]) -> Vec<Class> {
    let mut classes = Vec::new();
    for run in equal_runs(regions, prepared) {
        let lines = regions[run.start].len;
        let mut members: Vec<(usize, usize)> = Vec::new();
        for span in &regions[run] {
            let overlaps = members.last().is_some_and(|&(source, start)| {
                source == span.source && start + lines > span.start
            });
            if !overlaps {
                members.push((span.source, span.start));
            }
        }
        if members.len() >= 2 {
            classes.push(Class { lines, members });
        }
    }
    classes.sort_by_key(|class| {
        let score = class.lines.saturating_mul(class.members.len() - 1);
        (Reverse(score), Reverse(class.lines), class.members[0])
    });
    classes
}

/// Counts, for each source, the kept lines covered by any member of any class.
pub(crate) fn covered_lines(classes: &[Class], sources: usize) -> Vec<usize> {
    let mut intervals: Vec<Vec<(usize, usize)>> = vec![Vec::new(); sources];
    for class in classes {
        for &(source, start) in &class.members {
            intervals[source].push((start, start + class.lines));
        }
    }
    intervals
        .iter_mut()
        .map(|list| {
            list.sort_unstable();
            let (mut count, mut reached) = (0, 0);
            for &(start, end) in list.iter() {
                let from = start.max(reached);
                if end > from {
                    count += end - from;
                }
                reached = reached.max(end);
            }
            count
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(source: usize, start: usize) -> Span {
        Span {
            hash: 1,
            source,
            start,
            len: 6,
        }
    }

    #[test]
    fn select_drops_overlap_and_caps_group() {
        let group = [span(0, 0), span(0, 3), span(0, 6), span(1, 0), span(2, 0)];
        let mut truncated = false;
        let members = select_members(&group, 2, &mut truncated);
        assert_eq!(members, [span(0, 0), span(0, 6)]);
        assert!(truncated);
    }

    #[test]
    fn covered_lines_merge_overlaps() {
        let classes = [
            Class {
                lines: 6,
                members: vec![(0, 0), (1, 10)],
            },
            Class {
                lines: 4,
                members: vec![(0, 3), (1, 20)],
            },
        ];
        assert_eq!(covered_lines(&classes, 3), [7, 10, 0]);
    }
}
