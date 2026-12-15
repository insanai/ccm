//! A progress line on standard error for slow optional analyses.
//!
//! The line appears only when standard error is a terminal and the work has already taken
//! `DELAY`. Ordinary counting finishes well before that, so it never shows a progress line.
//! The line is redrawn at most ten times a second and erased when the work ends.
use std::io::{IsTerminal, Write};
#[cfg(feature = "semantic")]
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

/// Work shorter than this shows no progress at all.
const DELAY: Duration = Duration::from_secs(1);
/// Minimum time between two redraws.
const REDRAW: Duration = Duration::from_millis(100);

/// One progress line. Dropping it erases the line if it was drawn.
pub(crate) struct Progress {
    label: &'static str,
    start: Instant,
    last: Option<Instant>,
    enabled: bool,
}

impl Progress {
    /// Starts timing `label`. `CCM_PROGRESS=0` turns the line off.
    pub(crate) fn new(label: &'static str) -> Self {
        let disabled = std::env::var_os("CCM_PROGRESS").is_some_and(|v| v == "0");
        Self {
            label,
            start: Instant::now(),
            last: None,
            enabled: !disabled && std::io::stderr().is_terminal(),
        }
    }

    /// Reports `done` of `total` units, with a free-form `detail`; `total` 0 means unknown.
    pub(crate) fn update(&mut self, done: usize, total: usize, unit: &str, detail: &str) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.start);
        if !self.enabled
            || elapsed < DELAY
            || self.last.is_some_and(|t| now.duration_since(t) < REDRAW)
        {
            return;
        }
        self.last = Some(now);
        let line = line(self.label, done, total, unit, detail, elapsed);
        let mut err = std::io::stderr().lock();
        let _ = write!(err, "\r\x1b[2K{line}");
        let _ = err.flush();
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if self.last.is_some() {
            let mut err = std::io::stderr().lock();
            let _ = write!(err, "\r\x1b[2K");
            let _ = err.flush();
        }
    }
}

/// A message for one blocking step, such as loading a model, that reports no progress of
/// its own. A timer thread draws it after `DELAY`; dropping the handle erases it.
#[cfg(feature = "semantic")]
pub(crate) struct Pending {
    done: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Starts timing a blocking step described by `message`.
#[cfg(feature = "semantic")]
pub(crate) fn pending(message: &'static str) -> Pending {
    let done = Arc::new(AtomicBool::new(false));
    let thread = Progress::new(message).enabled.then(|| {
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let mut line = Progress::new(message);
            while !done.load(Ordering::Relaxed) {
                line.update(0, 0, "", "");
                std::thread::sleep(REDRAW);
            }
        })
    });
    Pending { done, thread }
}

#[cfg(feature = "semantic")]
impl Drop for Pending {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Formats one line: label, a bar when the total is known, counts, rate and time.
fn line(label: &str, done: usize, total: usize, unit: &str, detail: &str, t: Duration) -> String {
    let seconds = t.as_secs_f64();
    let mut text = format!("{label} ");
    if total > 0 {
        let fraction = (done as f64 / total as f64).clamp(0.0, 1.0);
        let filled = (fraction * 24.0).round() as usize;
        text.push('[');
        text.extend(std::iter::repeat_n('#', filled));
        text.extend(std::iter::repeat_n('.', 24 - filled));
        text.push_str(&format!("] {done}/{total} {unit} {:.0}%", fraction * 100.0));
        if done > 0 && done < total {
            let left = seconds / done as f64 * (total - done) as f64;
            text.push_str(&format!(", about {} left", clock(left)));
        }
    } else if !unit.is_empty() {
        text.push_str(&format!("{done} {unit}"));
    } else {
        text.pop();
    }
    if !detail.is_empty() {
        text.push_str(", ");
        text.push_str(detail);
    }
    text.push_str(&format!(" ({})", clock(seconds)));
    text
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}h{:02}m", s / 3600, s / 60 % 60)
    } else {
        format!("{}m{:02}s", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_show_bar_estimate_and_detail() {
        let t = Duration::from_secs(30);
        let text = line("Embedding", 1, 4, "files", "12 chunks", t);
        assert!(text.starts_with("Embedding [######..................] 1/4 files 25%"));
        assert!(text.contains("about 1m30s left"));
        assert!(text.ends_with(", 12 chunks (0m30s)"));
        assert_eq!(
            line("Walking", 7, 0, "commits", "", t),
            "Walking 7 commits (0m30s)"
        );
        assert_eq!(clock(3725.0), "1h02m");
        assert_eq!(line("Loading", 0, 0, "", "", t), "Loading (0m30s)");
    }
}
