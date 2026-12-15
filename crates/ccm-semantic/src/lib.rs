//! Exact advisory retrieval. Declared artifact edges never enter this crate.
mod cache;
use cache::Cache;
use ccm_ai::{Batch, EmbedModel, Role, validate};
use ccm_core::Error;
use ccm_digest::hex_digest;
use std::{collections::BTreeMap, ops::Range, path::PathBuf};

/// A half-open span over stored bytes.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Span {
    /// Repository relative name.
    pub path: String,
    /// False for removed text.
    pub right: bool,
    /// Start and exclusive end byte.
    pub bytes: [usize; 2],
}

/// The best pair of chunks for one source and target.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// Edited chunk.
    pub source: Span,
    /// Related right-side chunk.
    pub target: Span,
    /// Dot product accumulated in component order.
    pub score: f64,
}

/// Advisory results only.
#[derive(Default)]
pub struct Results {
    /// Up to five distinct targets for each changed source.
    pub matches: Vec<Match>,
    /// Input spans unavailable for retrieval.
    pub skipped: Vec<Span>,
    /// Query chunks considered.
    pub queries: usize,
    /// Candidate chunks considered.
    pub documents: usize,
    /// Reused inputs.
    pub hits: usize,
}

/// Retrieval options. Each run reconstructs membership from the supplied files.
pub struct Options {
    /// Supported output width.
    pub dimension: usize,
    /// Use a code retrieval prefix for queries.
    pub asymmetric: bool,
    /// Private cache root for this repository, or None.
    ///
    /// A link at the root disables the cache. The caller vouches for the directories above it.
    pub cache: Option<PathBuf>,
    /// Maximum number of tokens including special tokens.
    pub tokens: usize,
}

/// One changed source or candidate document supplied by the caller.
pub struct Source<'a> {
    /// Repository relative path.
    pub path: &'a str,
    /// Immutable stored bytes.
    pub data: &'a [u8],
    /// Right revision for added text.
    pub right: bool,
    /// Changed byte ranges. None denotes a candidate.
    pub edits: Option<&'a [Range<usize>]>,
    /// Exact rename counterpart to suppress.
    pub counterpart: Option<&'a str>,
}

struct Chunk {
    span: Span,
    row: Vec<f32>,
}
#[derive(Default)]
struct Group {
    queries: Vec<Chunk>,
    best: Vec<Match>,
    other: Option<String>,
}

/// Streaming index. Submit changed sources first and then each right-side file once.
pub struct Search<'a> {
    model: &'a mut dyn EmbedModel,
    options: Options,
    cache: Cache,
    groups: BTreeMap<String, Group>,
    result: Results,
}

fn problem(msg: &str) -> Error {
    Error::new(
        "retrieval-limit",
        msg,
        "Narrow the comparison or input set.",
    )
}

impl<'a> Search<'a> {
    /// Opens a search, refusing dimensions or batch sizes outside the supported range.
    pub fn new(model: &'a mut dyn EmbedModel, mut options: Options) -> Result<Self, Error> {
        if !matches!(options.dimension, 256 | 768) || !(16..=8192).contains(&options.tokens) {
            return Err(problem("Unsupported dimension or token limit"));
        }
        let cache = Cache::new(options.cache.take());
        Ok(Self {
            model,
            options,
            cache,
            groups: BTreeMap::new(),
            result: Results::default(),
        })
    }

    /// Returns whether any valid query needs a candidate scan.
    pub fn has_queries(&self) -> bool {
        !self.groups.is_empty()
    }

