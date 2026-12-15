//! Fusion of lexical, historical and semantic evidence into one attention score per file.
//!
//! Each analysis is a channel. A channel turns a raw count, such as rework lines or risk
//! signals, into a concern on the integer scale `0 ..= SCALE`. The clearance of a channel
//! is `SCALE - concern`. The fused clearance of a file is the exact fraction
//! `product of clearances / SCALE ^ channels`, and the fused concern is one minus it.
//! This is a weighted noisy-OR, computed exactly in `u128` so that ties and order are exact.
//!
//! CMD 0014 states the model and `docs/cmd/proofs/Evidence.lean` proves its properties:
//! the result does not depend on channel order, an analysis that did not run changes
//! nothing, the score is bounded, more evidence never lowers it (so a file that is at
//! least as concerning in every channel ranks at least as high), and the fused concern is
//! at least that of every single channel. The tests below check the same statements on
//! the implementation.
//!
//! A score is a pointer for review, not a defect probability: the weights are calibrated
//! by judgment and the channels are not independent.

/// The concern scale: 10,000 is certain concern.
pub const SCALE: u32 = 10_000;

/// One source of evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    /// Lines added and removed by the change under review.
    Size,
    /// Commits that touched the file in the evolution window.
    Churn,
    /// Short-lived and restored lines, with reversed renames weighted higher, as a percent
    /// of the lines the window changed in the file.
    Rework,
    /// Code lines shared with another place by an exact clone.
    Duplication,
    /// Weighted lexical risk signals.
    Risk,
    /// Files that usually change with this one but did not change this time.
    Coupling,
    /// Near-duplicate code found by embeddings and not explained by an exact clone.
    Semantic,
}

/// Number of channels.
pub const CHANNELS: usize = 7;

impl Channel {
    /// Every channel in report order.
    pub const ALL: [Channel; CHANNELS] = [
        Channel::Size,
        Channel::Churn,
        Channel::Rework,
        Channel::Duplication,
        Channel::Risk,
        Channel::Coupling,
        Channel::Semantic,
    ];

    /// Stable machine name.
    pub fn name(self) -> &'static str {
        match self {
            Channel::Size => "size",
            Channel::Churn => "churn",
            Channel::Rework => "rework",
            Channel::Duplication => "duplication",
            Channel::Risk => "risk",
            Channel::Coupling => "coupling",
            Channel::Semantic => "semantic",
        }
    }

    /// Weight `w <= SCALE` and half-saturation `k > 0` of the evidence-v1 calibration.
    /// A raw count of `k` gives half of the weight.
    pub fn calibration(self) -> (u32, u64) {
        match self {
            Channel::Size => (5_000, 300),
            Channel::Churn => (5_000, 8),
            Channel::Rework => (8_000, 30),
            Channel::Duplication => (6_000, 60),
            Channel::Risk => (10_000, 8),
            Channel::Coupling => (6_000, 3),
            Channel::Semantic => (5_000, 2),
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Calibrates a raw count: `SCALE * x / (x + k)`. Zero for zero, below `SCALE`, monotone.
pub fn saturate(k: u64, x: u64) -> u32 {
    let k = k.max(1);
    let value = u128::from(SCALE) * u128::from(x) / (u128::from(x) + u128::from(k));
    value as u32
}

/// Concern of `channel` for raw count `x`: `w * saturate(k, x) / SCALE`.
pub fn concern(channel: Channel, x: u64) -> u32 {
    let (w, k) = channel.calibration();
    (u64::from(w) * u64::from(saturate(k, x)) / u64::from(SCALE)) as u32
}

/// Raw evidence of one file, by channel. A channel whose analysis did not run stays zero,
/// which the model proves neutral.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Profile {
    /// Raw counts indexed by `Channel as usize`.
    pub raw: [u64; CHANNELS],
}

impl Profile {
    /// Adds `x` to the raw count of `channel`, saturating at `u64::MAX`.
    pub fn add(&mut self, channel: Channel, x: u64) {
        let slot = &mut self.raw[channel.index()];
        *slot = slot.saturating_add(x);
    }

    /// Concern of every channel.
    pub fn concerns(&self) -> [u32; CHANNELS] {
        Channel::ALL.map(|c| concern(c, self.raw[c.index()]))
    }

    /// Fuses the channel concerns.
    pub fn fuse(&self) -> Fused {
        fuse(&self.concerns())
    }
}

/// Exact fused clearance over a fixed number of channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fused {
    /// Product of the channel clearances.
    pub clearance: u128,
    /// Number of fused channels; the denominator is `SCALE ^ channels`.
    pub channels: u32,
}

