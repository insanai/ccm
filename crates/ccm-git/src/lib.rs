//! Compare immutable Git objects with the same lexical policy as directory scans.
mod edits;
mod evolution;
mod history;
mod objects;
mod walk;

use ccm_core::Error;
use ccm_digest::hex_digest;
use ccm_project::{FileChange, Options, Report, compare_selected, measure_tree};
pub use edits::{Edit, MAX_DISTANCE, edits};
pub use evolution::{CommitStat, Evolution, EvolutionOptions, PathStat, evolution};
pub use history::{History, history};
use objects::{Entries, Input, Reader, failure, git};
use std::collections::{BTreeMap, BTreeSet};

/// An immutable source of stored bytes. The index is captured before reading blobs.
pub enum Revisions<'a> {
    /// Two commits or trees.
    Pair(&'a str, &'a str),
    /// Compare the unique common base with the right commit.
    MergeBase(&'a str, &'a str),
    /// Compare HEAD with the index.
    Staged,
}

/// Identity and lexical report for one side.
pub struct Snapshot {
    /// Tree ID or digest of captured index entries.
    pub identity: String,
    /// Resolved commit when available.
    pub commit: Option<gix::ObjectId>,
    /// Selected source counts.
    pub report: Report,
    entries: Entries,
    binary: BTreeSet<String>,
}

/// A changed stored entry. Metadata also covers uncounted binary files and gitlinks.
pub struct Delta {
    /// Reversible repository name.
    pub name: String,
    /// Old Git mode, zero for absence.
    pub old: u32,
    /// New Git mode, zero for absence.
    pub new: u32,
    /// Removed name paired with an added entry of identical content.
    pub from: Option<String>,
    /// Reason for unavailable edits, or text classification.
    pub kind: &'static str,
    /// Old and new physical line totals for text.
    pub lines: [usize; 2],
    /// Minimal edit ranges, empty for a metadata-only event.
    pub edits: Vec<Edit>,
    /// Removed and added line counts in code, comment and blank order.
    pub classes: [[usize; 3]; 2],
    /// Coalesced half-open context line ranges (left start/end, right start/end).
    pub hunks: Vec<[usize; 4]>,
    /// At least one side is a stored large-file pointer.
    pub lfs: bool,
}

/// Immutable baseline inputs and advisory details.
pub struct Comparison {
    /// Resolved left side.
    pub left: Snapshot,
    /// Resolved right side.
    pub right: Snapshot,
    /// Selected path and byte changes.
    pub changes: Vec<FileChange>,
    /// Stored path changes and selection changes.
    pub details: Vec<Delta>,
    /// SHA-256 of the common local exclude file.
    pub exclude: String,
    /// Object format for both sides.
    pub format: String,
    reader: Reader,
}

impl Comparison {
    /// Stable private cache namespace, scoped to the original repository.
    pub fn namespace(&self) -> Result<String, Error> {
        let dir = self.reader.0.common_dir().canonicalize().map_err(git)?;
        Ok(hex_digest(dir.as_os_str().as_encoded_bytes()))
    }
    /// Reads a previously selected path by immutable identity.
    pub fn read(&self, side: &Snapshot, path: &str, max: u64) -> Result<Vec<u8>, Error> {
        let entry = side
            .entries
            .get(path)
            .ok_or_else(|| failure("Unknown source path"))?;
        self.reader.blob(&entry.1, max)
    }
}

const TAG: &str = "@ccm-hex-";

/// Preserve hierarchy and ASCII extensions when an entry name needs a byte escape.
fn name(bytes: &[u8]) -> String {
    if let Ok(path) = std::str::from_utf8(bytes)
        && !path.contains(TAG)
    {
        return path.into();
    }
    let mut path = String::new();
    for part in bytes.split(|&b| b == b'/') {
        if !path.is_empty() {
            path.push('/');
        }
        if let Ok(s) = std::str::from_utf8(part)
            && !s.starts_with(TAG)
        {
            path.push_str(s);
            continue;
        }
        use std::fmt::Write;
        path.push_str(TAG);
        for b in part {
            let _ = write!(path, "{b:02x}");
        }
        if let Some(i) = part.iter().rposition(|&b| b == b'.')
            && part[i + 1..].iter().all(u8::is_ascii_alphanumeric)
        {
            path.extend(part[i..].iter().copied().map(char::from));
        }
    }
    path
}

