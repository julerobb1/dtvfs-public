use std::io::{self, IsTerminal, Write};
use std::time::{Duration, Instant};

use crate::disk::format_bytes;

/// Periodic stderr progress line for long scans and extracts.
pub struct StderrProgress {
    label: String,
    started: Instant,
    last: Instant,
    enabled: bool,
    finished: bool,
}

impl StderrProgress {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            started: Instant::now(),
            last: Instant::now()
                .checked_sub(Duration::from_secs(1))
                .unwrap_or_else(Instant::now),
            enabled: io::stderr().is_terminal(),
            finished: false,
        }
    }

    pub fn report(&mut self, done: u64, total: u64) {
        if !self.enabled {
            return;
        }
        let now = Instant::now();
        let is_done = total > 0 && done >= total;
        if !is_done && now.duration_since(self.last) < Duration::from_millis(250) {
            return;
        }
        let elapsed = now.duration_since(self.started).as_secs_f64().max(0.001);
        let speed = done as f64 / elapsed;
        let eta = if speed > 1.0 && total > done {
            format_secs((total - done) as f64 / speed)
        } else {
            "--".into()
        };
        let pct = if total > 0 {
            100.0 * done as f64 / total as f64
        } else {
            0.0
        };
        eprint!(
            "\r{}  {:>5.1}%  {} / {}  {}/s  ETA {eta}    ",
            self.label,
            pct,
            format_bytes(done),
            format_bytes(total),
            format_bytes(speed as u64),
        );
        let _ = io::stderr().flush();
        self.last = now;
        if is_done && !self.finished {
            eprintln!();
            self.finished = true;
        }
    }
}

fn format_secs(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    if h > 0 {
        format!("{h}h{m:02}m")
    } else if m > 0 {
        format!("{m}m{sec:02}s")
    } else {
        format!("{sec}s")
    }
}
