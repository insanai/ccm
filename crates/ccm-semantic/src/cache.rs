//! A per-repository, expendable vector cache. No source text is persisted.
use ccm_digest::hex_digest;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SERIAL: AtomicU64 = AtomicU64::new(0);
const MAX_ENTRIES: usize = 16384;

pub(super) struct Cache(Option<PathBuf>, usize);

impl Cache {
    pub fn new(root: Option<PathBuf>) -> Self {
        let path = root.filter(|p| {
            // The caller checks the directories above; they may legitimately be links.
            if p.is_symlink() {
                return false;
            }
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.recursive(true).create(p).is_ok()
        });
        Self(path, 0)
    }

    pub fn get(&self, key: &str, width: usize) -> Option<Vec<f32>> {
        let path = self.0.as_ref()?.join(key);
        if path.is_symlink() || !path.is_file() {
            return None;
        }
        let file = File::open(&path).ok()?;
        let mut data = Vec::new();
        let size = width * 4 + 64;
        (&file).take(size as u64 + 1).read_to_end(&mut data).ok()?;
        if data.len() != size {
            return None;
        }
        let (hash, values) = data.split_at(64);
        if hash != digest(key, values).as_bytes() {
            return None;
        }
        let _ = file.set_modified(std::time::SystemTime::now());
        let row = values
            .as_chunks::<4>()
            .0
            .iter()
            .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
            .collect();
        ccm_ai::validate(std::slice::from_ref(&row), 1, width).ok()?;
        Some(row)
    }

    pub fn put(&mut self, key: &str, row: &[f32]) {
        let Some(dir) = &self.0 else { return };
        self.1 += 1;
        if self.1.is_multiple_of(1024) {
            self.prune();
        }
        let id = SERIAL.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!(".{}-{id}", std::process::id()));
        let Ok(mut f) = File::create_new(&temp) else {
            return;
        };
        let data = row.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
        let result = f
            .write_all(digest(key, &data).as_bytes())
            .and_then(|_| f.write_all(&data));
        drop(f);
        if result.is_err() || fs::rename(&temp, dir.join(key)).is_err() {
            let _ = fs::remove_file(temp);
        }
    }
}

impl Drop for Cache {
    fn drop(&mut self) {
        self.prune();
    }
}

impl Cache {
    fn prune(&self) {
        let Some(dir) = &self.0 else { return };
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut times = Vec::new();
        for entry in entries.flatten() {
            let key = entry.file_name();
            let Some(key) = key.to_str() else { continue };
            if key.starts_with('.') {
                remove_abandoned(&entry);
                continue;
            }
            if key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit()) {
                times.push((
                    entry.metadata().and_then(|m| m.modified()).ok(),
                    entry.path(),
                ));
            }
        }
        times.sort_unstable();
        let excess = times.len().saturating_sub(MAX_ENTRIES);
        for (_, path) in times.into_iter().take(excess) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Removes a temporary entry that a crashed run left behind. A live writer renames its
/// file within moments, so an hour-old temporary file has no owner.
fn remove_abandoned(entry: &fs::DirEntry) {
    let age = entry
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if age.is_some_and(|age| age.as_secs() > 3600) {
        let _ = fs::remove_file(entry.path());
    }
}

fn digest(key: &str, values: &[u8]) -> String {
    hex_digest(&[key.as_bytes(), values].concat())
}
