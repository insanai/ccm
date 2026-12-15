//! One bounded step of a first-parent walk, shared by history and evolution.
use super::*;
use gix::{
    ObjectId,
    bstr::BStr,
    diff::tree::{Recorder, State, Visit, visit},
};

/// A commit diffed against its first parent.
pub(super) struct Step {
    /// Committer time in seconds since the Unix epoch, 0 when unreadable.
    pub time: i64,
    /// Its first parent, the next commit of the walk.
    pub parent: Option<ObjectId>,
    /// Whether it has more than one parent.
    pub merge: bool,
}

/// Diffs commit `id` against its first parent (the empty tree for a root commit) and
/// passes every change with its path to `each`. Returns None when the diff exceeded the
/// expansion bounds: 200,000 events or 16 MiB of paths.
pub(super) fn step(
    repo: &gix::Repository,
    id: ObjectId,
    state: &mut State,
    each: impl FnMut(&BStr, visit::Change),
) -> Result<Option<Step>, Error> {
    let commit = repo.find_commit(id).map_err(git)?;
    let (parent, merge) = {
        let mut parents = commit.parent_ids();
        (parents.next().map(|p| p.detach()), parents.next().is_some())
    };
    let right = commit.tree().map_err(git)?;
    let left = match parent {
        Some(parent) => repo
            .find_commit(parent)
            .and_then(|c| c.tree())
            .map_err(git)?,
        None => repo.empty_tree(),
    };
    let mut visitor = Bounded {
        recorder: Recorder::default(),
        bytes: 0,
        events: 0,
        each,
    };
    let diff = gix::diff::tree(
        gix::objs::TreeRefIter::from_bytes(&left.data, repo.object_hash()),
        gix::objs::TreeRefIter::from_bytes(&right.data, repo.object_hash()),
        state,
        &repo.objects,
        &mut visitor,
    );
    if matches!(diff, Err(gix::diff::tree::Error::Cancelled)) {
        return Ok(None);
    }
    diff.map_err(git)?;
    Ok(Some(Step {
        time: commit.time().map_or(0, |t| t.seconds),
        parent,
        merge,
    }))
}

/// Bounds recursive expansion before admitting any change of a commit.
struct Bounded<F> {
    recorder: Recorder,
    bytes: usize,
    events: usize,
    each: F,
}

impl<F: FnMut(&BStr, visit::Change)> Visit for Bounded<F> {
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
        (self.each)(path, change);
        std::ops::ControlFlow::Continue(())
    }
}
