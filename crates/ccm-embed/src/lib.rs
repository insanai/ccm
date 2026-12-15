//! Verified installation of an immutable, pinned text encoder.
use ccm_core::Error;
use ccm_digest::hex_digest;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Built-in catalog identifier.
pub const MODEL: &str = "embeddinggemma-2";
/// Pinned Hugging Face revision.
pub const REVISION: &str = "f9972ac22e696a105c482202646979e33e4b5a1e";
/// Model card declaration and linked terms.
pub const LICENSE: &str = "Apache-2.0 (model card). See https://ai.google.dev/gemma/terms";

struct Asset(&'static str, u64, &'static str);
const FILES: &[Asset] = &[
    Asset(
        "tokenizer.json",
        32170510,
        "4d777ef5bdc1aa36227abdfb77c3e49e7b9c892d16e1b6bda41c393504828be4",
    ),
    Asset(
        "config.json",
        4455,
        "b8f1e9931b57fbc054acdb445c41765d55b0074c58d145fa82839941ad1b5bb3",
    ),
    Asset(
        "model.safetensors",
        1488915288,
        "197a32965d4b1105faf060417baa899e193fb73cd401f42ec9295234d5553d79",
    ),
];

fn problem(e: impl std::fmt::Display) -> Error {
    Error::new(
        "model-install",
        e.to_string(),
        "Run ccm model install embeddinggemma-2 with writable local storage.",
    )
}

/// Resolves the user's data or cache directory independently of any repository.
pub fn storage(cache: bool) -> Result<PathBuf, Error> {
    let var = if cache {
        "XDG_CACHE_HOME"
    } else {
        "XDG_DATA_HOME"
    };
    let root = std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(if cache { ".cache" } else { ".local/share" }))
        })
        .filter(|p| p.is_absolute())
        .ok_or_else(|| problem("Missing user storage directory"))?;
    Ok(root.join("ccm"))
}

/// Refuses a symbolic link at `path` or at any ancestor inside `store`, the `ccm` directory.
///
/// The user chooses the directories above `store`, and a system may link them, as macOS
/// links `/var` to `/private/var`. We therefore trust them and check only what CCM creates.
/// A path outside `store` is checked in full.
pub fn refuse_links(store: &Path, path: &Path) -> Result<(), Error> {
    let owned = path.starts_with(store);
    for p in path.ancestors() {
        if owned && !p.starts_with(store) {
            break;
        }
        match p.symlink_metadata() {
            Ok(m) if m.is_symlink() => {
                return Err(problem("Refusing a symbolic link in model storage"));
            }
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(problem(e)),
            _ => {}
        }
    }
    Ok(())
}

fn asset_file(store: &Path, path: &Path, asset: &Asset) -> Result<File, Error> {
    refuse_links(store, path)?;
    let file = File::open(path).map_err(problem)?;
    let info = file.metadata().map_err(problem)?;
    if !info.is_file() || info.len() != asset.1 {
        return Err(problem("Model asset length mismatch"));
    }
    Ok(file)
}

fn verify(store: &Path, path: &Path, asset: &Asset) -> Result<(), Error> {
    let file = asset_file(store, path, asset)?;
    let digest = ccm_digest::digest_reader(file.take(asset.1 + 1)).map_err(problem)?;
    if digest != asset.2 {
        return Err(problem(format!("Invalid digest for {}", asset.0)));
    }
    Ok(())
}

fn load(store: &Path, dir: &Path, asset: &Asset) -> Result<Vec<u8>, Error> {
    let file = asset_file(store, &dir.join(asset.0), asset)?;
    let mut data = Vec::new();
    data.try_reserve_exact(asset.1 as usize + 1)
        .map_err(problem)?;
    file.take(asset.1 + 1)
        .read_to_end(&mut data)
        .map_err(problem)?;
    if data.len() as u64 != asset.1 || hex_digest(&data) != asset.2 {
        return Err(problem(format!("Invalid digest for {}", asset.0)));
    }
    Ok(data)
}

/// Returns the data store for a known model; the model itself lives in `models/MODEL` below it.
fn store(model: &str) -> Result<PathBuf, Error> {
    if model != MODEL {
        return Err(problem("Unknown embedding model"));
    }
    storage(false)
}

fn model_root(store: &Path) -> PathBuf {
    store.join("models").join(MODEL)
}

/// Immutable model revision pinned by the built-in catalog.
pub struct Installed {
    store: PathBuf,
    dir: PathBuf,
}

impl Installed {
    /// Validates the configuration and required files without loading tensor data.
    pub fn open(model: &str) -> Result<Self, Error> {
        let store = store(model)?;
        let dir = model_root(&store).join(REVISION);
        verify(&store, &dir.join(FILES[1].0), &FILES[1])?;
        asset_file(&store, &dir.join(FILES[2].0), &FILES[2])?;
        Ok(Self { store, dir })
    }

    /// Reads and verifies the tokenizer before decoding.
    pub fn tokenizer(&self) -> Result<Vec<u8>, Error> {
        load(&self.store, &self.dir, &FILES[0])
    }

    /// Reads and verifies the checkpoint before decoding.
    pub fn weights(&self) -> Result<Vec<u8>, Error> {
        load(&self.store, &self.dir, &FILES[2])
    }
}