/// Restores the original Git bytes of an escaped repository name.
pub fn raw_path(path: &str) -> std::borrow::Cow<'_, [u8]> {
    if !path.contains(TAG) {
        return path.as_bytes().into();
    }
    let mut bytes = Vec::new();
    for part in path.split('/') {
        if !bytes.is_empty() {
            bytes.push(b'/');
        }
        if let Some(encoded) = part.strip_prefix(TAG) {
            let hex = encoded.split('.').next().unwrap_or_default();
            for pair in hex.as_bytes().chunks(2) {
                let Some(byte) = std::str::from_utf8(pair)
                    .ok()
                    .and_then(|s| u8::from_str_radix(s, 16).ok())
                else {
                    return path.as_bytes().into();
                };
                bytes.push(byte);
            }
        } else {
            bytes.extend_from_slice(part.as_bytes());
        }
    }
    bytes.into()
}

fn snapshot(
    input: Input,
    exclude: &[u8],
    options: &Options,
    reader: &Reader,
) -> Result<Snapshot, Error> {
    let entries = input.entries;
    let modes = entries
        .iter()
        .map(|(p, (mode, _))| (p.clone(), *mode))
        .collect();
    let mut binary = BTreeSet::new();
    let report = measure_tree(&modes, exclude, options, |path, max| {
        let data = reader.blob(&entries[path].1, max)?;
        if data.contains(&0) {
            binary.insert(path.to_owned());
        }
        Ok(data)
    })?;
    if !report.complete {
        return Err(failure("Incomplete source measurement"));
    }
    Ok(Snapshot {
        identity: input.id,
        commit: input.commit,
        report,
        binary,
        entries,
    })
}

/// Compares revisions from the current repository. No missing object is fetched.
pub fn compare(revs: Revisions<'_>, options: &Options) -> Result<Comparison, Error> {
    let reader = Reader::open()?;
    let format = reader.0.object_hash().to_string();
    let mut exclude = Vec::new();
    if options.respect_ignore {
        let path = reader.0.common_dir().join("info/exclude");
        if path.try_exists().map_err(git)? {
            ccm_project::read_source(&path, 256 * 1024, &mut exclude)?;
        }
    }
    let (a, b) = reader.inputs(revs, options)?;
    let left = snapshot(a, &exclude, options, &reader)?;
    let right = snapshot(b, &exclude, options, &reader)?;
    if right.identity.starts_with("index:")
        && right.identity != Reader::open()?.staged(options)?.id
    {
        return Err(failure("Index changed during capture"));
    }
    let changes = compare_selected(&left.report, &right.report, |a, b| {
        Ok(left.entries[&a.name].1 != right.entries[&b.name].1)
    })?;
    let details = details(&left, &right, &changes, options, &reader)?;
    Ok(Comparison {
        reader,
        format,
        left,
        right,
        changes,
        details,
        exclude: hex_digest(&exclude),
    })
}

