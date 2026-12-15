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
            || !matches!(args.format, Format::Json | Format::Terminal)
            || args.languages
            || args.version
            || args.licenses
        {
            return Err(args::usage(
                "Git comparison accepts terminal or JSON output and no --compare",
            ));
        }
        if self.history.is_some_and(|n| !(1..=10000).contains(&n)) {
            return Err(args::usage("Use --history with 1 to 10000 commits"));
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
    let bundle = crate::evaluate(
        &args,
        std::mem::take(&mut c.right.report),
        Some(std::mem::take(&mut c.left.report)),
        Some(c.changes.clone()),
    )?;
    let mut out = Buffer::new(args.max_report_bytes);
    let json = args.format == Format::Json;
    render::details(&mut out, &c, json);
    let mut partial = c.details.iter().any(|d| d.kind == "edit-limit");
    if json {
        out.push_str(",\"history\":");
    }
    partial |= section(&mut out, json, options.history.is_some(), |out| {
        let h = ccm_git::history(&c, options.history.unwrap_or_default())?;
        render::history(out, &h, json);
        Ok(h.problem.is_some())
    });
    if json {
        out.push_str(",\"retrieval\":");
    }
    partial |= section(&mut out, json, options.semantic, |_out| {
        #[cfg(feature = "semantic")]
        {
            semantic::retrieve(_out, &c, &options, &args, &bundle.current)
        }
        #[cfg(not(feature = "semantic"))]
        {
            Err(crate::capability("semantic"))
        }
    });
    if json {
        out.push_str(",\"baseline\":");
        out.push_str(&crate::json::render(&bundle, &args)?);
        out.push_str("}\n");
    } else {
        let color = crate::color::enabled(&args.color, args.output.is_some());
        out.push_str(&crate::terminal::render(&bundle, &args, color)?);
    }
    output::write(&args, &out.finish()?)?;
    Ok(if crate::pending(&args, &bundle) {
        3
    } else if partial {
        4
    } else {
        0
    })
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
