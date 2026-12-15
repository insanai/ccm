//! How the selected files changed over first-parent history.
//!
//! We walk first-parent commits from the newest side of a comparison and diff each commit
//! against its first parent. For every selected path we count touches, added and removed
//! lines, and three kinds of rework:
//!
//! - a short-lived line was added by one commit and removed by a later one;
//! - a restored line was removed by one commit and added again by a later one;
//! - a renaming edit changes one identifier into another and nothing else, and a reversal
//!   is a renaming edit whose opposite also occurs on the same path.
//!
//! Lines are compared by a 64-bit hash of their trimmed text, so a hash collision can at
//! worst add one rework count. Very short lines such as a lone brace are ignored, because
//! they recur by chance. Paths are tracked by name: a renamed file starts a new history.
use super::*;
use gix::{ObjectId, bstr::BStr, diff::tree::visit};
use std::collections::HashMap;

/// Limits for one evolution walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvolutionOptions {
    /// First-parent commits to inspect, 1 to 10,000.
    pub commits: usize,
    /// A larger blob is counted as touched without line statistics.
    pub max_blob_bytes: u64,
    /// Total blob bytes read before the walk stops with a partial result.
    pub max_read_bytes: u64,
}

impl Default for EvolutionOptions {
    fn default() -> Self {
        Self {
            commits: 500,
            max_blob_bytes: 1 << 20,
            max_read_bytes: 256 << 20,
        }
    }
}

/// One inspected commit, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitStat {
    /// Full hexadecimal object id.
    pub id: String,
    /// Committer time in seconds since the Unix epoch.
    pub time: i64,
    /// Whether the commit has more than one parent.
    pub merge: bool,
    /// Selected paths touched.
    pub files: usize,
    /// Lines added to selected paths.
    pub added: usize,
    /// Lines removed from selected paths.
    pub removed: usize,
}

/// History of one selected path inside the window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathStat {
    /// Repository name, escaped as in the comparison.
    pub name: String,
    /// Commits that touched the path.
    pub commits: usize,
    /// Lines added.
    pub added: usize,
    /// Lines removed.
    pub removed: usize,
    /// Lines added and removed again inside the window.
    pub short_lived: usize,
    /// Lines removed and added back inside the window.
    pub restored: usize,
    /// Edits that only change one identifier into another.
    pub renames: usize,
    /// Renaming edits whose opposite rename also occurs.
    pub reversals: usize,
    /// Longest run of consecutive inspected commits that touched the path.
    pub streak: usize,
    /// Touches without line statistics: oversized, binary or beyond the edit bound.
    pub unscripted: usize,
    /// Position of the newest touching commit, 0 for the newest inspected commit.
    pub last: usize,
    /// Up to four distinct renames, newest first, as (before, after).
    pub examples: Vec<(String, String)>,
}

/// Result of an evolution walk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Evolution {
    /// Inspected commits, newest first.
    pub commits: Vec<CommitStat>,
    /// Touched paths, most touched first, then by name.
    pub paths: Vec<PathStat>,
    /// Reason the walk stopped early, if it did.
    pub problem: Option<&'static str>,
    /// Blob bytes read.
    pub bytes_read: u64,
}

/// Rework state of one path while we walk from newer to older commits.
#[derive(Default)]
struct Track {
    stat: PathStat,
    /// Lines removed by newer commits, not yet paired with an older addition.
    removed_later: HashMap<u64, usize>,
    /// Lines added by newer commits, not yet paired with an older removal.
    added_later: HashMap<u64, usize>,
    /// Renames seen so far, as hashes of (before, after).
    renames: HashMap<(u64, u64), usize>,
    /// Position of the previous touch and the length of the current run.
    run: (usize, usize),
}

