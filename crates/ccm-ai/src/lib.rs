//! Synchronous, provider-independent contract for local retrieval.
pub use ccm_core::Error;

/// Which inputs the caller rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Changed code.
    Query,
    /// Candidate code.
    Document,
}

/// Ordered, already prompted inputs for one embedding space.
pub struct Batch<'a> {
    /// Retrieval role.
    pub role: Role,
    /// Rendered strings, including paths.
    pub inputs: &'a [&'a str],
    /// Requested output width.
    pub dimension: usize,
    /// Maximum tokens in each complete input.
    pub limit: usize,
}

/// An encoder preserves input order. Implementations never truncate input.
pub trait EmbedModel {
    /// Stable identity including model, provider, precision, pooling and tokenizer.
    fn space(&self) -> &str;
    /// Exact token count including special tokens, or a tokenizer error.
    fn tokens(&self, text: &str) -> Result<usize, Error>;
    /// Returns one vector per input or fails the entire batch.
    fn embed(&mut self, batch: Batch<'_>) -> Result<Vec<Vec<f32>>, Error>;
}

/// Validates a provider response before any vector reaches the cache.
pub fn validate(rows: &[Vec<f32>], n: usize, d: usize) -> Result<(), Error> {
    if rows.len() != n
        || rows.iter().any(|v| {
            let norm = v.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>();
            v.len() != d || !norm.is_finite() || (norm - 1.).abs() > 1e-4
        })
    {
        return Err(Error::new(
            "invalid-vector",
            "Invalid embedding count, dimension or norm",
            "Verify the model and provider configuration.",
        ));
    }
    Ok(())
}