impl Fused {
    /// Fused concern in `0.0 ..= 1.0`, for display. Ranking uses `cmp` instead.
    pub fn concern(self) -> f64 {
        1.0 - self.clearance as f64 / denominator(self.channels) as f64
    }

    /// Orders by fused concern, highest first, comparing exact fractions. Both sides are
    /// raised to the larger channel count, so no product exceeds `SCALE ^ 8`.
    pub fn cmp_concern(self, other: Fused) -> std::cmp::Ordering {
        let most = self.channels.max(other.channels);
        let a = self.clearance * denominator(most - self.channels);
        let b = other.clearance * denominator(most - other.channels);
        a.cmp(&b)
    }
}

fn denominator(channels: u32) -> u128 {
    u128::from(SCALE).pow(channels)
}

/// Fuses concerns of at most eight channels; larger concerns are clamped to `SCALE`.
///
/// # Panics
///
/// Panics when more than eight concerns are given, because the exact product would
/// overflow `u128`. Callers pass a fixed channel array.
pub fn fuse(concerns: &[u32]) -> Fused {
    assert!(
        concerns.len() <= 8,
        "at most eight channels fit the exact product"
    );
    let clearance = concerns
        .iter()
        .map(|&c| u128::from(SCALE - c.min(SCALE)))
        .product();
    Fused {
        clearance,
        channels: concerns.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLES: [u32; 6] = [0, 1, 2_500, 5_000, 9_999, 10_000];

    #[test]
    fn order_does_not_matter() {
        for a in SAMPLES {
            for b in SAMPLES {
                for c in SAMPLES {
                    assert_eq!(fuse(&[a, b, c]), fuse(&[c, a, b]));
                    assert_eq!(fuse(&[a, b, c]), fuse(&[b, c, a]));
                }
            }
        }
    }

    #[test]
    fn an_absent_analysis_is_neutral_and_keeps_the_ranking() {
        for a in SAMPLES {
            for b in SAMPLES {
                let with = fuse(&[a, b, 0]);
                assert_eq!(with.concern(), fuse(&[a, b]).concern());
                for c in SAMPLES {
                    assert_eq!(
                        fuse(&[a, b, 0]).cmp_concern(fuse(&[c, b, 0])),
                        fuse(&[a, b]).cmp_concern(fuse(&[c, b]))
                    );
                }
            }
        }
    }

    #[test]
    fn fused_concern_is_bounded_and_dominates_every_channel() {
        for a in SAMPLES {
            for b in SAMPLES {
                let fused = fuse(&[a, b]).concern();
                assert!((0.0..=1.0).contains(&fused));
                let most = f64::from(a.max(b)) / f64::from(SCALE);
                assert!(fused + 1e-12 >= most);
            }
        }
        assert_eq!(fuse(&[SCALE, 0, 3]).concern(), 1.0);
    }

    #[test]
    fn more_evidence_never_lowers_the_score() {
        for a in SAMPLES {
            for b in SAMPLES {
                for c in SAMPLES.iter().filter(|&&c| c >= a) {
                    let low = fuse(&[a, b]);
                    let high = fuse(&[*c, b]);
                    assert_ne!(high.cmp_concern(low), std::cmp::Ordering::Greater);
                }
            }
        }
    }

    #[test]
    fn full_profiles_compare_without_overflow() {
        let none = fuse(&[0; 8]);
        let some = fuse(&[1, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(some.cmp_concern(none), std::cmp::Ordering::Less);
        assert_eq!(
            fuse(&[0; 7]).cmp_concern(fuse(&[0; 2])),
            std::cmp::Ordering::Equal
        );
        assert_eq!(
            fuse(&[5, 0]).cmp_concern(fuse(&[5; 1])),
            std::cmp::Ordering::Equal
        );
    }

    #[test]
    fn calibration_is_zero_bounded_and_monotone() {
        for channel in Channel::ALL {
            let (w, k) = channel.calibration();
            assert!(w <= SCALE && k > 0);
            assert_eq!(concern(channel, 0), 0);
            let mut previous = 0;
            for x in [1, 2, 5, 10, 100, 1_000, 1 << 40, u64::MAX] {
                let c = concern(channel, x);
                assert!(c >= previous && c <= w);
                previous = c;
            }
        }
        assert_eq!(saturate(8, 8), SCALE / 2);
    }

    #[test]
    fn profiles_add_and_fuse() {
        let mut p = Profile::default();
        p.add(Channel::Risk, 8);
        p.add(Channel::Rework, u64::MAX);
        p.add(Channel::Rework, 1);
        assert_eq!(p.raw[Channel::Rework as usize], u64::MAX);
        assert_eq!(p.concerns()[Channel::Risk as usize], 5_000);
        assert!(p.fuse().concern() > 0.5);
    }
}
