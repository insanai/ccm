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
        let mut paths = BTreeSet::new();
        let found = walk::step(repo, id, &mut state, |path, change| {
            if !change.entry_mode().is_tree() {
                paths.insert(name(path));
            }
        })?;
        let Some(found) = found else {
            h.problem = Some("history-limit");
            h.over_bound += 1;
            break;
        };
        next = found.parent;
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
        h.merges += usize::from(found.merge);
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
