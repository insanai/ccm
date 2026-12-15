//! Duplication, lexical risk signals and the fused attention ranking of CMD 0014.
//!
//! `--quality` reads every counted program file once more. It finds exact clones across
//! the selection and lexical risk signals in each file. The attention ranking then fuses
//! these with whatever else the run measured: the size of a change, churn and rework from
//! Git history, missing co-changes and semantic near-duplicates. A channel that did not
//! run contributes nothing, which the formal model proves neutral.
use crate::progress::Progress;
use crate::text::json;
use ccm_core::Error;
use ccm_evidence::{CHANNELS, Channel, Fused, Profile};
use ccm_project::FileReport;
use ccm_signals::{Finding, Severity};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Code lines read by one quality analysis; it bounds the clone index and memory.
pub(crate) const MAX_LINES: u64 = 5_000_000;
/// Risk signals kept in a report.
const MAX_SIGNALS: usize = 5_000;
/// Files listed in the attention ranking.
const MAX_RANKED: usize = 200;

/// Every optional insight of one run.
pub(crate) struct Analysis {
    /// Duplication and risk signals, or why they failed; None when not requested.
    pub quality: Option<Result<Quality, Error>>,
    /// Raw evidence by repository name.
    pub profiles: BTreeMap<String, Profile>,
    /// Channels whose analysis ran.
    pub active: [bool; CHANNELS],
}

/// Duplication and risk signals over program files.
pub(crate) struct Quality {
    /// Analysed files in selection order.
    pub files: Vec<Scanned>,
    /// Exact clone classes; occurrences index `files`.
    pub clones: ccm_clones::Report,
    /// Whether some findings were dropped at `MAX_SIGNALS`.
    pub truncated: bool,
}

/// One analysed program file.
pub(crate) struct Scanned {
    pub name: String,
    pub language: &'static str,
    pub code: usize,
    pub findings: Vec<Finding>,
    pub changed: bool,
}

impl Analysis {
    /// True when the requested analysis failed or hit a coverage limit.
    pub(crate) fn incomplete(&self) -> bool {
        match &self.quality {
            Some(Ok(q)) => q.truncated || q.clones.truncated,
            Some(Err(_)) => true,
            None => false,
        }
    }

    /// An analysis with no channel active yet.
    pub(crate) fn new(quality: Option<Result<Quality, Error>>) -> Self {
        let mut analysis = Self {
            quality,
            profiles: BTreeMap::new(),
            active: [false; CHANNELS],
        };
        if let Some(Ok(q)) = &analysis.quality {
            analysis.active[Channel::Duplication as usize] = true;
            analysis.active[Channel::Risk as usize] = true;
            let duplicated = &q.clones.duplicated;
            for (file, lines) in q.files.iter().zip(duplicated) {
                let risk = file.findings.iter().map(risk_weight).sum::<u64>();
                let profile = analysis.profiles.entry(file.name.clone()).or_default();
                profile.add(Channel::Duplication, *lines as u64);
                profile.add(Channel::Risk, risk);
            }
        }
        analysis
    }

    /// Adds raw evidence `x` for `name` and marks `channel` active.
    pub(crate) fn add(&mut self, channel: Channel, name: &str, x: u64) {
        self.active[channel as usize] = true;
        if x > 0 {
            self.profiles
                .entry(name.to_owned())
                .or_default()
                .add(channel, x);
        }
    }

    /// Marks `channel` active without evidence, so that the report shows it ran.
    pub(crate) fn ran(&mut self, channel: Channel) {
        self.active[channel as usize] = true;
    }

    /// Files with nonzero fused concern, most concerning first, then by name.
    pub(crate) fn ranking(&self) -> Vec<(&str, &Profile, Fused)> {
        let mut rows: Vec<_> = self
            .profiles
            .iter()
            .map(|(name, p)| (name.as_str(), p, p.fuse()))
            .filter(|row| row.2.concern() > 0.0)
            .collect();
        rows.sort_by(|a, b| a.2.cmp_concern(b.2).then(a.0.cmp(b.0)));
        rows.truncate(MAX_RANKED);
        rows
    }
}

/// Weighted signal count: high 8, medium 3, low 1, informational 0.
fn risk_weight(finding: &Finding) -> u64 {
    match ccm_signals::rules()[finding.rule].severity {
        Severity::High => 8,
        Severity::Medium => 3,
        Severity::Low => 1,
        Severity::Info => 0,
    }
}