/// Walks at most `options.commits` first-parent commits from the right side of `c` (the left
/// side for a staged comparison) and reports the evolution of the paths in `selected`.
///
/// Fails on invalid limits, missing objects or a missing starting commit. Resource limits
/// and shallow history end the walk early with `problem` set; the result covers the
/// commits inspected so far.
pub fn evolution(
    c: &Comparison,
    selected: &BTreeSet<&str>,
    options: &EvolutionOptions,
) -> Result<Evolution, Error> {
    if !(1..=10000).contains(&options.commits) {
        return Err(failure("Evolution needs 1 to 10000 commits"));
    }
    let start = c.right.commit.or(c.left.commit);
    let mut next = Some(start.ok_or_else(|| failure("Evolution requires a commit"))?);
    let repo = &c.reader.0;
    let shallow = repo.shallow_commits().map_err(git)?;
    let mut walk = Walk {
        reader: &c.reader,
        options,
        tracks: BTreeMap::new(),
        out: Evolution::default(),
    };
    let mut state = gix::diff::tree::State::default();
    while let Some(id) = next {
        if walk.out.commits.len() == options.commits {
            break;
        }
        if shallow.as_ref().is_some_and(|ids| ids.contains(&id)) {
            walk.out.problem = Some("shallow-history");
            break;
        }
        let mut changes = Vec::new();
        let found = walk::step(repo, id, &mut state, |path, change| {
            if let Some(change) = blob_change(path, change, selected) {
                changes.push(change);
            }
        })?;
        let Some(found) = found else {
            walk.out.problem = Some("evolution-limit");
            break;
        };
        next = found.parent;
        let stat = CommitStat {
            id: id.to_string(),
            time: found.time,
            merge: found.merge,
            files: changes.len(),
            added: 0,
            removed: 0,
        };
        if !walk.commit(stat, &changes)? {
            break;
        }
    }
    Ok(walk.finish())
}

/// Mutable state of one walk.
struct Walk<'a> {
    reader: &'a Reader,
    options: &'a EvolutionOptions,
    tracks: BTreeMap<String, Track>,
    out: Evolution,
}

impl Walk<'_> {
    /// Adds one commit. Returns false when the read budget ends the walk before it.
    fn commit(&mut self, mut stat: CommitStat, changes: &[Change]) -> Result<bool, Error> {
        let position = self.out.commits.len();
        let mut texts = Vec::with_capacity(changes.len());
        let mut bytes = 0u64;
        for change in changes {
            let old = self.blob(change.old)?;
            let new = self.blob(change.new)?;
            bytes += old.as_ref().map_or(0, |b| b.len() as u64);
            bytes += new.as_ref().map_or(0, |b| b.len() as u64);
            texts.push((old, new));
        }
        if self.out.bytes_read + bytes > self.options.max_read_bytes {
            self.out.problem = Some("evolution-limit");
            return Ok(false);
        }
        self.out.bytes_read += bytes;
        for (change, (old, new)) in changes.iter().zip(texts) {
            let track = self.tracks.entry(change.name.clone()).or_default();
            track.touch(position);
            match (old, new) {
                (Some(old), Some(new)) => {
                    let (added, removed) = track.lines(&old, &new);
                    stat.added += added;
                    stat.removed += removed;
                }
                _ => track.stat.unscripted += 1,
            }
        }
        self.out.commits.push(stat);
        Ok(true)
    }

    /// Reads a text blob, an empty one for absence, or None when it has no line statistics.
    fn blob(&self, id: Option<ObjectId>) -> Result<Option<Vec<u8>>, Error> {
        let Some(id) = id else {
            return Ok(Some(Vec::new()));
        };
        let header = self.reader.0.find_header(id).map_err(git)?;
        if header.size() > self.options.max_blob_bytes {
            return Ok(None);
        }
        let data = self.reader.blob(&id, self.options.max_blob_bytes)?;
        Ok((!data[..data.len().min(8000)].contains(&0)).then_some(data))
    }

    fn finish(self) -> Evolution {
        let mut out = self.out;
        out.paths = self
            .tracks
            .into_iter()
            .map(|(name, track)| PathStat { name, ..track.stat })
            .collect();
        out.paths
            .sort_by(|a, b| b.commits.cmp(&a.commits).then(a.name.cmp(&b.name)));
        out
    }
}

/// Lines shorter than this, after trimming, recur by chance and are not tracked.
const MIN_TRACKED: usize = 6;

impl Track {
    fn touch(&mut self, position: usize) {
        let stat = &mut self.stat;
        if stat.commits == 0 {
            stat.last = position;
            self.run = (position, 1);
        } else if self.run.0 + 1 == position {
            self.run = (position, self.run.1 + 1);
        } else {
            self.run = (position, 1);
        }
        stat.commits += 1;
        stat.streak = stat.streak.max(self.run.1);
    }

