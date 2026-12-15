//! Language families and the API rules that apply to each.

use crate::Hit;
use crate::checks;
use crate::matchers::{Call, Needle, bare, call, find_needle, find_setting};

/// A group of languages that share API rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    /// C, C++, Objective C and their headers.
    C,
    /// Python and Cython.
    Python,
    /// JavaScript, TypeScript and components that embed them.
    Script,
    /// Rust.
    Rust,
    /// Go.
    Go,
    /// Java and Kotlin.
    Jvm,
    /// PHP.
    Php,
    /// Ruby.
    Ruby,
    /// POSIX shells and build files whose recipes are shell commands.
    Shell,
    /// C#, which gets only the SQL rule.
    CSharp,
    /// Every other language, which gets only the secret rules.
    Other,
}

/// Maps a CCM language name to its family.
pub(crate) fn family_of(language: &str) -> Family {
    match language {
        "C" | "C++" | "C Header" | "C++ Header" | "C/C++ Header" | "Objective C"
        | "Objective C++" | "Objective-C" | "Objective-C++" | "Cuda" | "CUDA" => Family::C,
        "Python" | "Cython" => Family::Python,
        "JavaScript" | "TypeScript" | "JSX" | "TSX" | "TypeScript types"
        | "TypeScript Typings" | "Glimmer JavaScript" | "Glimmer TypeScript" | "Vue"
        | "Vuejs Component" | "Svelte" | "Astro" => Family::Script,
        "Rust" => Family::Rust,
        "Go" => Family::Go,
        "Java" | "Kotlin" => Family::Jvm,
        "PHP" => Family::Php,
        "Ruby" => Family::Ruby,
        "Shell" | "BASH" | "Bourne Again Shell" | "Bourne Shell" | "Zsh" | "zsh"
        | "Korn Shell" | "Fish" | "Fish Shell" | "C Shell" | "Dockerfile" | "Makefile" => {
            Family::Shell
        }
        "C#" => Family::CSharp,
        _ => Family::Other,
    }
}

/// Returns a Ruby needle, which may be called without parentheses.
const fn ruby(text: &'static str, rule: &'static str) -> Needle {
    Needle {
        text,
        rule,
        call: Call::ParenOrArgument,
        member_ok: false,
    }
}

/// Returns a needle that may end a longer member path and must be called.
const fn member_call(text: &'static str, rule: &'static str) -> Needle {
    Needle {
        text,
        rule,
        call: Call::Paren,
        member_ok: true,
    }
}

/// Returns a needle that may end a longer member path and needs no call.
const fn member(text: &'static str, rule: &'static str) -> Needle {
    Needle {
        text,
        rule,
        call: Call::Bare,
        member_ok: true,
    }
}

const C_NEEDLES: [Needle; 10] = [
    call("gets", "c-gets"),
    call("strcpy", "c-strcpy"),
    call("strcat", "c-strcat"),
    call("sprintf", "c-sprintf"),
    call("vsprintf", "c-vsprintf"),
    call("system", "c-system"),
    call("popen", "c-popen"),
    call("mktemp", "c-mktemp"),
    call("tmpnam", "c-tmpnam"),
    call("alloca", "c-alloca"),
];

const PYTHON_NEEDLES: [Needle; 13] = [
    call("eval", "py-eval"),
    call("exec", "py-exec"),
    call("pickle.load", "py-pickle"),
    call("pickle.loads", "py-pickle"),
    call("marshal.load", "py-marshal"),
    call("marshal.loads", "py-marshal"),
    call("shelve.open", "py-shelve"),
    call("yaml.load", "py-yaml-load"),
    call("os.system", "py-os-system"),
    call("os.popen", "py-os-popen"),
    call("tempfile.mktemp", "py-mktemp"),
    call("hashlib.md5", "py-weak-hash"),
    call("hashlib.sha1", "py-weak-hash"),
];

const SCRIPT_NEEDLES: [Needle; 4] = [
    call("eval", "js-eval"),
    member_call("document.write", "js-document-write"),
    member_call("document.writeln", "js-document-write"),
    bare("dangerouslySetInnerHTML", "js-dangerous-html"),
];

const RUST_NEEDLES: [Needle; 1] = [member("mem::transmute", "rust-transmute")];

const GO_NEEDLES: [Needle; 5] = [
    call("md5.New", "go-weak-hash"),
    call("md5.Sum", "go-weak-hash"),
    call("sha1.New", "go-weak-hash"),
    call("sha1.Sum", "go-weak-hash"),
    bare("unsafe.Pointer", "go-unsafe-pointer"),
];

