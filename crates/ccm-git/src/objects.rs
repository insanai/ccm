//! Native read-only Gitoxide adapter. We never initialize a worktree filter pipeline.
use super::{Error, Options, Revisions, hex_digest, name};
use gix::{ObjectId, Repository};
use std::collections::BTreeMap;

pub(super) type Entries = BTreeMap<String, (u32, ObjectId)>;

pub(super) fn failure(message: impl Into<String>) -> Error {
    Error::new(
        "git-object",
        message,
        "Check revisions, deepen shallow history or supply missing objects locally.",
    )
}
pub(super) fn git(e: impl std::fmt::Display) -> Error {
    failure(e.to_string())
}

pub(super) struct Reader(pub Repository);

pub(super) struct Input {
    pub id: String,
    pub commit: Option<ObjectId>,
    pub entries: Entries,
}

impl Reader {
    pub fn open() -> Result<Self, Error> {
        let repo = gix::open::Options::isolated()
            .config_overrides([
                "core.useReplaceRefs=false",
                "core.commitGraph=false",
                "index.skipHash=false",
                "index.threads=1",
                "core.precomposeUnicode=false",
            ])
            .discover(".")
            .map_err(git)?;
        Ok(Self(repo))
    }

    pub fn blob(&self, id: &ObjectId, limit: u64) -> Result<Vec<u8>, Error> {
        let header = self.0.find_header(*id).map_err(git)?;
        if header.size() > limit {
            return Err(Error::new(
                "blob-limit",
                format!("Blob {id} exceeds {limit} bytes"),
                "Increase --max-file-bytes or narrow the selected source set.",
            ));
        }
        Ok(self.0.find_blob(*id).map_err(git)?.take_data())
    }

    fn revision(&self, s: &str) -> Result<(ObjectId, Option<ObjectId>), Error> {
        if s.is_empty() || s.contains([':', '\n', '\r']) || s.contains("..") || s.starts_with('-')
        {
            return Err(failure("Expected one revision name"));
        }
        let id = self.0.rev_parse_single(s).map_err(git)?;
        let object = id
            .object()
            .and_then(|o| o.peel_tags_to_end())
            .map_err(git)?;
        match object.kind {
            gix::object::Kind::Tree => Ok((object.id, None)),
            gix::object::Kind::Commit => {
                let c = object.try_into_commit().map_err(git)?;
                Ok((c.tree_id().map_err(git)?.detach(), Some(c.id)))
            }
            _ => Err(failure("Expected a commit or tree")),
        }
    }

    fn tree(
        &self,
        (tree, commit): (ObjectId, Option<ObjectId>),
        opt: &Options,
    ) -> Result<Input, Error> {
        let mut out = Entries::new();
        let mut stack = vec![(tree, Vec::<u8>::new(), 0)];
        let mut remaining = opt.max_files.saturating_mul(10);
        let mut path_bytes = 256usize << 20;
        while let Some((id, prefix, depth)) = stack.pop() {
            let tree = self.0.find_tree(id).map_err(git)?;
            for entry in tree.iter() {
                let e = entry.map_err(git)?;
                remaining = remaining
                    .checked_sub(1)
                    .ok_or_else(|| failure("Tree entry limit"))?;
                if depth >= opt.max_depth {
                    return Err(failure("Tree depth limit"));
                }
                let file: &[u8] = e.filename().as_ref();
                if matches!(file, b"" | b"." | b"..")
                    || file.contains(&b'/')
                    || file.eq_ignore_ascii_case(b".git")
                {
                    return Err(failure("Invalid tree component"));
                }
                path_bytes = path_bytes
                    .checked_sub(prefix.len() + file.len())
                    .ok_or_else(|| failure("Tree path budget exceeded"))?;
                let mut path = prefix.clone();
                path.extend_from_slice(file);
                if e.mode().is_tree() {
                    path.push(b'/');
                    stack.push((e.object_id(), path, depth + 1));
                } else if out
                    .insert(
                        name(&path),
                        (e.mode().normalized().value().into(), e.object_id()),
                    )
                    .is_some()
                {
                    return Err(failure("Duplicate tree path"));
                }
            }
        }
        Ok(Input {
            id: tree.to_string(),
            commit,
            entries: out,
        })
    }

    pub fn staged(&self, opt: &Options) -> Result<Input, Error> {
        let index = self.0.index_or_empty().map_err(git)?;
        if index.entries().len() > opt.max_files.saturating_mul(10) {
            return Err(failure("Index entry limit"));
        }
        let mut entries = Entries::new();
        let mut data = Vec::new();
        for e in index.entries() {
            if e.stage_raw() != 0 {
                return Err(failure("Unmerged index entries"));
            }
            if e.mode == gix::index::entry::Mode::DIR {
                return Err(failure("Expand the sparse index first"));
            }
            if e.flags.contains(gix::index::entry::Flags::INTENT_TO_ADD) {
                continue;
            }
            let path: &[u8] = e.path(&index).as_ref();
            if data.len() + path.len() + 37 > 256 << 20 {
                return Err(failure("Index path budget exceeded"));
            }
            data.extend_from_slice(path);
            data.push(0);
            data.extend_from_slice(&e.mode.bits().to_be_bytes());
            data.extend_from_slice(e.id.as_slice());
            if entries.insert(name(path), (e.mode.bits(), e.id)).is_some() {
                return Err(failure("Duplicate index path"));
            }
        }
        Ok(Input {
            id: format!("index:{}", hex_digest(&data)),
            commit: None,
            entries,
        })
    }

    pub fn inputs(&self, revs: Revisions<'_>, opt: &Options) -> Result<(Input, Input), Error> {
        match revs {
            Revisions::Pair(a, b) => {
                let (a, b) = (self.revision(a)?, self.revision(b)?);
                Ok((self.tree(a, opt)?, self.tree(b, opt)?))
            }
            Revisions::MergeBase(a, b) => {
                if self.0.is_shallow().map_err(git)? {
                    return Err(failure(
                        "Cannot certify a unique merge base with shallow history",
                    ));
                }
                let (_, a) = self.revision(a)?;
                let right = self.revision(b)?;
                let (Some(a), Some(b)) = (a, right.1) else {
                    return Err(failure("Merge base requires two commits"));
                };
                let bases = self.0.merge_bases_many(a, &[b]).map_err(git)?;
                let [base] = bases.as_slice() else {
                    return Err(failure("No unique merge base"));
                };
                let id = base.detach();
                let tree = self
                    .0
                    .find_commit(id)
                    .and_then(|c| c.tree_id())
                    .map_err(git)?
                    .detach();
                Ok((self.tree((tree, Some(id)), opt)?, self.tree(right, opt)?))
            }
            Revisions::Staged => {
                let left = if self.0.head().map_err(git)?.is_unborn() {
                    Input {
                        id: "empty".into(),
                        commit: None,
                        entries: Entries::new(),
                    }
                } else {
                    self.tree(self.revision("HEAD")?, opt)?
                };
                Ok((left, self.staged(opt)?))
            }
        }
    }
}
