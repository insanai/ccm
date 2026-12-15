//! Duplicated source code, found deterministically and with bounded work.
//!
//! A clone class is a region of code that appears at least twice, in one source or in several.
//! We compare code lines only, so comments and blank lines never break a clone.
//!
//! # Algorithm
//!
//! 1. We keep the code lines of each source and normalize them.
//!    We decode a line as lossy UTF-8, trim it, and collapse each run of ASCII whitespace to one
//!    space.
//!    We drop a line whose normalized form is empty.
//! 2. A window is `min_lines` consecutive kept lines of one source.
//!    We skip a window with fewer than `min_chars` non-whitespace characters, such as a run of
//!    closing braces.
//!    We hash the other windows with FNV-1a 64 over their lines joined with `\n`.
//!    We group windows by hash and then compare their text, so a hash collision never makes a
//!    false clone.
//! 3. Inside a group of equal windows, we drop a window that overlaps an earlier kept window of
//!    the same source.
//!    When more than `max_group` windows remain, we keep the first `max_group` in (source,
//!    position) order.
//! 4. Every pair of kept windows in a group may start a region.
//!    A pair starts a region unless the pair one line earlier is also a kept pair of equal
//!    windows, because that earlier pair already extends through this one.
//!    We extend a region one line at a time while the next lines are equal and the two regions
//!    do not overlap.
//!    A region that matched `w` windows holds `w + min_lines - 1` code lines.
//! 5. Regions with equal text form one clone class.
//!    We compare the text itself, not only the hash.
//!    A class lists each region once, in (source, start) order, and we drop a region that
//!    overlaps an earlier region of the same class in the same source.
//!    We drop a class with fewer than two regions.
//! 6. We order classes by `lines * (occurrences - 1)`, largest first, then by length, largest
//!    first, then by the first occurrence.
//!    We keep at most `max_classes` classes.
//! 7. For each source we count the code lines covered by the kept classes.
//!
//! # Cost
//!
//! Hashing and grouping take time near-linear in the number of code lines.
//! Pair extension is quadratic only in the size of a group, and `max_group` bounds that.
//! We check the number of windows against `max_windows` before we hash anything.
//! The work is single-threaded and every sort uses a total order, so the report is the same on
//! every run.
mod group;
mod prepare;
mod region;

use ccm_core::Error;
use std::ops::Range;

/// Limits and thresholds for [`find_clones`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// The fewest code lines a clone holds. We treat zero as one.
    pub min_lines: usize,
    /// The fewest non-whitespace characters in a window of `min_lines` code lines.
    pub min_chars: usize,
    /// The most windows we accept; more is a `clone-limit` error.
    pub max_windows: usize,
    /// The most occurrences we keep in one group of equal windows.
    pub max_group: usize,
    /// The most clone classes we report.
    pub max_classes: usize,
}

impl Default for Options {
    /// Six code lines, 60 characters, 20 million windows, 64 per group and 500 classes.
    fn default() -> Self {
        Self {
            min_lines: 6,
            min_chars: 60,
            max_windows: 20_000_000,
            max_group: 64,
            max_classes: 500,
        }
    }
}

/// One input file, borrowed from the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source<'a> {
    /// Display path. We use it only in error messages.
    pub path: &'a str,
    /// Raw file contents.
    pub text: &'a [u8],
    /// One flag for each physical line: true for a code line.
    ///
    /// We split `text` on `\n`, and a final unterminated line counts.
    pub code: &'a [bool],
}

/// One place where a clone appears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occurrence {
    /// Index into the sources slice.
    pub source: usize,
    /// Zero-based, half-open physical line range from the first to the last code line.
    pub lines: Range<usize>,
}

/// A region of code with at least two occurrences.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloneClass {
    /// Number of code lines in the shared region.
    pub lines: usize,
    /// Occurrences in (source, start) order. No two overlap in the same source.
    pub occurrences: Vec<Occurrence>,
}

