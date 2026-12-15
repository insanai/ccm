//! Compare the same stored content with clean directories in a dedicated test process.
use ccm_git::{Revisions, compare, history};
use ccm_project::{Options, compare_reports, measure_paths};
use std::{env, fs, path::PathBuf, process::Command};

fn git(args: &[&str]) -> String {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "-c",
            "commit.gpgSign=false",
            "-c",
            "core.autocrlf=false",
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

fn setup() {
    git(&["init", "-q"]);
    fs::create_dir("src").unwrap();
    for (name, text) in [
        ("src/old.rs", "fn old() {}\r\n"),
        ("src/edit.rs", "a\nb\n"),
        ("gone.rs", "gone"),
        ("hidden.rs", "force-added"),
        ("local.rs", "exclude"),
        ("show.rs", "visible later"),
        (".gitignore", "hidden.rs\nshow.rs\n"),
    ] {
        fs::write(name, text).unwrap();
    }
    fs::write(".git/info/exclude", "local.rs\n").unwrap();
    git(&["add", "-f", "."]);
    git(&["commit", "-qm", "before"]);
    fs::rename("src/old.rs", "src/new.rs").unwrap();
    fs::write("src/edit.rs", "a\nc\nb\n").unwrap();
    fs::write("src/.gitignore", "").unwrap();
    fs::write(".gitignore", "hidden.rs\n").unwrap();
    fs::remove_file("gone.rs").unwrap();
    fs::write("binary.rs", [1, 0, 2]).unwrap();
    fs::write(
        "asset.rs",
        format!(
            "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize 42\n",
            "a".repeat(64)
        ),
    )
    .unwrap();
    git(&["add", "-f", "."]);
}

#[test]
fn parity() {
    let root = env::temp_dir().join(format!("ccm-parity-{}", std::process::id()));
    let before_path = format!("../ccm-before-{}", std::process::id());
    let old = env::current_dir().unwrap();
    fs::create_dir(&root).unwrap();
    env::set_current_dir(&root).unwrap();
    setup();
    let options = Options::default();
    let staged = compare(Revisions::Staged, &options).unwrap();
    git(&["commit", "-qm", "after"]);
    git(&["worktree", "add", "-q", "--detach", &before_path, "HEAD~1"]);
    let before = PathBuf::from(&before_path);
    let mut opt = options.clone();
    opt.exclude.push("local.rs".into());
    let a = measure_paths(&[before], &opt).unwrap();
    let b = measure_paths(&[PathBuf::from(".")], &options).unwrap();
    let expected = compare_reports(&a, &b, &options).unwrap();
    git(&["worktree", "remove", &before_path]);
    for algorithm in ["myers", "patience"] {
        git(&["config", "diff.algorithm", algorithm]);
        git(&[
            "config",
            "diff.renames",
            if algorithm == "myers" {
                "false"
            } else {
                "true"
            },
        ]);
        let result = compare(Revisions::MergeBase("HEAD~1", "HEAD"), &options).unwrap();
        assert_eq!(result.left.report.totals, a.totals);
        assert_eq!(result.right.report.totals, b.totals);
        assert_eq!(result.right.report.totals, staged.right.report.totals);
        assert_eq!(format!("{:?}", result.changes), format!("{expected:?}"));
        assert!(result.details.iter().any(|d| d.kind == "binary"));
        assert!(result.details.iter().any(|d| d.kind == "lfs-pointer"));
        assert!(
            result
                .details
                .iter()
                .any(|d| d.from.as_deref() == Some("src/old.rs"))
        );
        let h = history(&result, 5).unwrap();
        assert_eq!(h.commits, 1);
        assert_eq!(h.pairs[&("src/edit.rs".into(), "gone.rs".into())], 1);
    }
    // Two merges with the same incomparable parents have two best bases.
    let tree = git(&["rev-parse", "HEAD^{tree}"]);
    let branch = git(&["commit-tree", &tree, "-p", "HEAD~", "-m", "side"]);
    let merge = |a, b| git(&["commit-tree", &tree, "-p", a, "-p", b, "-m", "merge"]);
    let one = merge("HEAD", &branch);
    let two = merge(&branch, "HEAD");
    assert!(compare(Revisions::MergeBase(&one, &two), &options).is_err());
    let id = git(&["rev-parse", "HEAD:asset.rs"]);
    fs::remove_file(format!(".git/objects/{}/{}", &id[..2], &id[2..])).unwrap();
    assert!(compare(Revisions::Pair("HEAD~1", "HEAD"), &options).is_err());
    let mut filtered = options.clone();
    filtered.exclude.push("asset.rs".into());
    compare(Revisions::Pair("HEAD~1", "HEAD"), &filtered).unwrap();
    fs::write(".git/shallow", format!("{}\n", git(&["rev-parse", "HEAD"]))).unwrap();
    assert!(compare(Revisions::MergeBase("HEAD", "HEAD"), &options).is_err());
    env::set_current_dir(old).unwrap();
    fs::remove_dir_all(root).unwrap();
}