fn details(
    left: &Snapshot,
    right: &Snapshot,
    changes: &[FileChange],
    opt: &Options,
    reader: &Reader,
) -> Result<Vec<Delta>, Error> {
    let selected: BTreeSet<_> = changes.iter().map(|c| &c.name).collect();
    let paths: BTreeSet<_> = left.entries.keys().chain(right.entries.keys()).collect();
    let mut paths: Vec<_> = paths.into_iter().collect();
    if paths.iter().any(|p| p.contains(TAG)) {
        paths.sort_by_cached_key(|p| raw_path(p).into_owned());
    }
    let mut removed: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for &path in paths.iter().rev() {
        if !right.entries.contains_key(path) && left.entries[path].0 != 0o160000 {
            removed.entry(&left.entries[path].1).or_default().push(path);
        }
    }
    let mut all = Vec::new();
    for path in paths {
        let (a, b) = (left.entries.get(path), right.entries.get(path));
        if a == b && !selected.contains(path) {
            continue;
        }
        let from = if a.is_none() {
            b.and_then(|e| removed.get_mut(&e.1))
                .and_then(Vec::pop)
                .cloned()
        } else {
            None
        };
        let mut delta = Delta {
            name: path.clone(),
            old: a.map_or(0, |e| e.0),
            new: b.map_or(0, |e| e.0),
            from,
            kind: "metadata",
            lines: [0; 2],
            edits: vec![],
            classes: [[0; 3]; 2],
            hunks: Vec::new(),
            lfs: false,
        };
        if [delta.old, delta.new].contains(&0o160000) {
            delta.kind = "submodule"
        } else if [delta.old, delta.new].contains(&0o120000) {
            delta.kind = "symlink"
        } else if a == b {
            delta.kind = "selection"
        } else if a.zip(b).is_some_and(|(a, b)| a.1 == b.1) {
            // Same content under a new mode: keep the default metadata kind.
        } else if left.binary.contains(path) || right.binary.contains(path) {
            delta.kind = "binary"
        } else if !selected.contains(path) {
            delta.kind = "unselected"
        } else if a.map(|e| &e.1) != b.map(|e| &e.1) {
            let read = |e: Option<&(u32, gix::ObjectId)>| {
                e.map_or(Ok(Vec::new()), |e| reader.blob(&e.1, opt.max_file_bytes))
            };
            let (before, after) = (read(a)?, read(b)?);
            delta.analyze(left, right, &before, &after)?;
        }
        all.push(delta);
    }
    Ok(all)
}

impl Delta {
    fn analyze(
        &mut self,
        left: &Snapshot,
        right: &Snapshot,
        before: &[u8],
        after: &[u8],
    ) -> Result<(), Error> {
        if before.contains(&0) || after.contains(&0) {
            self.kind = "binary";
            return Ok(());
        }
        self.lines = [before, after].map(|s| s.split_inclusive(|&c| c == 10).count());
        self.lfs = [before, after]
            .iter()
            .any(|s| s.starts_with(b"version https://git-lfs.github.com/spec/v1\n"));
        let Some(script) = edits(before, after) else {
            self.kind = "edit-limit";
            return Ok(());
        };
        self.kind = if self.lfs { "lfs-pointer" } else { "text" };
        self.edits = script;
        for (side, (tree, bytes)) in [(left, before), (right, after)].into_iter().enumerate() {
            let files = &tree.report.files;
            if let Ok(idx) = files.binary_search_by(|f| f.name.cmp(&self.name)) {
                let map = ccm_scan::line_classes(bytes, files[idx].language)?;
                for edit in &self.edits {
                    let range = if side == 0 { &edit.old } else { &edit.new };
                    let lines = map
                        .get(range.clone())
                        .ok_or_else(|| failure("Inconsistent lexical line count"))?;
                    for class in lines {
                        use ccm_scan::LineClass::*;
                        self.classes[side][match class {
                            Code => 0,
                            Comment => 1,
                            Blank => 2,
                        }] += 1;
                    }
                }
            }
        }
        for edit in &self.edits {
            let h = [
                edit.old.start.saturating_sub(3),
                (edit.old.end + 3).min(self.lines[0]),
                edit.new.start.saturating_sub(3),
                (edit.new.end + 3).min(self.lines[1]),
            ];
            if let Some(prev) = self.hunks.last_mut()
                && prev[1] >= h[0]
            {
                prev[1] = h[1];
                prev[3] = h[3];
                continue;
            }
            self.hunks.push(h);
        }
        Ok(())
    }
}
