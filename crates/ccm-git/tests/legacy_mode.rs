//! Git still reads trees written with the legacy group-writable mode 100664 as regular files.
//! A dedicated test process, because the comparison resolves revisions in the current directory.
use ccm_git::{Revisions, compare};
use ccm_project::Options;
use std::{env, fs, process::Command};

fn git(args: &[&str]) -> String {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}

/// Decodes a hexadecimal object ID into its raw bytes for a tree entry.
fn raw_id(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn legacy_regular_file_mode_is_selected() {
    let root = env::temp_dir().join(format!("ccm-legacy-mode-{}", std::process::id()));
    let old = env::current_dir().unwrap();
    fs::create_dir(&root).unwrap();
    env::set_current_dir(&root).unwrap();
    git(&["init", "-q"]);
    fs::write("blob", "fn main() {}\n").unwrap();
    let blob = git(&["hash-object", "-w", "blob"]);
    // Modern Git never writes 100664, so we build the tree object by hand.
    let mut tree = b"100664 a.rs\0".to_vec();
    tree.extend(raw_id(&blob));
    fs::write("tree", tree).unwrap();
    let tree = git(&["hash-object", "-t", "tree", "-w", "--literally", "tree"]);
    let empty = git(&["hash-object", "-t", "tree", "-w", "/dev/null"]);
    let result = compare(Revisions::Pair(&empty, &tree), &Options::default()).unwrap();
    assert_eq!(result.right.report.files.len(), 1);
    assert_eq!(result.right.report.totals.code, 1);
    env::set_current_dir(old).unwrap();
    fs::remove_dir_all(root).unwrap();
}
