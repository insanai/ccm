//! CPU float32 implementation of the pinned EmbeddingGemma 2 text encoder.
#![cfg(feature = "runtime")]
use candle_core::{DType, Device, Result as T, Tensor, safetensors::SliceSafetensors};
use candle_nn::{
    ops::{rms_norm, softmax_last_dim},
    rotary_emb::rope,
};
use ccm_ai::{Batch, EmbedModel, Error};
use std::collections::HashMap;
use tokenizers::Tokenizer;

fn problem(e: impl std::fmt::Display) -> Error {
    Error::new(
        "encoder",
        e.to_string(),
        "Verify model assets and input length.",
    )
}

/// A CPU encoder with text tensors only. The tokenizer adds the checkpoint's special tokens.
pub struct Encoder {
    tokenizer: Tokenizer,
    installed: ccm_embed::Installed,
    weights: HashMap<String, Tensor>,
    space: String,
}
impl Encoder {
    /// Verifies the installed files, then decodes only the text model.
    pub fn open(model: &str) -> Result<Self, Error> {
        let installed = ccm_embed::Installed::open(model)?;
        let tokenizer = Tokenizer::from_bytes(installed.tokenizer()?).map_err(problem)?;
        let space = format!(
            "{model}:{}:candle-0.11.1-cpu-f32-mean-v1:tokenizers-0.23.2",
            ccm_embed::REVISION
        );
        Ok(Self {
            tokenizer,
            weights: HashMap::new(),
            installed,
            space,
        })
    }

    fn load_weights(&mut self) -> Result<(), Error> {
        if !self.weights.is_empty() {
            return Ok(());
        }
        let data = self.installed.weights()?;
        let file = SliceSafetensors::new(&data).map_err(problem)?;
        let mut weights = HashMap::new();
        for (name, _) in file.tensors() {
            if let Some(key) = name.strip_prefix("language_model.") {
                let t = file
                    .load(&name, &Device::Cpu)
                    .and_then(|t| t.to_dtype(DType::F32))
                    .map_err(problem)?;
                weights.insert(key.to_owned(), t);
            }
        }
        self.weights = weights;
        Ok(())
    }

    /// Returns exact prompted token IDs for reference checks.
    pub fn ids(&self, text: &str) -> Result<Vec<u32>, Error> {
        let encoding = self.tokenizer.encode(text, true).map_err(problem)?;
        Ok(encoding.get_ids().to_vec())
    }

    fn weight(&self, name: &str) -> T<&Tensor> {
        self.weights
            .get(name)
            .ok_or_else(|| candle_core::Error::Msg(format!("Missing {name}")))
    }
    fn linear(&self, x: &Tensor, name: &str) -> T<Tensor> {
        x.matmul(&self.weight(&format!("{name}.weight"))?.t()?)
    }
    fn norm(&self, x: &Tensor, name: &str) -> T<Tensor> {
        rms_norm(
            &x.contiguous()?,
            self.weight(&format!("{name}.weight"))?,
            1e-6,
        )
    }
    fn encode(&self, ids: &[u32], width: usize) -> T<Vec<f32>> {
        let seq = ids.len();
        let ids = Tensor::new(ids, &Device::Cpu)?;
        let mut x = (self.weight("embed_tokens.weight")?.index_select(&ids, 0)? * 512f64.sqrt())?;
        let signal = (self.linear(&x, "ple.per_layer_model_projection")? / 512f64.sqrt())?
            .reshape((seq, 24, 512))?;
        let signal = self.norm(&signal, "ple.per_layer_projection_norm")?;
        let local = Positions::new(seq, false)?;
        let global = Positions::new(seq, true)?;
        for i in 0..24 {
            let positions = if i % 6 == 5 { &global } else { &local };
            let ple = signal.narrow(1, i, 1)?.squeeze(1)?.contiguous()?;
            x = self.layer(x, &ple, positions, i)?;
        }
        let norm = self.norm(&x, "norm")?;
        let pooled = self
            .linear(&norm, "embedding_projection")?
            .mean(0)?
            .narrow(0, 0, width)?;
        let norm = pooled.sqr()?.sum_all()?.sqrt()?;
        pooled.broadcast_div(&norm)?.to_vec1()
    }

