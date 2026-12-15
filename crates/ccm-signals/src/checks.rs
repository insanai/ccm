//! API rules that need more than a name match.

use crate::Hit;
use crate::matchers::{
    Call, Needle, contains, ends_token, find_from, find_needle, first_string_argument,
    occurrences, run_length, skip_bin_directory, skip_spaces, starts_token, word_at,
};

/// Reports JavaScript `new Function`.
pub(crate) fn new_function(line: &[u8], hits: &mut Vec<Hit>) {
    let found = occurrences(line, b"new").find(|&at| {
        let gap = at + 3;
        let name = skip_spaces(line, gap);
        starts_token(line, at, false) && name > gap && word_at(line, name, b"Function").is_some()
    });
    if let Some(column) = found {
        hits.push(Hit {
            rule: "js-new-function",
            column,
            label: "new Function",
        });
    }
}

/// Reports an assignment to `.innerHTML` or `.outerHTML`, with `=` or `+=`.
pub(crate) fn markup_assignment(line: &[u8], hits: &mut Vec<Hit>) {
    for property in [".innerHTML", ".outerHTML"] {
        let text = property.as_bytes();
        let found = occurrences(line, text).find(|&at| {
            let end = at + text.len();
            ends_token(line, end) && assigns(line, skip_spaces(line, end))
        });
        if let Some(column) = found {
            hits.push(Hit {
                rule: "js-inner-html",
                column,
                label: property,
            });
        }
    }
}

/// Tells whether `=` or `+=`, but not `==`, starts at `at`.
fn assigns(line: &[u8], at: usize) -> bool {
    let operator = if line.get(at) == Some(&b'+') {
        at + 1
    } else {
        at
    };
    line.get(operator) == Some(&b'=') && line.get(operator + 1) != Some(&b'=')
}

/// Reports `execSync(` anywhere, and `.exec(` on a line that names `child_process`.
///
/// This is an approximation: a call through a name imported on another line is missed, and
/// `.exec(` on a regular expression is reported when the same line names `child_process`.
pub(crate) fn child_process_exec(line: &[u8], hits: &mut Vec<Hit>) {
    let rule = "js-child-process-exec";
    let sync = Needle {
        text: "execSync",
        rule,
        call: Call::Paren,
        member_ok: true,
    };
    if let Some(column) = find_needle(line, &sync) {
        hits.push(Hit {
            rule,
            column,
            label: "execSync",
        });
    }
    if contains(line, b"child_process") {
        let exec = Needle {
            text: ".exec",
            rule,
            call: Call::Paren,
            member_ok: true,
        };
        if let Some(column) = find_needle(line, &exec) {
            hits.push(Hit {
                rule,
                column,
                label: "exec",
            });
        }
    }
}

/// Reports `createHash('md5')` and `createHash('sha1')`.
pub(crate) fn script_weak_hash(line: &[u8], hits: &mut Vec<Hit>) {
    let weak = |name: &[u8]| is_any_of(name, &[b"md5", b"sha1"]);
    if let Some(column) = call_with_argument(line, "createHash", weak) {
        hits.push(Hit {
            rule: "js-weak-hash",
            column,
            label: "createHash",
        });
    }
}

/// Reports `MessageDigest.getInstance("MD5")` and the SHA-1 spellings.
pub(crate) fn jvm_weak_hash(line: &[u8], hits: &mut Vec<Hit>) {
    let weak = |name: &[u8]| is_any_of(name, &[b"md5", b"sha-1", b"sha1"]);
    let label = "MessageDigest.getInstance";
    if let Some(column) = call_with_argument(line, label, weak) {
        hits.push(Hit {
            rule: "jvm-weak-hash",
            column,
            label,
        });
    }
}

/// Reports `exec.Command("sh"` and `exec.Command("bash"`, also with `/bin/` paths.
pub(crate) fn go_shell_command(line: &[u8], hits: &mut Vec<Hit>) {
    let shell = |program: &[u8]| {
        let name = program
            .get(skip_bin_directory(program, 0)..)
            .unwrap_or_default();
        name == b"sh" || name == b"bash"
    };
    if let Some(column) = call_with_argument(line, "exec.Command", shell) {
        hits.push(Hit {
            rule: "go-shell-command",
            column,
            label: "exec.Command",
        });
    }
}

/// Tells whether `name` equals one of `choices`, ignoring ASCII case.
fn is_any_of(name: &[u8], choices: &[&[u8]]) -> bool {
    choices
        .iter()
        .any(|choice| name.eq_ignore_ascii_case(choice))
}

/// Returns the column of a call to `name` whose first argument is a literal that `accept`s.
fn call_with_argument(line: &[u8], name: &str, accept: impl Fn(&[u8]) -> bool) -> Option<usize> {
    let text = name.as_bytes();
    occurrences(line, text).find(|&at| {
        let end = at + text.len();
        starts_token(line, at, true)
            && ends_token(line, end)
            && first_string_argument(line, end).is_some_and(&accept)
    })
}

