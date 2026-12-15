use super::*;

use crate::progress::Progress;
use ccm_ai::{Batch, EmbedModel};
use ccm_semantic::{Results, Search, Source, Span};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// Shared progress of one retrieval: files added so far, the file total, and chunks.
struct Tally {
    files: Cell<(usize, usize)>,
    chunks: Cell<usize>,
    line: RefCell<Progress>,
    /// The model preparation message, erased by the first progress update.
    loading: RefCell<Option<crate::progress::Pending>>,
}

impl Tally {
    fn file_done(&self) {
        let (done, total) = self.files.get();
        self.files.set((done + 1, total));
        self.draw();
    }
    fn draw(&self) {
        self.loading.borrow_mut().take();
        let (done, total) = self.files.get();
        let detail = format!("{} chunks embedded", self.chunks.get());
        self.line.borrow_mut().update(done, total, "files", &detail);
    }
}

/// Counts embedded chunks for the progress line; cache hits never reach the encoder.
struct Counting<'a> {
    inner: &'a mut dyn EmbedModel,
    tally: &'a Tally,
}

impl EmbedModel for Counting<'_> {
    fn space(&self) -> &str {
        self.inner.space()
    }
    fn tokens(&self, text: &str) -> Result<usize, Error> {
        self.inner.tokens(text)
    }
    fn embed(&mut self, batch: Batch<'_>) -> Result<Vec<Vec<f32>>, Error> {
        let n = batch.inputs.len();
        let rows = self.inner.embed(batch)?;
        self.tally.chunks.set(self.tally.chunks.get() + n);
        self.tally.draw();
        Ok(rows)
    }
}

pub(super) fn retrieve(
    out: &mut Buffer,
    c: &Comparison,
    opt: &Options,
    args: &Args,
    current: &ccm_project::Report,
    json: bool,
    found: &mut Vec<(String, String, f64)>,
) -> Result<bool, Error> {
    let model = opt.model.as_deref().unwrap_or(ccm_embed::MODEL);
    // The first batch pages in the weights, so the message lasts until real progress.
    let loading = crate::progress::pending("Preparing the embedding model");
    let mut encoder = ccm_candle::Encoder::open(model)?;
    let dimension = opt.dimension.unwrap_or(768);
    let cache = if opt.uncached {
        None
    } else {
        let store = ccm_embed::storage(true)?;
        let path = store.join("vectors").join(c.namespace()?);
        ccm_embed::refuse_links(&store, &path).map_err(|_| {
            Error::new(
                "semantic-cache",
                format!(
                    "Refusing a symbolic link in the vector cache {}",
                    path.display()
                ),
                "Remove the link inside the ccm cache directory, or pass --no-cache.",
            )
        })?;
        Some(path)
    };
    let candidates: Vec<_> = current
        .files
        .iter()
        .filter(|file| {
            opt.tests.is_empty()
                || opt
                    .tests
                    .iter()
                    .any(|prefix| std::path::Path::new(&file.name).starts_with(prefix))
        })
        .collect();
    let tally = Tally {
        files: Cell::new((0, c.changes.len() + candidates.len())),
        chunks: Cell::new(0),
        line: RefCell::new(Progress::new("Embedding")),
        loading: RefCell::new(Some(loading)),
    };
    let mut counting = Counting {
        inner: &mut encoder,
        tally: &tally,
    };
    let mut search = Search::new(
        &mut counting,
        ccm_semantic::Options {
            dimension,
            asymmetric: opt.asymmetric,
            tokens: 512,
            cache,
        },
    )?;

    let max = args.scan.max_file_bytes;
    queries(&mut search, c, max, &tally)?;
    for file in candidates {
        if !search.has_queries() {
            break;
        }
        let path = &file.name;
        let data = c.read(&c.right, path, max)?;
        search.add(Source {
            path,
            data: &data,
            right: true,
            edits: None,
            counterpart: None,
        })?;
        tally.file_done();
    }
    let result = search.finish();
    drop(tally);
    found.extend(
        result
            .matches
            .iter()
            .map(|m| (m.source.path.clone(), m.target.path.clone(), m.score)),
    );
    let missing = c.details.iter().filter(|d| d.kind == "edit-limit").count();
    show(out, json, &result, dimension, opt.asymmetric, missing);
    Ok(!result.skipped.is_empty() || missing > 0)
}