/// The result of [`find_clones`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Clone classes, the largest duplication first.
    pub classes: Vec<CloneClass>,
    /// For each source, the distinct code lines covered by any occurrence.
    pub duplicated: Vec<usize>,
    /// Code lines over all sources. A code line that is only whitespace does not count.
    pub code_lines: usize,
    /// Windows hashed. Windows below `min_chars` are not hashed.
    pub windows: usize,
    /// True when `max_group` or `max_classes` cut the results.
    ///
    /// The classes we report are still correct, but some may be missing.
    pub truncated: bool,
}

/// Finds clone classes in `sources`.
///
/// Borrows the sources for the call only and returns an owned report.
///
/// # Errors
///
/// Returns `clone-input` when a code flag slice does not match the physical lines of its text,
/// and `clone-limit` when the sources hold more than `options.max_windows` windows.
pub fn find_clones(sources: &[Source<'_>], options: &Options) -> Result<Report, Error> {
    let min_lines = options.min_lines.max(1);
    check_inputs(sources, min_lines, options.max_windows)?;
    let mut prepared: Vec<prepare::Prepared> = sources
        .iter()
        .map(|source| prepare::Prepared::new(source, min_lines))
        .collect();
    let mut windows = group::hash_windows(&prepared, min_lines, options.min_chars);
    let mut truncated = false;
    let mut groups = Vec::new();
    for run in group::equal_runs(&mut windows, &prepared) {
        let members = region::select_members(&windows[run], options.max_group, &mut truncated);
        if members.len() < 2 {
            continue;
        }
        for member in &members {
            prepared[member.source].kept[member.start] = true;
        }
        groups.push(members);
    }
    let mut regions = Vec::new();
    for members in &groups {
        region::pair_regions(members, &prepared, &mut regions);
    }
    let mut classes = region::form_classes(&mut regions, &prepared);
    if classes.len() > options.max_classes {
        classes.truncate(options.max_classes);
        truncated = true;
    }
    Ok(Report {
        duplicated: region::covered_lines(&classes, sources.len()),
        classes: classes
            .iter()
            .map(|class| public_class(class, &prepared))
            .collect(),
        code_lines: prepared.iter().map(prepare::Prepared::len).sum(),
        windows: windows.len(),
        truncated,
    })
}

/// Checks the code flags and the window budget before any heavy work.
///
/// We bound the windows by the count of code flags, which is at least the count of kept lines.
fn check_inputs(
    sources: &[Source<'_>],
    min_lines: usize,
    max_windows: usize,
) -> Result<(), Error> {
    let mut windows = 0usize;
    for source in sources {
        let lines = prepare::physical_line_count(source.text);
        if source.code.len() != lines {
            return Err(Error::new(
                "clone-input",
                format!(
                    "`{}` has {lines} physical lines but {} code flags.",
                    source.path,
                    source.code.len()
                ),
                "Pass exactly one code flag for each physical line of the text.",
            ));
        }
        let code = source.code.iter().filter(|&&flag| flag).count();
        windows = windows.saturating_add(prepare::window_count(code, min_lines));
    }
    if windows > max_windows {
        return Err(Error::new(
            "clone-limit",
            format!("The selection holds {windows} windows; the limit is {max_windows}."),
            "Restrict the selection to fewer files, or raise the window limit.",
        ));
    }
    Ok(())
}

/// Converts a class from kept-line to physical-line coordinates.
fn public_class(class: &region::Class, prepared: &[prepare::Prepared]) -> CloneClass {
    let occurrences = class
        .members
        .iter()
        .map(|&(source, start)| {
            let lines = &prepared[source];
            let first = lines.physical(start);
            let last = lines.physical(start + class.lines - 1);
            Occurrence {
                source,
                lines: first..last + 1,
            }
        })
        .collect();
    CloneClass {
        lines: class.lines,
        occurrences,
    }
}

#[cfg(test)]
mod tests;