    /// Records one modification and returns its added and removed line counts.
    fn lines(&mut self, old: &[u8], new: &[u8]) -> (usize, usize) {
        let Some(script) = edits(old, new) else {
            self.stat.unscripted += 1;
            return (0, 0);
        };
        let a: Vec<_> = old.split_inclusive(|&b| b == b'\n').collect();
        let b: Vec<_> = new.split_inclusive(|&b| b == b'\n').collect();
        let (mut added, mut removed) = (0, 0);
        for edit in &script {
            added += edit.new.len();
            removed += edit.old.len();
            self.rename(&a[edit.old.clone()], &b[edit.new.clone()]);
        }
        // Pair with newer commits first, then leave the rest for older commits.
        let mut fresh_added = Vec::new();
        let mut fresh_removed = Vec::new();
        for edit in &script {
            for line in a[edit.old.clone()].iter().filter_map(|l| line_hash(l)) {
                if take(&mut self.added_later, line) {
                    self.stat.restored += 1;
                } else {
                    fresh_removed.push(line);
                }
            }
            for line in b[edit.new.clone()].iter().filter_map(|l| line_hash(l)) {
                if take(&mut self.removed_later, line) {
                    self.stat.short_lived += 1;
                } else {
                    fresh_added.push(line);
                }
            }
        }
        for line in fresh_removed {
            *self.removed_later.entry(line).or_default() += 1;
        }
        for line in fresh_added {
            *self.added_later.entry(line).or_default() += 1;
        }
        self.stat.added += added;
        self.stat.removed += removed;
        (added, removed)
    }

    /// Counts a hunk that renames one identifier and changes nothing else.
    fn rename(&mut self, old: &[&[u8]], new: &[&[u8]]) {
        let Some((before, after)) = renamed(old, new) else {
            return;
        };
        let key = (hash(before.as_bytes()), hash(after.as_bytes()));
        self.stat.renames += 1;
        if self.renames.contains_key(&(key.1, key.0)) {
            self.stat.reversals += 1;
        }
        *self.renames.entry(key).or_default() += 1;
        let examples = &mut self.stat.examples;
        if examples.len() < 4 && !examples.iter().any(|e| e.0 == before && e.1 == after) {
            examples.push((before, after));
        }
    }
}

fn take(map: &mut HashMap<u64, usize>, key: u64) -> bool {
    match map.get_mut(&key) {
        Some(n) if *n > 1 => *n -= 1,
        Some(_) => {
            map.remove(&key);
        }
        None => return false,
    }
    true
}

fn line_hash(line: &[u8]) -> Option<u64> {
    let text = line.trim_ascii();
    (text.len() >= MIN_TRACKED).then(|| hash(text))
}

/// FNV-1a: stable across runs and platforms, unlike the standard hasher.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Hunks larger than this are rewrites, not renames.
const MAX_RENAME_LINES: usize = 64;

/// Returns (before, after) when the paired lines differ only by replacing one identifier
/// with another, consistently, at least once.
fn renamed(old: &[&[u8]], new: &[&[u8]]) -> Option<(String, String)> {
    if old.len() != new.len() || old.is_empty() || old.len() > MAX_RENAME_LINES {
        return None;
    }
    let mut pair: Option<(&[u8], &[u8])> = None;
    for (a, b) in old.iter().zip(new) {
        let (ta, tb) = (tokens(a), tokens(b));
        if ta.len() != tb.len() {
            return None;
        }
        for (x, y) in ta.into_iter().zip(tb) {
            if x == y {
                continue;
            }
            if !is_identifier(x) || !is_identifier(y) || pair.is_some_and(|p| p != (x, y)) {
                return None;
            }
            pair = Some((x, y));
        }
    }
    let (x, y) = pair?;
    // A change in digits alone, such as rc1 to rc2, is a version bump, not a rename.
    let letters = |t: &[u8]| {
        t.iter()
            .filter(|b| !b.is_ascii_digit())
            .copied()
            .collect::<Vec<_>>()
    };
    if letters(x) == letters(y) {
        return None;
    }
    Some((
        String::from_utf8_lossy(x).into_owned(),
        String::from_utf8_lossy(y).into_owned(),
    ))
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

fn is_identifier(token: &[u8]) -> bool {
    token
        .first()
        .is_some_and(|&b| is_word(b) && !b.is_ascii_digit())
}

/// Splits a line into words and single punctuation bytes, dropping whitespace.
fn tokens(line: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let start = i;
        if is_word(line[i]) {
            while i < line.len() && is_word(line[i]) {
                i += 1;
            }
            out.push(&line[start..i]);
        } else {
            i += 1;
            if !line[start].is_ascii_whitespace() {
                out.push(&line[start..i]);
            }
        }
    }
    out
}