    /// Adds a single file, scoring each target against all retained query chunks.
    pub fn add(&mut self, src: Source<'_>) -> Result<(), Error> {
        let query = src.edits.is_some();
        let role = if query { Role::Query } else { Role::Document };
        let path = src.path;
        let prompt = if query && self.options.asymmetric {
            format!("task: code retrieval | query: {path} ")
        } else {
            format!("title: {path} | text: ")
        };
        let span = |start, end| Span {
            path: path.into(),
            right: src.right,
            bytes: [start, end],
        };
        let Ok(text) = std::str::from_utf8(src.data) else {
            self.result.skipped.push(span(0, src.data.len()));
            return Ok(());
        };
        let mut start = 0;
        let mut winners = BTreeMap::new();
        let blob = hex_digest(src.data);
        while start < text.len() {
            let end = self.next(text, start, &prompt)?;
            let range = start..end;
            start = end;
            if src.edits.is_some_and(|edits| {
                !edits
                    .iter()
                    .any(|e| e.start < end && e.end > range.start && !e.is_empty())
            }) {
                continue;
            }
            let queries = self.result.queries + usize::from(query);
            let documents = self.result.documents + usize::from(!query);
            if queries > 4096
                || documents > 65536
                || queries.saturating_mul(documents) > 10_000_000
            {
                return Err(problem("Semantic work budget exhausted"));
            }
            let mark = span(range.start, end);
            let rendered = format!("{prompt}{}", &text[range]);
            let row = self.vector(role, &rendered, &blob, &mark)?;
            if query {
                let group = self.groups.entry(path.into()).or_default();
                group.other = src.counterpart.map(str::to_owned);
                group.queries.push(Chunk { span: mark, row });
                self.result.queries += 1;
            } else {
                self.result.documents += 1;
                for (name, group) in &self.groups {
                    if name == path || group.other.as_deref() == Some(path) {
                        continue;
                    }
                    for q in &group.queries {
                        let score = q
                            .row
                            .iter()
                            .zip(&row)
                            .map(|(&a, &b)| f64::from(a) * f64::from(b))
                            .sum();
                        let hit = Match {
                            source: q.span.clone(),
                            target: mark.clone(),
                            score,
                        };
                        let best = winners.entry(name.clone()).or_insert_with(|| hit.clone());
                        if order(&hit, best).is_lt() {
                            *best = hit;
                        }
                    }
                }
            }
        }
        for (key, hit) in winners {
            if let Some(g) = self.groups.get_mut(&key) {
                g.best.push(hit);
                g.best.sort_by(order);
                g.best.truncate(5);
            }
        }
        Ok(())
    }

    fn next(&self, text: &str, start: usize, prefix: &str) -> Result<usize, Error> {
        let mut size = (text.len() - start).min(self.options.tokens * 8);
        while size > 0 {
            let mut end = start + size;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            if end == start {
                break;
            }
            if self
                .model
                .tokens(&format!("{prefix}{}", &text[start..end]))?
                <= self.options.tokens
            {
                if end < text.len()
                    && let Some(n) = text[start..end].rfind('\n')
                {
                    let line = start + n + 1;
                    if self
                        .model
                        .tokens(&format!("{prefix}{}", &text[start..line]))?
                        <= self.options.tokens
                    {
                        return Ok(line);
                    }
                }
                return Ok(end);
            }
            size /= 2;
        }
        Err(problem("Path and prompt exhaust the token budget"))
    }

    fn vector(
        &mut self,
        role: Role,
        text: &str,
        blob: &str,
        span: &Span,
    ) -> Result<Vec<f32>, Error> {
        let d = self.options.dimension;
        let key = hex_digest(
            format!(
                "v1:{:?}:{role:?}:{d}:{blob}:{:?}:{text}",
                self.model.space(),
                span.bytes
            )
            .as_bytes(),
        );
        if let Some(v) = self.cache.get(&key, d) {
            self.result.hits += 1;
            return Ok(v);
        }
        let mut rows = self.model.embed(Batch {
            role,
            inputs: &[text],
            dimension: d,
            limit: self.options.tokens,
        })?;
        validate(&rows, 1, d)?;
        let row = rows.pop().ok_or_else(|| problem("Empty response"))?;
        self.cache.put(&key, &row);
        Ok(row)
    }

    /// Finishes the ordered result and drops the temporary query vectors.
    pub fn finish(mut self) -> Results {
        for g in self.groups.into_values() {
            self.result.matches.extend(g.best);
        }
        self.result
    }
}

fn order(a: &Match, b: &Match) -> std::cmp::Ordering {
    b.score
        .total_cmp(&a.score)
        .then_with(|| a.target.cmp(&b.target))
        .then_with(|| a.source.cmp(&b.source))
}
