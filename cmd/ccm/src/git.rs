//! Assemble a versioned comparison without changing the ordinary report.
use crate::{
    Args, Error,
    args::{self, Format},
    output,
    report::Buffer,
    text,
};
use ccm_git::{Comparison, Revisions};
use std::{fmt::Write, path::PathBuf};
mod render;
#[cfg(feature = "semantic")]
mod semantic;

#[derive(Default)]
pub(crate) struct Options {
    pub revisions: Vec<PathBuf>,
    staged: bool,
    history: Option<usize>,
    evolution: Option<usize>,
    semantic: bool,
    model: Option<String>,
    dimension: Option<usize>,
    asymmetric: bool,
    tests: Vec<String>,
    uncached: bool,
}

impl Options {
    pub fn parse(
        &mut self,
        word: &str,
        words: &mut impl Iterator<Item = String>,
    ) -> Result<bool, Error> {
        match word {
            "--history" => self.history = Some(args::number(words, word)?),
            "--evolution" => self.evolution = Some(args::number(words, word)?),
            "--staged" => self.staged = true,
            "--semantic" => self.semantic = true,
            "--embedding-model" => self.model = Some(args::value(words, word)?),
            "--dimension" => self.dimension = Some(args::number(words, word)?),
            "--asymmetric" => self.asymmetric = true,
            "--no-cache" => self.uncached = true,
            "--test-path" => self.tests.push(args::value(words, word)?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn validate(&self, args: &Args) -> Result<Revisions<'_>, Error> {
        if args.compare.is_some()
            || !matches!(args.format, Format::Json | Format::Terminal | Format::Html)
            || args.languages
            || args.version
            || args.licenses
        {
            return Err(args::usage(
                "Git comparison accepts terminal, JSON or HTML output and no --compare",
            ));
        }
        if self.history.is_some_and(|n| !(1..=10000).contains(&n)) {
            return Err(args::usage("Use --history with 1 to 10000 commits"));
        }
        if self.evolution.is_some_and(|n| !(1..=10000).contains(&n)) {
            return Err(args::usage("Use --evolution with 1 to 10000 commits"));
        }
        if !self.semantic
            && (self.model.is_some()
                || self.dimension.is_some()
                || self.uncached
                || self.asymmetric
                || !self.tests.is_empty())
        {
            return Err(args::usage("Embedding options require --semantic"));
        }
        if self.dimension.is_some_and(|n| !matches!(n, 256 | 768)) {
            return Err(args::usage("Choose --dimension 256 or 768"));
        }
        let bad = || args::usage("Use diff LEFT RIGHT, diff LEFT...RIGHT or diff --staged");
        match (self.staged, self.revisions.as_slice()) {
            (true, []) => Ok(Revisions::Staged),
            (false, [a, b]) => Ok(Revisions::Pair(
                a.to_str().ok_or_else(bad)?,
                b.to_str().ok_or_else(bad)?,
            )),
            (false, [range]) => {
                let (a, b) = range
                    .to_str()
                    .and_then(|s| s.split_once("..."))
                    .ok_or_else(bad)?;
                Ok(Revisions::MergeBase(a, b))
            }
            _ => Err(bad()),
        }
    }
}

pub(super) fn run(words: impl Iterator<Item = String>) -> Result<u8, Error> {
    let mut options = Options::default();
    let args = args::parse_for(words, Some(&mut options))?;
    if args.help {
        output::write(&args, args::HELP)?;
        return Ok(0);
    }
    let mut c = ccm_git::compare(options.validate(&args)?, &args.scan)?;
    let mut bundle = crate::evaluate(
        &args,
        std::mem::take(&mut c.right.report),
        Some(std::mem::take(&mut c.left.report)),
        Some(c.changes.clone()),
    )?;
    let mut out = Buffer::new(args.max_report_bytes);
    // The HTML page embeds the same sections as the JSON envelope.
    let html = args.format == Format::Html;
    let json = args.format == Format::Json || html;
    let mut found = Found::default();
    let mut partial = sections(&mut out, &c, &options, &args, &bundle, json, &mut found);
    let analysis = attention(&c, &args, &bundle, &options, found);
    partial |= analysis.incomplete();
    bundle.analysis = Some(analysis);
    let text = if html {
        out.push('}');
        crate::html::render(&bundle, &args, Some(&out.finish()?))?
    } else if json {
        // Advisory channels belong to the envelope. Keep the comparison invariant.
        crate::json::analysis(&bundle, &mut out);
        bundle.analysis = None;
        out.push_str(",\"baseline\":");
        out.push_str(&crate::json::render(&bundle, &args)?);
        out.push_str("}\n");
        out.finish()?
    } else {
        let color = crate::color::enabled(&args.color, args.output.is_some());
        out.push_str(&crate::terminal::render(&bundle, &args, color)?);
        out.finish()?
    };
    output::write(&args, &text)?;
    Ok(if crate::pending(&args, &bundle) {
        3
    } else if partial {
        4
    } else {
        0
    })
}

/// Structured results of the optional sections, kept for the attention ranking.
#[derive(Default)]
struct Found {
    history: Option<ccm_git::History>,
    evolution: Option<ccm_git::Evolution>,
    /// Retrieval matches as (source, target, score), when retrieval ran.
    matches: Option<Vec<(String, String, f64)>>,
}

/// Renders the details and every optional section. Returns whether any is partial.
fn sections(
    out: &mut Buffer,
    c: &Comparison,
    options: &Options,
    args: &Args,
    bundle: &crate::Bundle,
    json: bool,
    found: &mut Found,
) -> bool {
    // The HTML page shows hunk counts and the strongest co-changes, not every range.
    let html = args.format == Format::Html;
    render::details(out, c, json, html);
    let mut partial = c.details.iter().any(|d| d.kind == "edit-limit");
    if json {
        out.push_str(",\"history\":");
    }
    partial |= section(out, json, options.history.is_some(), |out| {
        let h = ccm_git::history(c, options.history.unwrap_or_default())?;
        render::history(out, &h, json, html.then_some(HTML_PAIRS));
        let partial = h.problem.is_some();
        found.history = Some(h);
        Ok(partial)
    });
    if json {
        out.push_str(",\"evolution\":");
    }
    partial |= section(out, json, options.evolution.is_some(), |out| {
        let selected = programs(bundle);
        let limits = ccm_git::EvolutionOptions {
            commits: options.evolution.unwrap_or_default(),
            max_blob_bytes: args.scan.max_file_bytes,
            ..Default::default()
        };
        let e = ccm_git::evolution(c, &selected, &limits)?;
        render::evolution(out, &e, json);
        let partial = e.problem.is_some();
        found.evolution = Some(e);
        Ok(partial)
    });
    if json {
        out.push_str(",\"retrieval\":");
    }
    partial |= section(out, json, options.semantic, |_out| {
        #[cfg(feature = "semantic")]
        {
            let mut matches = Vec::new();
            let partial =
                semantic::retrieve(_out, c, options, args, &bundle.current, json, &mut matches)?;
            found.matches = Some(matches);
            Ok(partial)
        }
        #[cfg(not(feature = "semantic"))]
        {
            Err(crate::capability("semantic"))
        }
    });
    partial
}

/// Co-change pairs embedded in an HTML page.
const HTML_PAIRS: usize = 1000;

/// Embedding similarity at or above which two code regions count as near-duplicates.
const NEAR_DUPLICATE: f64 = 0.85;

/// Fuses every measured channel into the attention ranking of CMD 0014.
fn attention(
    c: &Comparison,
    args: &Args,
    bundle: &crate::Bundle,
    options: &Options,
    found: Found,
) -> crate::quality::Analysis {
    use ccm_evidence::Channel;
    let quality = args.quality.then(|| {
        let max = args.scan.max_file_bytes;
        crate::quality::analyze(
            &bundle.current.files,
            &crate::changed_names(bundle),
            |file, buffer| {
                *buffer = c.read(&c.right, &file.name, max)?;
                Ok(())
            },
        )
    });
    let mut a = crate::quality::Analysis::new(quality);
    let programs = programs(bundle);
    a.ran(Channel::Size);
    for d in c
        .details
        .iter()
        .filter(|d| programs.contains(d.name.as_str()))
    {
        let lines: usize = d.edits.iter().map(|e| e.old.len() + e.new.len()).sum();
        a.add(Channel::Size, &d.name, lines as u64);
    }
    if let Some(e) = &found.evolution {
        a.ran(Channel::Churn);
        a.ran(Channel::Rework);
        for p in &e.paths {
            a.add(Channel::Churn, &p.name, p.commits as u64);
            a.add(Channel::Rework, &p.name, rework_percent(p));
        }
    }
    if let Some(h) = &found.history {
        a.ran(Channel::Coupling);
        let changed = crate::changed_names(bundle);
        for ((source, target), &joint) in &h.pairs {
            let usual = joint >= 3 && 2 * joint >= h.counts[source];
            if usual && !changed.contains(target.as_str()) {
                a.add(Channel::Coupling, source, 1);
            }
        }
    }
    // With --test-path the candidates are tests: related tests are not a concern.
    if let Some(matches) = found.matches.filter(|_| options.tests.is_empty()) {
        a.ran(Channel::Semantic);
        let explained = match &a.quality {
            Some(Ok(q)) => crate::quality::clone_pairs(q)
                .into_iter()
                .map(|(x, y)| (x.to_owned(), y.to_owned()))
                .collect(),
            _ => std::collections::BTreeSet::new(),
        };
        for (source, target, score) in matches {
            let pair = (source.clone(), target.clone());
            if score >= NEAR_DUPLICATE && source != target && !explained.contains(&pair) {
                a.add(Channel::Semantic, &source, 1);
            }
        }
    }
    a
}

/// Files with fewer changed lines than this show no rework: a few lines prove nothing.
const REWORK_FLOOR: usize = 20;

/// Short-lived and restored lines, with each reversed rename worth eight lines, as a
/// percent of the lines changed in the window.
fn rework_percent(p: &ccm_git::PathStat) -> u64 {
    let changed = p.added + p.removed;
    if changed < REWORK_FLOOR {
        return 0;
    }
    let rework = p.short_lived + p.restored + 8 * p.reversals;
    (100 * rework / changed) as u64
}

/// Program files on either side: the population of the evolution walk.
fn programs(bundle: &crate::Bundle) -> std::collections::BTreeSet<&str> {
    std::iter::once(&bundle.current)
        .chain(bundle.baseline.as_ref())
        .flat_map(|r| &r.files)
        .filter(|f| f.is_program())
        .map(|f| f.name.as_str())
        .collect()
}

fn section(
    out: &mut Buffer,
    json: bool,
    enabled: bool,
    render: impl FnOnce(&mut Buffer) -> Result<bool, Error>,
) -> bool {
    if !enabled {
        if json {
            out.push_str(r#"{"status":"disabled"}"#)
        }
        return false;
    }
    match render(out) {
        Ok(partial) => partial,
        Err(error) => {
            if json {
                let _ = write!(
                    out,
                    r#"{{"status":"failed","code":{},"message":{},"hint":{}}}"#,
                    text::json(error.code),
                    text::json(&error.message),
                    text::json(error.hint)
                );
            } else {
                out.push_str(&crate::diagnostic::render(&error));
            }
            true
        }
    }
}