const JVM_NEEDLES: [Needle; 2] = [
    member_call("Runtime.getRuntime().exec", "jvm-runtime-exec"),
    member("ObjectInputStream", "jvm-object-input-stream"),
];

const PHP_NEEDLES: [Needle; 9] = [
    call("eval", "php-eval"),
    call("system", "php-command"),
    call("exec", "php-command"),
    call("shell_exec", "php-command"),
    call("passthru", "php-command"),
    call("proc_open", "php-command"),
    call("unserialize", "php-unserialize"),
    call("md5", "php-weak-hash"),
    call("sha1", "php-weak-hash"),
];

const RUBY_NEEDLES: [Needle; 4] = [
    ruby("eval", "rb-eval"),
    ruby("system", "rb-system"),
    ruby("Marshal.load", "rb-marshal-load"),
    ruby("YAML.load", "rb-yaml-load"),
];

/// Runs the API rules of `family` over one code line.
///
/// `lower` is `line` in ASCII lowercase, with the same byte offsets.
pub(crate) fn scan_line(family: Family, line: &[u8], lower: &[u8], hits: &mut Vec<Hit>) {
    match family {
        Family::C => needles(line, &C_NEEDLES, hits),
        Family::Python => {
            needles(line, &PYTHON_NEEDLES, hits);
            setting(line, "shell", "True", "py-shell-true", "shell=True", hits);
            setting(
                line,
                "verify",
                "False",
                "py-verify-false",
                "verify=False",
                hits,
            );
        }
        Family::Script => {
            needles(line, &SCRIPT_NEEDLES, hits);
            checks::new_function(line, hits);
            checks::markup_assignment(line, hits);
            checks::child_process_exec(line, hits);
            checks::script_weak_hash(line, hits);
            let label = "rejectUnauthorized: false";
            setting(
                line,
                "rejectUnauthorized",
                "false",
                "js-tls-unverified",
                label,
                hits,
            );
        }
        Family::Rust => {
            needles(line, &RUST_NEEDLES, hits);
            checks::rust_unsafe(line, hits);
        }
        Family::Go => {
            needles(line, &GO_NEEDLES, hits);
            checks::go_shell_command(line, hits);
            let label = "InsecureSkipVerify: true";
            setting(
                line,
                "InsecureSkipVerify",
                "true",
                "go-tls-insecure",
                label,
                hits,
            );
        }
        Family::Jvm => {
            needles(line, &JVM_NEEDLES, hits);
            checks::jvm_weak_hash(line, hits);
        }
        Family::Php => needles(line, &PHP_NEEDLES, hits),
        Family::Ruby => needles(line, &RUBY_NEEDLES, hits),
        Family::Shell => checks::download_piped_to_shell(line, hits),
        Family::CSharp | Family::Other => {}
    }
    if builds_sql(family) {
        checks::sql_string_building(lower, hits);
    }
}

/// Tells whether the SQL heuristic applies to `family`.
fn builds_sql(family: Family) -> bool {
    matches!(
        family,
        Family::Python
            | Family::Script
            | Family::Jvm
            | Family::CSharp
            | Family::Php
            | Family::Go
            | Family::Ruby
    )
}

/// Reports the first match of each needle.
fn needles(line: &[u8], table: &[Needle], hits: &mut Vec<Hit>) {
    for needle in table {
        if let Some(column) = find_needle(line, needle) {
            hits.push(Hit {
                rule: needle.rule,
                column,
                label: needle.text,
            });
        }
    }
}

/// Reports a setting such as `shell=True`.
fn setting(
    line: &[u8],
    key: &str,
    value: &str,
    rule: &'static str,
    label: &'static str,
    hits: &mut Vec<Hit>,
) {
    if let Some(column) = find_setting(line, key, value) {
        hits.push(Hit {
            rule,
            column,
            label,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_join_their_families() {
        assert_eq!(family_of("C Header"), Family::C);
        assert_eq!(family_of("Objective C++"), Family::C);
        assert_eq!(family_of("TypeScript"), Family::Script);
        assert_eq!(family_of("JSX"), Family::Script);
        assert_eq!(family_of("Kotlin"), Family::Jvm);
        assert_eq!(family_of("BASH"), Family::Shell);
        assert_eq!(family_of("Markdown"), Family::Other);
    }
}
