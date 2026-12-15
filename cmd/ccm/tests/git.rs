//! End-to-end Git comparisons must run without an installed Git command.
#![cfg(feature = "git")]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Repo(PathBuf);
impl Repo {
    fn new(hash: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ccm-native-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let repo = Self(dir);
        repo.git(&["init", "-q", &format!("--object-format={hash}")]);
        repo
    }
    fn git(&self, words: &[&str]) {
        let out = Command::new("git")
            .current_dir(&self.0)
            .args([
                "-c",
                "user.name=CCM",
                "-c",
                "user.email=test@example.org",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.autocrlf=false",
            ])
            .args(words)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    fn diff(&self, words: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ccm"))
            .current_dir(&self.0)
            .env("PATH", "")
            .env("XDG_DATA_HOME", &self.0)
            .args(["diff", "--json"])
            .args(words)
            .output()
            .unwrap()
    }
    fn commit(&self, text: &str) {
        fs::write(self.0.join("parser.rs"), text).unwrap();
        self.git(&["add", "parser.rs"]);
        self.git(&["commit", "-qm", "snapshot"]);
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn native_staged_history_and_lexical_edits() {
    for format in ["sha1", "sha256"] {
        let r = Repo::new(format);
        fs::write(r.0.join("parser.rs"), "initial").unwrap();
        r.git(&["add", "."]);
        let out = r.diff(&["--staged"]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        r.commit("/*\nbefore\n*/\n");
        r.commit("/*\nafter\n*/\n");
        r.git(&["config", "core.fsmonitor", "bad-command"]);
        r.git(&["config", "diff.external", "bad-command"]);
        let out = r.diff(&["HEAD~1...HEAD", "--history", "4"]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains(&format!(r#""object_format":"{format}""#)));
        assert!(text.contains(r#""code_comment_blank":[[0, 1, 0], [0, 1, 0]]"#));
        assert!(text.contains(r#""commits":1"#));
        assert!(text.contains(r#""hunks":[[0, 3, 0, 3]]"#));
    }
}

#[test]
fn optional_failure_preserves_baseline_and_pending_precedence() {
    let r = Repo::new("sha1");
    r.commit("fn a() {}");
    r.commit("fn b() {}");
    let clean = r.diff(&["HEAD~", "HEAD"]);
    let missing = r.diff(&["HEAD~", "HEAD", "--semantic"]);
    assert_eq!(missing.status.code(), Some(4));
    #[cfg(feature = "semantic")]
    assert!(String::from_utf8_lossy(&missing.stdout).contains("\"model-install\""));
    #[cfg(not(feature = "semantic"))]
    assert!(String::from_utf8_lossy(&missing.stdout).contains("\"feature-disabled\""));
    let baseline = |o: Output| {
        String::from_utf8(o.stdout)
            .unwrap()
            .split_once("\"baseline\":")
            .unwrap()
            .1
            .to_owned()
    };
    assert_eq!(baseline(clean), baseline(missing));
    fs::write(
        r.0.join("model.ccm"),
        include_str!("../../../examples/checkout.ccm"),
    )
    .unwrap();
    let out = r.diff(&[
        "HEAD~",
        "HEAD",
        "--semantic",
        "--model",
        "model.ccm",
        "--changed",
        "pricing",
        "--fail-on-pending",
    ]);
    assert_eq!(
        out.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains(r#""status":"failed""#)
    );
    for extra in [
        "--format=csv",
        "--history=0",
        "--evolution=0",
        "--max-files=0",
        "--max-total-bytes=1",
        "--max-file-bytes=1",
    ] {
        assert_eq!(
            r.diff(&["HEAD~", "HEAD", extra]).status.code(),
            Some(1),
            "{extra}"
        );
    }
}

#[test]
fn staged_conflict_and_edit_limit() {
    let r = Repo::new("sha1");
    r.commit("old\n");
    r.git(&["branch", "other"]);
    r.commit(&"new\n".repeat(1100));
    r.git(&["branch", "second"]);
    let limited = r.diff(&["HEAD~", "HEAD"]);
    assert_eq!(limited.status.code(), Some(4));
    assert!(
        String::from_utf8(limited.stdout)
            .unwrap()
            .contains("edit-limit")
    );
    r.git(&["checkout", "-q", "other"]);
    r.commit("conflicting\n");
    let merge = Command::new("git")
        .current_dir(&r.0)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "merge",
            "-q",
            "second",
        ])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    assert_eq!(r.diff(&["--staged"]).status.code(), Some(1));
}

/// Runs Git with `input` on standard input and returns its standard output.
#[cfg(unix)]
fn git_with_input(dir: &std::path::Path, words: &[&str], input: &[u8]) -> Vec<u8> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new("git")
        .current_dir(dir)
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    out.stdout
}

#[cfg(unix)]
#[test]
fn byte_names_keep_their_extension_and_cannot_alias_literal_tags() {
    let r = Repo::new("sha1");
    // APFS refuses a name that is not UTF-8, so we stage the entry without a working file.
    let blob = git_with_input(&r.0, &["hash-object", "-w", "--stdin"], b"let x = 1;");
    let mut entry = b"100644 ".to_vec();
    entry.extend_from_slice(blob.trim_ascii());
    entry.extend_from_slice(b"\t\xff.rs\n");
    git_with_input(&r.0, &["update-index", "--add", "--index-info"], &entry);
    fs::write(r.0.join("@ccm-hex-ff2e7273.rs"), "let y = 2;").unwrap();
    r.git(&["add", "@ccm-hex-ff2e7273.rs"]);
    let out = r.diff(&["--staged"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains(r#""path":{"hex":"ff2e7273"},"kind":"text""#));
    assert!(text.contains(r#""path":"@ccm-hex-ff2e7273.rs","kind":"text""#));
}

#[test]
fn a_mode_change_on_a_counted_file_is_metadata() {
    let r = Repo::new("sha1");
    r.commit("fn main() {}\n");
    r.git(&["update-index", "--chmod=+x", "parser.rs"]);
    r.git(&["commit", "-qm", "executable"]);
    let out = r.diff(&["HEAD~", "HEAD"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains(r#""kind":"metadata""#), "{text}");
    assert!(!text.contains("unselected"), "{text}");
}

#[test]
fn evolution_quality_and_html_report() {
    let r = Repo::new("sha1");
    let body = |name: &str| {
        format!("fn main() {{\n    let {name} = compute_value();\n    report({name});\n}}\n")
    };
    r.commit(&body("count"));
    r.commit(&body("total"));
    r.commit(&body("count"));
    let out = r.diff(&["HEAD~", "HEAD", "--evolution", "10", "--quality"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains(r#""policy":"evolution-v1""#), "{text}");
    assert!(text.contains(r#""renames":2,"reversals":1"#), "{text}");
    assert!(
        text.contains(r#""examples":[["total","count"],["count","total"]]"#),
        "{text}"
    );
    assert!(text.contains(r#""policy":"quality-v1""#), "{text}");
    assert!(text.contains(r#""policy":"evidence-v1""#), "{text}");
    assert!(text.contains(r#"[["parser.rs","#), "{text}");

    let plain = String::from_utf8(r.diff(&["HEAD~", "HEAD"]).stdout).unwrap();
    let (envelope, baseline) = text.split_once("\"baseline\":").unwrap();
    assert!(envelope.contains("\"attention\":") && envelope.contains("\"quality\":"));
    assert_eq!(baseline, plain.split_once("\"baseline\":").unwrap().1);
    assert!(!baseline.contains("\"attention\":"));

    let summary = r.diff(&["HEAD~", "HEAD", "--evolution", "10", "--html"]);
    let page = String::from_utf8(summary.stdout).unwrap();
    assert_eq!(summary.status.code(), Some(0));
    assert!(page.contains("Summary report") && page.contains(r#""evolution":{"status""#));
    let detailed = r.diff(&["HEAD~", "HEAD", "--html", "--technical"]);
    assert!(
        String::from_utf8(detailed.stdout)
            .unwrap()
            .contains("Detailed report")
    );
}