/// Reports the Rust `unsafe` keyword before `{`, `fn`, `impl` or `trait`.
pub(crate) fn rust_unsafe(line: &[u8], hits: &mut Vec<Hit>) {
    let found = occurrences(line, b"unsafe").find(|&at| {
        let end = at + 6;
        if !starts_token(line, at, false) || !ends_token(line, end) {
            return false;
        }
        let next = skip_spaces(line, end);
        let item = |word: &[u8]| next > end && word_at(line, next, word).is_some();
        line.get(next) == Some(&b'{') || item(b"fn") || item(b"impl") || item(b"trait")
    });
    if let Some(column) = found {
        hits.push(Hit {
            rule: "rust-unsafe",
            column,
            label: "unsafe",
        });
    }
}

/// Reports `curl` or `wget` whose output a later pipe feeds into a shell.
pub(crate) fn download_piped_to_shell(line: &[u8], hits: &mut Vec<Hit>) {
    for tool in ["curl", "wget"] {
        let text = tool.as_bytes();
        let found = occurrences(line, text).find(|&at| {
            starts_token(line, at, false)
                && ends_token(line, at + text.len())
                && pipes_into_shell(line, at + text.len())
        });
        if let Some(column) = found {
            hits.push(Hit {
                rule: "sh-pipe-to-shell",
                column,
                label: tool,
            });
            return;
        }
    }
}

/// Tells whether a single `|` after `from` feeds `sh`, `bash` or `zsh`, perhaps via `sudo`.
fn pipes_into_shell(line: &[u8], from: usize) -> bool {
    occurrences(line, b"|")
        .filter(|&bar| bar >= from)
        .any(|bar| {
            let before = bar.checked_sub(1).and_then(|i| line.get(i));
            let double = line.get(bar + 1) == Some(&b'|') || before == Some(&b'|');
            if double {
                return false;
            }
            let mut next = skip_spaces(line, bar + 1);
            if let Some(end) = word_at(line, next, b"sudo") {
                next = skip_spaces(line, end);
                // Skip options such as `-E` that sudo takes before the command.
                while line.get(next) == Some(&b'-') {
                    next = skip_spaces(
                        line,
                        next + run_length(line, next, |b| !b.is_ascii_whitespace()),
                    );
                }
            }
            next = skip_bin_directory(line, next);
            [&b"sh"[..], b"bash", b"zsh"]
                .iter()
                .any(|shell| word_at(line, next, shell).is_some())
        })
}

/// Keywords that open a statement, each with the keyword that must follow it, if any.
const SQL_STATEMENTS: [(&[u8], &[u8]); 4] = [
    (b"select ", b" from "),
    (b"insert into", b""),
    (b"update ", b" set "),
    (b"delete from", b""),
];

/// Text that suggests a string is concatenated, formatted or interpolated.
const STRING_BUILDERS: [&[u8]; 18] = [
    b"\" +",
    b"+ \"",
    b"' +",
    b"+ '",
    b"\"+",
    b"+\"",
    b"'+",
    b"+'",
    b".format(",
    b"${",
    b"#{",
    b"$\"",
    b"\" .",
    b". \"",
    b"' .",
    b". '",
    b"\" %",
    b"' %",
];

/// Reports a line that holds SQL text and also builds a string.
///
/// This is a heuristic. It reads one line, ignores where literals begin and end, and cannot
/// tell a bound parameter from an inserted value. `%s` alone does not count, because Python
/// database drivers use it for bound parameters; it counts only beside a `printf(` call.
pub(crate) fn sql_string_building(lower: &[u8], hits: &mut Vec<Hit>) {
    let Some(column) = sql_statement(lower) else {
        return;
    };
    let printf = contains(lower, b"%s") && contains(lower, b"printf(");
    let built = printf
        || STRING_BUILDERS.iter().any(|marker| contains(lower, marker))
        || formatted_literal(lower);
    if built {
        hits.push(Hit {
            rule: "sql-string-building",
            column,
            label: "SQL built from strings",
        });
    }
}

/// Returns the column of the first SQL statement keyword in the lowercase `lower`.
fn sql_statement(lower: &[u8]) -> Option<usize> {
    SQL_STATEMENTS
        .iter()
        .filter_map(|&(first, second)| {
            occurrences(lower, first).find(|&at| {
                let rest = at + first.len();
                starts_token(lower, at, false)
                    && (second.is_empty() || find_from(lower, second, rest).is_some())
            })
        })
        .min()
}

/// Tells whether a Python f-string opens in the lowercase `lower`.
fn formatted_literal(lower: &[u8]) -> bool {
    let mut starts = occurrences(lower, b"f\"").chain(occurrences(lower, b"f'"));
    starts.any(|at| starts_token(lower, at, false))
}
