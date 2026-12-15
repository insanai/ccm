use super::*;
use text::{json as quote, terminal as escape};

pub(super) fn path(name: &str) -> String {
    let raw = ccm_git::raw_path(name);
    if let Ok(path) = std::str::from_utf8(&raw) {
        quote(path)
    } else {
        let bytes = raw.iter().map(|b| format!("{b:02x}")).collect::<String>();
        format!(r#"{{"hex":"{bytes}"}}"#)
    }
}

/// Writes the comparison details. `compact` omits edit and hunk ranges, which the HTML page
/// does not show, and keeps their count.
pub(super) fn details(out: &mut Buffer, c: &Comparison, json: bool, compact: bool) {
    let left = quote(&c.left.identity);
    let right = quote(&c.right.identity);
    let commit = |s: &ccm_git::Snapshot| {
        s.commit
            .map_or_else(|| "null".to_owned(), |id| quote(&id.to_string()))
    };
    let unavailable = c.details.iter().filter(|d| d.kind == "edit-limit").count();
    let status = if unavailable == 0 {
        "complete"
    } else {
        "partial"
    };
    if json {
        let _ = write!(
            out,
            concat!(
                r#"{{"schema":"git-analysis-v1","object_format":{},"left":{},"right":{},"#,
                r#""left_commit":{},"right_commit":{},"#,
                r#""selection":"governed-v1","exclude_sha256":"{}","#,
                r#""diff":{{"policy":"myers-lf-v1","#,
                r#""context":3,"max_distance":{},"status":"{}","unavailable":{},"files":["#
            ),
            quote(&c.format),
            left,
            right,
            commit(&c.left),
            commit(&c.right),
            c.exclude,
            ccm_git::MAX_DISTANCE,
            status,
            unavailable
        );
    } else {
        let _ = writeln!(
            out,
            "Git {} {} .. {} ({status})",
            c.format, c.left.identity, c.right.identity
        );
    }
    for (i, d) in c.details.iter().enumerate() {
        if out.failed() {
            break;
        }
        if json {
            if i > 0 {
                out.push(',')
            }
            let _ = write!(
                out,
                concat!(
                    r#"{{"path":{},"kind":"{}","modes":["{:06o}","{:06o}"],"#,
                    r#""renamed_from":{},"lines":{:?},"lfs":{},"hunks":{:?},"#,
                    r#""hunk_count":{},"code_comment_blank":{:?},"edits":["#
                ),
                path(&d.name),
                d.kind,
                d.old,
                d.new,
                d.from.as_deref().map_or("null".into(), path),
                d.lines,
                d.lfs,
                if compact { &[][..] } else { &d.hunks[..] },
                d.hunks.len(),
                d.classes
            );
        } else {
            let from = d
                .from
                .as_deref()
                .map_or(String::new(), |s| format!(" from {}", escape(s)));
            let _ = writeln!(
                out,
                "  {} {}{from}  {:06o} .. {:06o}  {} .. {} lines",
                d.kind,
                escape(&d.name),
                d.old,
                d.new,
                d.lines[0],
                d.lines[1]
            );
        }
        if !compact {
            ranges(out, d, json);
        }
        if json {
            out.push_str("]}");
        }
    }
    if json {
        out.push_str("]}");
    }
}

/// Writes co-change history. With `limit`, only the pairs seen together most often.
pub(super) fn history(out: &mut Buffer, h: &ccm_git::History, json: bool, limit: Option<usize>) {
    let status = if h.problem.is_some() {
        "partial"
    } else {
        "complete"
    };
    if json {
        let _ = write!(
            out,
            concat!(
                r#"{{"status":"{}","code":{},"population":"tracked-first-parent","#,
                r#""window":{{"commits":{},"merges":{},"over_bound":{}}},"#,
                r#""pairs_total":{},"pairs":["#
            ),
            status,
            h.problem.map_or("null".into(), quote),
            h.commits,
            h.merges,
            h.over_bound,
            h.pairs.len()
        );
    } else {
        let _ = writeln!(
            out,
            "History {status}  {} commits, {} merges  {}",
            h.commits,
            h.merges,
            h.problem.unwrap_or("")
        );
    }
    let mut pairs: Vec<_> = h.pairs.iter().collect();
    if let Some(limit) = limit {
        pairs.sort_by(|x, y| y.1.cmp(x.1).then(x.0.cmp(y.0)));
        pairs.truncate(limit);
    }
    for (i, ((a, b), joint)) in pairs.into_iter().enumerate() {
        if out.failed() {
            break;
        }
        let (na, nb) = (h.counts[a], h.counts[b]);
        if json {
            if i != 0 {
                out.push(',')
            }
            let _ = write!(
                out,
                concat!(
                    r#"{{"source":{},"target":{},"joint":{},"#,
                    r#""source_commits":{},"target_commits":{}}}"#
                ),
                path(a),
                path(b),
                joint,
                na,
                nb
            );
        } else {
            let _ = writeln!(
                out,
                "  {} ({na})  {} ({nb})  together {joint}",
                escape(a),
                escape(b)
            );
        }
    }
    if json {
        out.push_str("]}");
    }
}

fn ranges(out: &mut Buffer, d: &ccm_git::Delta, json: bool) {
    if !json && !d.hunks.is_empty() {
        let _ = writeln!(
            out,
            "    code/comment/blank  -{:?} +{:?}",
            d.classes[0], d.classes[1]
        );
        for &[a, b, c, e] in &d.hunks {
            let _ = writeln!(
                out,
                "    @@ -{},{} +{},{} @@",
                a + usize::from(b > a),
                b - a,
                c + usize::from(e > c),
                e - c
            );
        }
    }
    for (index, edit) in d.edits.iter().enumerate() {
        if json {
            if index != 0 {
                out.push(',')
            }
            let _ = write!(
                out,
                concat!(
                    r#"{{"before":[{},{}],"after":[{},{}],"#,
                    r#""removed":{},"added":{},"left_line":{},"right_line":{}}}"#
                ),
                edit.before.start,
                edit.before.end,
                edit.after.start,
                edit.after.end,
                edit.old.len(),
                edit.new.len(),
                edit.old.start,
                edit.new.start
            );
        } else {
            let _ = writeln!(
                out,
                "    -{},{} +{},{}",
                edit.old.start + usize::from(!edit.old.is_empty()),
                edit.old.len(),
                edit.new.start + usize::from(!edit.new.is_empty()),
                edit.new.len()
            );
        }
    }
}

/// Paths listed in the evolution section; the rest are counted in the window only.
const EVOLUTION_PATHS: usize = 500;

pub(super) fn evolution(out: &mut Buffer, e: &ccm_git::Evolution, json: bool) {
    let status = if e.problem.is_some() {
        "partial"
    } else {
        "complete"
    };
    let merges = e.commits.iter().filter(|c| c.merge).count();
    if json {
        let _ = write!(
            out,
            concat!(
                r#"{{"status":"{}","code":{},"population":"program-first-parent","#,
                r#""policy":"evolution-v1","window":{{"commits":{},"merges":{},"#,
                r#""bytes_read":{},"paths":{}}},"commits":["#
            ),
            status,
            e.problem.map_or("null".into(), quote),
            e.commits.len(),
            merges,
            e.bytes_read,
            e.paths.len()
        );
        for (i, c) in e.commits.iter().enumerate() {
            if i != 0 {
                out.push(',')
            }
            let _ = write!(
                out,
                "[{},{},{},{},{},{}]",
                quote(&c.id),
                c.time,
                c.merge,
                c.files,
                c.added,
                c.removed
            );
        }
        out.push_str("],\"paths\":[");
    } else {
        let _ = writeln!(
            out,
            "Evolution {status}  {} commits, {merges} merges, {} paths  {}",
            e.commits.len(),
            e.paths.len(),
            e.problem.unwrap_or("")
        );
    }
    for (i, p) in e.paths.iter().take(EVOLUTION_PATHS).enumerate() {
        if out.failed() {
            break;
        }
        if json {
            if i != 0 {
                out.push(',')
            }
            evolution_path(out, p);
        } else if i < 20 {
            let _ = writeln!(
                out,
                "  {}  {} commits (run {}), +{} -{}, rework {}, renames {} ({} reversed)",
                escape(&p.name),
                p.commits,
                p.streak,
                p.added,
                p.removed,
                p.short_lived + p.restored,
                p.renames,
                p.reversals
            );
        }
    }
    if json {
        out.push_str("]}");
    }
}

fn evolution_path(out: &mut Buffer, p: &ccm_git::PathStat) {
    let _ = write!(
        out,
        concat!(
            r#"{{"path":{},"commits":{},"added":{},"removed":{},"short_lived":{},"#,
            r#""restored":{},"renames":{},"reversals":{},"streak":{},"unscripted":{},"#,
            r#""last":{},"examples":["#
        ),
        path(&p.name),
        p.commits,
        p.added,
        p.removed,
        p.short_lived,
        p.restored,
        p.renames,
        p.reversals,
        p.streak,
        p.unscripted,
        p.last
    );
    for (i, (before, after)) in p.examples.iter().enumerate() {
        if i != 0 {
            out.push(',')
        }
        let _ = write!(out, "[{},{}]", quote(before), quote(after));
    }
    out.push_str("]}");
}