/// Analyses the program files among `files`, reading each with `read`. Files in
/// `changed` are marked so that a report can single them out.
///
/// Fails before reading when the selection holds more than `MAX_LINES` code lines, and
/// on a read or lexical classification error.
pub(crate) fn analyze(
    files: &[FileReport],
    changed: &BTreeSet<&str>,
    mut read: impl FnMut(&FileReport, &mut Vec<u8>) -> Result<(), Error>,
) -> Result<Quality, Error> {
    let programs: Vec<_> = files.iter().filter(|f| f.is_program()).collect();
    let lines: u64 = programs.iter().map(|f| f.counts.code).sum();
    if lines > MAX_LINES {
        return Err(Error::new(
            "quality-limit",
            format!("Quality analysis would index {lines} code lines; the limit is {MAX_LINES}"),
            "Select a subtree, or exclude vendored code with --exclude.",
        ));
    }
    let mut progress = Progress::new("Reading source");
    let mut texts = Vec::with_capacity(programs.len());
    let mut scanned = Vec::with_capacity(programs.len());
    let mut kept = 0usize;
    let mut truncated = false;
    let options = ccm_signals::Options::default();
    for (i, file) in programs.iter().enumerate() {
        progress.update(i, programs.len(), "files", "");
        let mut text = Vec::new();
        read(file, &mut text)?;
        let classes = ccm_scan::line_classes(&text, file.language)?;
        let code: Vec<bool> = classes
            .iter()
            .map(|c| *c == ccm_scan::LineClass::Code)
            .collect();
        // Probe one past the bound to distinguish a full result from lost findings.
        let room = (MAX_SIGNALS - kept).min(options.max_findings);
        let probe = ccm_signals::Options {
            max_findings: room + 1,
            ..options
        };
        let mut findings = ccm_signals::scan(&text, file.language.name(), &code, &probe);
        truncated |= text
            .split(|&b| b == b'\n')
            .any(|line| line.strip_suffix(b"\r").unwrap_or(line).len() > options.max_line_bytes);
        if findings.len() > room {
            findings.truncate(room);
            truncated = true;
        }
        kept += findings.len();
        scanned.push(Scanned {
            name: file.name.clone(),
            language: file.language.name(),
            code: code.iter().filter(|&&c| c).count(),
            findings,
            changed: changed.contains(file.name.as_str()),
        });
        texts.push((text, code));
    }
    drop(progress);
    let sources: Vec<_> = scanned
        .iter()
        .zip(&texts)
        .map(|(file, (text, code))| ccm_clones::Source {
            path: &file.name,
            text,
            code,
        })
        .collect();
    let clone_options = ccm_clones::Options {
        max_windows: MAX_LINES as usize,
        ..Default::default()
    };
    let clones = ccm_clones::find_clones(&sources, &clone_options)?;
    Ok(Quality {
        files: scanned,
        clones,
        truncated,
    })
}

