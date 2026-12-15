use super::*;

/// First-parent observations. Counts include only whole commits.
#[derive(Default)]
pub struct History {
    /// Number of commits included.
    pub commits: usize,
    /// Included merges.
    pub merges: usize,
    /// Commits rejected by the expansion limits.
    pub over_bound: usize,
    /// Reason for an incomplete prefix.
    pub problem: Option<&'static str>,
    /// Total touches per raw path.
    pub counts: BTreeMap<String, usize>,
    /// Ordered joint counts with a changed source.
    pub pairs: BTreeMap<(String, String), usize>,
}

/// Counts tracked paths in at most 10,000 commits, stopping before an oversized commit.
pub fn history(c: &Comparison, n: usize) -> Result<History, Error> {
    if !(1..=10000).contains(&n) {
        return Err(failure("History needs 1 to 10000 commits"));
    }
    let mut next = Some(
        c.left
            .commit
            .ok_or_else(|| failure("History requires a commit"))?,
    );
    let mut h = History::default();
    let selected: BTreeSet<_> = c.changes.iter().map(|x| &x.name).collect();
    let repo = &c.reader.0;
    let shallow = repo.shallow_commits().map_err(git)?;
    let mut work = 0usize;
    let mut bytes = 0u64;
    let mut state = gix::diff::tree::State::default();
    for _ in 0..n {
        let Some(id) = next else { break };
        if shallow.as_ref().is_some_and(|ids| ids.contains(&id)) {
            h.problem = Some("shallow-history");
            break;
        }
        let commit = repo.find_commit(id).map_err(git)?;
        let mut parents = commit.parent_ids();
        next = parents.next().map(|p| p.detach());
        let right = commit.tree().map_err(git)?;
        let left = match next {
            Some(parent) => repo
                .find_commit(parent)
                .and_then(|c| c.tree())
                .map_err(git)?,
            None => repo.empty_tree(),
        };
        let mut changes = Paths::default();
        let diff = gix::diff::tree(
            gix::objs::TreeRefIter::from_bytes(&left.data, repo.object_hash()),
            gix::objs::TreeRefIter::from_bytes(&right.data, repo.object_hash()),
            &mut state,
            &repo.objects,
            &mut changes,
        );
        if matches!(diff, Err(gix::diff::tree::Error::Cancelled)) {
            h.problem = Some("history-limit");
            h.over_bound += 1;
            break;
        }
        diff.map_err(git)?;
        let paths = changes.paths;
        let sources: Vec<_> = paths.iter().filter(|p| selected.contains(*p)).collect();
        work += paths.len().saturating_mul(sources.len() + 1);
        let targets = paths.iter().map(|p| p.len() as u64).sum::<u64>();
        let keys = sources.iter().map(|p| p.len() as u64).sum::<u64>();
        bytes += targets * (1 + sources.len() as u64) + keys * paths.len() as u64;
        if paths.len() > 100_000 || work > 1_000_000 || bytes > 64 << 20 {
            h.over_bound += 1;
            h.problem = Some("history-limit");
            break;
        }
        h.commits += 1;
        h.merges += usize::from(parents.next().is_some());
        for p in &paths {
            *h.counts.entry(p.clone()).or_default() += 1;
            for &s in &sources {
                if s != p {
                    *h.pairs.entry((s.clone(), p.clone())).or_default() += 1
                }
            }
        }
    }
    Ok(h)
}

use gix::{
    bstr::BStr,
    diff::tree::{Recorder, Visit, visit},
};

/// Bound recursive expansion before admitting any counts from this commit.
#[derive(Default)]
struct Paths {
    recorder: Recorder,
    paths: BTreeSet<String>,
    bytes: usize,
    events: usize,
}

impl Visit for Paths {
    fn pop_front_tracked_path_and_set_current(&mut self) {
        self.recorder.pop_front_tracked_path_and_set_current()
    }
    fn push_back_tracked_path_component(&mut self, c: &BStr) {
        self.recorder.push_back_tracked_path_component(c)
    }
    fn push_path_component(&mut self, c: &BStr) {
        self.recorder.push_path_component(c)
    }
    fn pop_path_component(&mut self) {
        self.recorder.pop_path_component()
    }
    fn visit(&mut self, change: visit::Change) -> visit::Action {
        let path = self.recorder.path();
        self.events += 1;
        self.bytes += path.len();
        if self.events > 200_000 || self.bytes > 16 << 20 {
            return std::ops::ControlFlow::Break(());
        }
        if !change.entry_mode().is_tree() {
            self.paths.insert(name(path));
        }
        std::ops::ControlFlow::Continue(())
    }
}
