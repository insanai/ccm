//! Selection of immutable repository entries without materializing a checkout.
use super::*;
use crate::scan::{WorkerReport, count, finish};
use std::collections::BTreeMap;

/// Measures a complete repository tree. Entries map slash-separated names to Git modes.
/// The reader supplies stored bytes, enforcing the given maximum before allocation.
/// Returns an error on invalid paths, unreadable objects or exhausted traversal budgets.
pub fn measure_tree(
    entries: &BTreeMap<String, u32>,
    exclude: &[u8],
    options: &Options,
    mut read: impl FnMut(&str, u64) -> Result<Vec<u8>, Error>,
) -> Result<Report, Error> {
    let mut walker = Walker::new(options, false);
    let mut counts = WorkerReport::new();
    let mut directories = BTreeMap::new();
    let mut remaining = options.max_total_bytes;
    // Match the excluded .git entry of a clean checkout.
    walker.report.ignored_entries = usize::from(options.default_exclusions);
    for (name, &mode) in entries {
        if name.split('/').any(|part| matches!(part, "" | "." | ".."))
            || (cfg!(windows) && name.contains(['\\', ':']))
        {
            return Err(limit("Invalid repository path"));
        }
        let path = Path::new(name);
        if path.components().count() > options.max_depth {
            return Err(limit("Tree depth exceeded"));
        }
        let parent = path.parent().unwrap_or(Path::new(""));
        let Some((rules, _)) =
            walker.tree_rules(parent, &mut directories, entries, exclude, &mut read)?
        else {
            continue;
        };
        if walker.excluded(
            path.file_name().and_then(|x| x.to_str()).unwrap_or(""),
            path,
        ) || rules.excluded(path, false, &mut walker.budget)?
        {
            walker.report.ignored_entries += 1;
            continue;
        }
        if mode == 0o120000 {
            walker.report.skipped_symlinks += 1;
            continue;
        }
        if mode != 0o100644 && mode != 0o100755 {
            continue;
        }
        let mut loaded = None;
        let Some(language) = walker.policy(path, |_| {
            let bytes = read(name, options.max_file_bytes)?;
            let header = bytes[..bytes.len().min(4096)].to_vec();
            loaded = Some(bytes);
            Ok(header)
        })?
        else {
            continue;
        };
        let bytes = match loaded {
            Some(bytes) => bytes,
            None => read(name, options.max_file_bytes.min(remaining))?,
        };
        remaining = remaining
            .checked_sub(bytes.len() as u64)
            .ok_or_else(|| limit("Snapshot byte budget exceeded"))?;
        count(
            SelectedFile {
                name: name.clone(),
                path: PathBuf::new(),
                language,
            },
            &mut counts,
            &bytes,
            options,
            (bytes.len() as u64, None),
        )?;
    }
    Ok(finish(walker.report, [counts]))
}

type Scope = Option<(Arc<Rules>, bool)>;

impl Walker<'_> {
    fn tree_rules(
        &mut self,
        dir: &Path,
        cache: &mut BTreeMap<PathBuf, Scope>,
        entries: &BTreeMap<String, u32>,
        exclude: &[u8],
        read: &mut impl FnMut(&str, u64) -> Result<Vec<u8>, Error>,
    ) -> Result<Scope, Error> {
        if let Some(scope) = cache.get(dir) {
            return Ok(scope.clone());
        }
        let parent = if let Some(up) = dir.parent() {
            let Some((rules, governed)) = self.tree_rules(up, cache, entries, exclude, read)?
            else {
                return Ok(None);
            };
            let name = dir.file_name().and_then(|x| x.to_str()).unwrap_or("");
            if self.excluded(name, dir)
                || rules.excluded(dir, true, &mut self.budget)?
                || (!governed && self.options.default_exclusions && is_output_directory(name))
            {
                self.report.ignored_entries += 1;
                cache.insert(dir.into(), None);
                return Ok(None);
            }
            rules
        } else {
            Arc::default()
        };
        let mut files = Vec::new();
        if self.options.respect_ignore {
            if dir.as_os_str().is_empty() {
                files.push((PathBuf::from(".git/info/exclude"), exclude.to_vec()));
            }
            for file in [".gitignore", ".ignore", ".ccmignore"] {
                let path = dir.join(file);
                let key = path.to_string_lossy();
                let key = if cfg!(windows) {
                    key.replace('\\', "/")
                } else {
                    key.into_owned()
                };
                if matches!(entries.get(&key), Some(0o100644 | 0o100755)) {
                    files.push((path, read(&key, 256 * 1024)?));
                }
            }
        }
        let scope = Some((
            Rules::from_bytes(dir, parent, &mut self.budget, &files)?,
            self.options.respect_ignore,
        ));
        cache.insert(dir.into(), scope.clone());
        Ok(scope)
    }
}