/// Writes the `quality` and `attention` members, without braces, as JSON.
pub(crate) fn render_json(analysis: &Analysis, out: &mut String) {
    out.push_str("\"quality\":");
    match &analysis.quality {
        None => out.push_str(r#"{"status":"disabled"}"#),
        Some(Ok(q)) => quality_json(q, out),
        Some(Err(error)) => {
            let _ = write!(
                out,
                r#"{{"status":"failed","code":{},"message":{},"hint":{}}}"#,
                json(error.code),
                json(&error.message),
                json(error.hint)
            );
        }
    }
    out.push_str(",\"attention\":");
    attention_json(analysis, out);
}

fn quality_json(q: &Quality, out: &mut String) {
    // List only files that a clone, a signal or the change refers to.
    let mut index = vec![usize::MAX; q.files.len()];
    let mut listed = Vec::new();
    for (i, file) in q.files.iter().enumerate() {
        if q.clones.duplicated[i] > 0 || !file.findings.is_empty() || file.changed {
            index[i] = listed.len();
            listed.push(i);
        }
    }
    let status = if q.truncated || q.clones.truncated {
        "partial"
    } else {
        "complete"
    };
    let _ = write!(
        out,
        r#"{{"status":"{status}","policy":"quality-v1","analysed":{},"code_lines":{},"files":["#,
        q.files.len(),
        q.clones.code_lines
    );
    for (n, &i) in listed.iter().enumerate() {
        let f = &q.files[i];
        comma(out, n);
        let _ = write!(
            out,
            "[{},{},{},{},{}]",
            json(&f.name),
            json(f.language),
            f.code,
            q.clones.duplicated[i],
            f.changed
        );
    }
    let _ = write!(
        out,
        r#"],"clones":{{"min_lines":{},"windows":{},"truncated":{},"classes":["#,
        ccm_clones::Options::default().min_lines,
        q.clones.windows,
        q.clones.truncated
    );
    for (n, class) in q.clones.classes.iter().enumerate() {
        comma(out, n);
        let _ = write!(out, "[{},[", class.lines);
        for (m, o) in class.occurrences.iter().enumerate() {
            comma(out, m);
            let _ = write!(
                out,
                "[{},{},{}]",
                index[o.source],
                o.lines.start + 1,
                o.lines.end
            );
        }
        out.push_str("]]");
    }
    out.push_str("]},\"rules\":[");
    for (n, rule) in ccm_signals::rules().iter().enumerate() {
        comma(out, n);
        let _ = write!(
            out,
            "[{},{},{},{},{}]",
            json(rule.id),
            json(rule.title),
            json(rule.severity.name()),
            rule.cwe.map_or("null".into(), |c| c.to_string()),
            json(rule.hint)
        );
    }
    out.push_str("],\"signals\":[");
    let mut n = 0;
    for &i in &listed {
        for f in &q.files[i].findings {
            comma(out, n);
            n += 1;
            let _ = write!(
                out,
                "[{},{},{},{},{}]",
                index[i],
                f.rule,
                f.line + 1,
                f.column + 1,
                json(&f.label)
            );
        }
    }
    let _ = write!(out, r#"],"signals_truncated":{}}}"#, q.truncated);
}

fn attention_json(analysis: &Analysis, out: &mut String) {
    let _ = write!(
        out,
        r#"{{"policy":"evidence-v1","scale":{},"channels":["#,
        ccm_evidence::SCALE
    );
    for (n, c) in Channel::ALL.iter().enumerate() {
        comma(out, n);
        let (w, k) = c.calibration();
        let _ = write!(
            out,
            r#"{{"name":"{}","weight":{w},"half":{k},"active":{}}}"#,
            c.name(),
            analysis.active[*c as usize]
        );
    }
    out.push_str("],\"files\":[");
    for (n, (name, profile, fused)) in analysis.ranking().into_iter().enumerate() {
        comma(out, n);
        let _ = write!(
            out,
            "[{},{:.4},{:?},{:?}]",
            json(name),
            fused.concern(),
            profile.raw,
            profile.concerns()
        );
    }
    out.push_str("]}");
}

/// A short terminal summary: duplication, signals and the ten most concerning files.
pub(crate) fn render_terminal(analysis: &Analysis, out: &mut String) {
    out.push_str("\nQuality\n");
    match &analysis.quality {
        None => {}
        Some(Ok(q)) => {
            if analysis.incomplete() {
                out.push_str("  Partial coverage (clone or signal limit reached)\n");
            }
            let duplicated: usize = q.clones.duplicated.iter().sum();
            let mut by = [0usize; 4];
            for f in q.files.iter().flat_map(|f| &f.findings) {
                by[ccm_signals::rules()[f.rule].severity as usize] += 1;
            }
            let _ = writeln!(
                out,
                "  {} clone classes, {duplicated} of {} code lines duplicated",
                q.clones.classes.len(),
                q.clones.code_lines
            );
            let _ = writeln!(
                out,
                "  Risk signals: {} high, {} medium, {} low, {} informational",
                by[3], by[2], by[1], by[0]
            );
        }
        Some(Err(error)) => {
            let _ = writeln!(out, "  Not analysed: {}", error.message);
        }
    }
    let ranking = analysis.ranking();
    if ranking.is_empty() {
        return;
    }
    out.push_str("  Review first (fused concern, strongest evidence):\n");
    for (name, profile, fused) in ranking.iter().take(10) {
        let concerns = profile.concerns();
        let mut reasons: Vec<_> = Channel::ALL
            .iter()
            .filter(|c| concerns[**c as usize] > 0)
            .collect();
        reasons.sort_by_key(|c| std::cmp::Reverse(concerns[**c as usize]));
        let reasons: Vec<_> = reasons.iter().take(3).map(|c| c.name()).collect();
        let _ = writeln!(
            out,
            "    {:>4.0}%  {}  {}",
            fused.concern() * 100.0,
            crate::text::terminal(name),
            reasons.join(", ")
        );
    }
}

/// Pairs of files that share an exact clone class, in both orders.
#[cfg(feature = "git")]
pub(crate) fn clone_pairs(q: &Quality) -> BTreeSet<(&str, &str)> {
    let mut pairs = BTreeSet::new();
    for class in &q.clones.classes {
        for a in &class.occurrences {
            for b in &class.occurrences {
                pairs.insert((
                    q.files[a.source].name.as_str(),
                    q.files[b.source].name.as_str(),
                ));
            }
        }
    }
    pairs
}

fn comma(out: &mut String, n: usize) {
    if n > 0 {
        out.push(',');
    }
}