fn span(s: &Span) -> String {
    format!(
        r#"{{"path":{},"side":"{}","bytes":{:?}}}"#,
        render::path(&s.path),
        if s.right { "right" } else { "left" },
        s.bytes
    )
}
fn show(out: &mut Buffer, json: bool, r: &Results, d: usize, asymmetric: bool, missing: usize) {
    let status = if r.skipped.is_empty() && missing == 0 {
        "complete"
    } else {
        "partial"
    };
    let template = if asymmetric {
        "asymmetric-v1"
    } else {
        "symmetric-v1"
    };
    if json {
        let _ = write!(
            out,
            concat!(
                r#"{{"status":"{}","space":{{"model":"{}","revision":"{}","#,
                r#""precision":"f32","backend":"candle-cpu","dimension":{},"template":"{}"}},"#,
                r#""queries":{},"documents":{},"cache_hits":{},"unavailable":{},"skipped":["#
            ),
            status,
            ccm_embed::MODEL,
            ccm_embed::REVISION,
            d,
            template,
            r.queries,
            r.documents,
            r.hits,
            missing
        );
        for (i, s) in r.skipped.iter().enumerate() {
            if i > 0 {
                out.push(',')
            }
            out.push_str(&span(s));
        }
        out.push_str("],\"matches\":[");
    } else {
        let _ = writeln!(
            out,
            "Retrieval {status}  {template}  {d}d  {} queries, {} candidates, {} skipped",
            r.queries,
            r.documents,
            r.skipped.len() + missing
        );
    }
    for (i, m) in r.matches.iter().enumerate() {
        if json {
            if i != 0 {
                out.push(',')
            }
            let _ = write!(
                out,
                r#"{{"source":{},"target":{},"score":{}}}"#,
                span(&m.source),
                span(&m.target),
                m.score
            );
        } else {
            let _ = writeln!(
                out,
                "  {} {:?}  {} {:?}  {:.6}",
                text::terminal(&m.source.path),
                m.source.bytes,
                text::terminal(&m.target.path),
                m.target.bytes,
                m.score
            );
        }
    }
    if json {
        out.push_str("]}")
    }
}
fn queries(search: &mut Search<'_>, c: &Comparison, max: u64, tally: &Tally) -> Result<(), Error> {
    let details: BTreeMap<_, _> = c.details.iter().map(|d| (&d.name, d)).collect();
    let renames: BTreeMap<_, _> = c
        .details
        .iter()
        .filter_map(|d| d.from.as_ref().map(|from| (from, d.name.as_str())))
        .collect();
    for change in &c.changes {
        let path = &change.name;
        let Some(d) = details.get(path) else { continue };
        for (right, side, exists) in [
            (false, &c.left, change.before.is_some()),
            (true, &c.right, change.after.is_some()),
        ] {
            if !exists {
                continue;
            }
            let edits: Vec<_> = d
                .edits
                .iter()
                .map(|e| {
                    if right {
                        e.after.clone()
                    } else {
                        e.before.clone()
                    }
                })
                .filter(|r| !r.is_empty())
                .collect();
            if edits.is_empty() {
                continue;
            }
            let data = c.read(side, path, max)?;
            search.add(Source {
                path,
                data: &data,
                right,
                edits: Some(&edits),
                counterpart: renames.get(path).copied().or(d.from.as_deref()),
            })?;
        }
        tally.file_done();
    }
    Ok(())
}