/// One changed blob; None marks absence on that side.
struct Change {
    name: String,
    old: Option<ObjectId>,
    new: Option<ObjectId>,
}

/// The change of a selected regular blob, or None for trees, links and other paths.
fn blob_change(path: &BStr, change: visit::Change, selected: &BTreeSet<&str>) -> Option<Change> {
    let blob = |mode: gix::objs::tree::EntryMode, oid| mode.is_blob().then_some(oid);
    let (old, new) = match change {
        visit::Change::Addition {
            entry_mode, oid, ..
        } => (None, blob(entry_mode, oid)),
        visit::Change::Deletion {
            entry_mode, oid, ..
        } => (blob(entry_mode, oid), None),
        visit::Change::Modification {
            previous_entry_mode,
            previous_oid,
            entry_mode,
            oid,
        } => (
            blob(previous_entry_mode, previous_oid),
            blob(entry_mode, oid),
        ),
    };
    if old.is_none() && new.is_none() {
        return None;
    }
    let name = name(path);
    selected
        .contains(name.as_str())
        .then_some(Change { name, old, new })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_consistent_identifier_change_is_a_rename() {
        let old: [&[u8]; 2] = [b"let count = 1;\n", b"use(count);\n"];
        let new: [&[u8]; 2] = [b"let total = 1;\n", b"use( total );\n"];
        assert_eq!(renamed(&old, &new), Some(("count".into(), "total".into())));
    }

    #[test]
    fn other_changes_are_not_renames() {
        let rename = |a: &[u8], b: &[u8]| renamed(&[a], &[b]);
        assert_eq!(rename(b"f(a, b)", b"f(x, y)"), None);
        assert_eq!(rename(b"x = 1", b"x = 2"), None);
        assert_eq!(rename(b"x = a", b"x = a + 1"), None);
        assert_eq!(rename(b"same", b"same"), None);
        assert_eq!(rename(b"EXTRAVERSION = -rc1", b"EXTRAVERSION = -rc2"), None);
        assert_eq!(
            rename(b"v2_table", b"v3_index").map(|p| p.1),
            Some("v3_index".into())
        );
    }

    #[test]
    fn short_lived_and_restored_lines_pair_across_commits() {
        // Newest first: the newest commit removes what the older one added.
        let mut track = Track::default();
        track.touch(0);
        track.lines(b"keep this line\nadded then removed\n", b"keep this line\n");
        track.touch(1);
        track.lines(b"keep this line\n", b"keep this line\nadded then removed\n");
        assert_eq!(track.stat.short_lived, 1);
        assert_eq!(track.stat.restored, 0);
        let mut track = Track::default();
        track.touch(0);
        track.lines(b"a\n", b"a\nremoved then restored\n");
        track.touch(1);
        track.lines(b"a\nremoved then restored\n", b"a\n");
        assert_eq!((track.stat.short_lived, track.stat.restored), (0, 1));
    }

    #[test]
    fn reversed_renames_and_streaks_are_counted() {
        let mut track = Track::default();
        for (i, (old, new)) in [
            ("x = total;\n", "x = count;\n"),
            ("x = count;\n", "x = total;\n"),
        ]
        .iter()
        .enumerate()
        {
            track.touch(i);
            track.lines(old.as_bytes(), new.as_bytes());
        }
        track.touch(5);
        assert_eq!((track.stat.renames, track.stat.reversals), (2, 1));
        assert_eq!((track.stat.commits, track.stat.streak), (3, 2));
        assert_eq!(track.stat.examples.len(), 2);
    }

    #[test]
    fn short_lines_are_not_tracked() {
        assert_eq!(line_hash(b"  }\n"), None);
        assert!(line_hash(b"return value;\n").is_some());
    }
}