    fn layer(&self, x: Tensor, signal: &Tensor, pos: &Positions, i: usize) -> T<Tensor> {
        let key = |suffix: &str| format!("layers.{i}.{suffix}");
        let norm = |v: &Tensor, suffix: &str| self.norm(v, &key(suffix));
        let proj = |v: &Tensor, suffix: &str| self.linear(v, &key(suffix));
        let input = norm(&x, "input_layernorm")?;
        let attn = self.attention(&input, pos, &key("self_attn"))?;
        let x = (x + norm(&attn, "post_attention_layernorm")?)?;
        let input = norm(&x, "pre_feedforward_layernorm")?;
        let gated = (proj(&input, "mlp.gate_proj")?.gelu()? * proj(&input, "mlp.up_proj")?)?;
        let ff = proj(&gated, "mlp.down_proj")?;
        let x = (x + norm(&ff, "post_feedforward_layernorm")?)?;
        let gated = (proj(&x, "ple_block.per_layer_input_gate")?.gelu()? * signal)?;
        let extra = proj(&gated, "ple_block.per_layer_projection")?;
        let x = (x + norm(&extra, "ple_block.post_per_layer_input_norm")?)?;
        x.broadcast_mul(self.weight(&key("layer_scalar"))?)
    }

    fn attention(&self, x: &Tensor, p: &Positions, base: &str) -> T<Tensor> {
        let n = x.dim(0)?;
        let d = p.width;
        let project = |role: &str, heads: usize| -> T<Tensor> {
            let raw = self
                .linear(x, &format!("{base}.{role}_proj"))?
                .reshape((n, heads, d))?
                .transpose(0, 1)?
                .contiguous()?;
            if role == "v" {
                let ones = Tensor::ones(d, DType::F32, &Device::Cpu)?;
                return rms_norm(&raw, &ones, 1e-6);
            }
            let norm = self.norm(&raw, &format!("{base}.{role}_norm"))?;
            rope(&norm.unsqueeze(0)?, &p.cos, &p.sin)?.squeeze(0)
        };
        let kv = 512 / d;
        let repeat = |t: Tensor| {
            t.unsqueeze(1)?
                .expand((kv, 4 / kv, n, d))?
                .contiguous()?
                .reshape((4, n, d))
        };
        let q = project("q", 4)?;
        let k = repeat(project("k", kv)?)?;
        let v = repeat(project("v", kv)?)?;
        let mut scores = q.matmul(&k.t()?)?;
        if let Some(mask) = &p.mask {
            scores = scores.broadcast_add(mask)?;
        }
        let values = softmax_last_dim(&scores)?
            .matmul(&v)?
            .transpose(0, 1)?
            .contiguous()?
            .reshape((n, 4 * d))?;
        self.linear(&values, &format!("{base}.o_proj"))
    }
}

struct Positions {
    width: usize,
    cos: Tensor,
    sin: Tensor,
    mask: Option<Tensor>,
}
impl Positions {
    fn new(n: usize, global: bool) -> T<Self> {
        let (width, base) = if global {
            (512, 1_000_000f32)
        } else {
            (256, 10_000f32)
        };
        let omega: Vec<_> = (0..width / 2)
            .map(|i| 1. / base.powf((2 * i) as f32 / width as f32))
            .collect();
        let angles: Vec<_> = (0..n)
            .flat_map(|j| omega.iter().map(move |w| *w * j as f32))
            .collect();
        let theta = Tensor::from_vec(angles, (n, width / 2), &Device::Cpu)?;
        let mask = if global || n <= 513 {
            None
        } else {
            let values: Vec<_> = (0..n * n)
                .map(|i| {
                    if (i / n).abs_diff(i % n) > 512 {
                        f32::NEG_INFINITY
                    } else {
                        0.
                    }
                })
                .collect();
            Some(Tensor::from_vec(values, (n, n), &Device::Cpu)?)
        };
        Ok(Self {
            width,
            cos: theta.cos()?,
            sin: theta.sin()?,
            mask,
        })
    }
}
impl EmbedModel for Encoder {
    fn space(&self) -> &str {
        &self.space
    }
    fn tokens(&self, text: &str) -> Result<usize, Error> {
        self.ids(text).map(|v| v.len())
    }
    fn embed(&mut self, batch: Batch<'_>) -> Result<Vec<Vec<f32>>, Error> {
        if !matches!(batch.dimension, 256 | 768) || batch.inputs.len() > 32 || batch.limit > 8192 {
            return Err(problem("Unsupported embedding request"));
        }
        // Separate sequences avoid padding entirely, including for mixed-length batches.
        self.load_weights()?;
        let mut rows = Vec::new();
        for text in batch.inputs {
            let ids = self.ids(text)?;
            if ids.is_empty() || ids.len() > batch.limit {
                return Err(problem("Token budget exceeded"));
            }
            rows.push(self.encode(&ids, batch.dimension).map_err(problem)?);
        }
        ccm_ai::validate(&rows, batch.inputs.len(), batch.dimension)?;
        Ok(rows)
    }
}