fn download(file: &Asset, path: &Path) -> Result<(), Error> {
    let url = format!(
        "https://huggingface.co/google/embeddinggemma-2/resolve/{REVISION}/{}",
        file.0
    );
    let mut dest = File::create_new(path).map_err(problem)?;
    let mut child = Command::new("curl")
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "30",
            // Abort a stalled transfer instead of capping the total time of a slow link.
            "--speed-limit",
            "1024",
            "--speed-time",
            "120",
            &url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| problem(format!("Could not run curl: {e}")))?;
    let pipe = child
        .stdout
        .take()
        .ok_or_else(|| problem("Missing download stream"))?;
    let copied = io::copy(&mut pipe.take(file.1 + 1), &mut dest);
    if !matches!(copied, Ok(n) if n == file.1) {
        let _ = child.kill();
    }
    // curl -sS writes only a short error line, so reading it after the body cannot block.
    let mut reason = String::new();
    if let Some(stderr) = child.stderr.take() {
        let _ = stderr.take(4096).read_to_string(&mut reason);
    }
    if !child.wait().map_err(problem)?.success() || copied.map_err(problem)? != file.1 {
        let reason = reason.trim();
        return Err(problem(if reason.is_empty() {
            format!("Incomplete download of {}", file.0)
        } else {
            format!("Incomplete download of {}: {reason}", file.0)
        }));
    }
    dest.sync_all().map_err(problem)
}

/// Downloads only the requested built-in model and publishes the entire revision atomically.
pub fn install(model: &str) -> Result<PathBuf, Error> {
    publish(&store(model)?, FILES, download)
}

fn publish(
    store: &Path,
    files: &[Asset],
    fetch: impl Fn(&Asset, &Path) -> Result<(), Error>,
) -> Result<PathBuf, Error> {
    let root = &model_root(store);
    refuse_links(store, root)?;
    fs::create_dir_all(root).map_err(problem)?;
    let lock = root.join("install.lock");
    refuse_links(store, &lock)?;
    let guard = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock)
        .map_err(problem)?;
    guard.try_lock().map_err(problem)?;
    let dest = root.join(REVISION);
    refuse_links(store, &dest)?;
    if dest.is_dir()
        && files
            .iter()
            .all(|f| verify(store, &dest.join(f.0), f).is_ok())
    {
        return Ok(dest);
    }
    let temp = root.join("staging");
    refuse_links(store, &temp)?;
    if temp.exists() {
        fs::remove_dir_all(&temp).map_err(problem)?;
    }
    fs::create_dir(&temp).map_err(problem)?;
    for f in files {
        let path = temp.join(f.0);
        fetch(f, &path)?;
        verify(store, &path, f)?;
    }
    // Preserve damaged data for diagnosis. A failed download never moves it.
    if dest.is_dir() {
        let damaged = root.join(format!("{REVISION}.corrupt"));
        refuse_links(store, &damaged)?;
        if damaged.exists() {
            return Err(problem(format!(
                "Move {} aside before repair",
                damaged.display()
            )));
        }
        fs::rename(&dest, &damaged).map_err(problem)?;
        if let Err(error) = fs::rename(temp, &dest) {
            fs::rename(damaged, &dest).map_err(problem)?;
            return Err(problem(error));
        }
    } else {
        fs::rename(temp, &dest).map_err(problem)?;
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ccm-{name}-{}", std::process::id()))
    }

    #[test]
    fn interruption_corruption_retry_and_offline() {
        let store = temp_store("install");
        let files = &[Asset(
            "data",
            3,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )];
        let dest = model_root(&store).join(REVISION);
        assert!(publish(&store, files, |_, _| Err(problem("interrupted"))).is_err());
        assert!(publish(&store, files, |_, p| fs::write(p, b"bad").map_err(problem)).is_err());
        assert!(!dest.exists());
        publish(&store, files, |_, p| fs::write(p, b"abc").map_err(problem)).unwrap();
        publish(&store, files, |_, _| panic!("offline")).unwrap();
        let data = dest.join("data");
        fs::write(&data, b"bad").unwrap();
        assert!(publish(&store, files, |_, _| Err(problem("offline"))).is_err());
        assert_eq!(fs::read(&data).unwrap(), b"bad");
        publish(&store, files, |_, p| fs::write(p, b"abc").map_err(problem)).unwrap();
        assert_eq!(fs::read(data).unwrap(), b"abc");
        fs::remove_dir_all(store).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_above_the_store_are_trusted_and_links_inside_are_refused() {
        let base = temp_store("links");
        let real = base.join("real");
        fs::create_dir_all(real.join("ccm/elsewhere")).unwrap();
        std::os::unix::fs::symlink(&real, base.join("home")).unwrap();
        let store = base.join("home/ccm");
        assert!(refuse_links(&store, &store.join("models/x")).is_ok());
        std::os::unix::fs::symlink(real.join("ccm/elsewhere"), real.join("ccm/models")).unwrap();
        assert!(refuse_links(&store, &store.join("models/x")).is_err());
        assert!(refuse_links(&store, &store).is_ok());
        fs::remove_dir_all(base).unwrap();
    }
}
