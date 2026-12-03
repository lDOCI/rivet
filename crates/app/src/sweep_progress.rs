//! Estimated time in the current vibration sweep, anchored to Klipper messages.
use std::time::Instant;

#[derive(Default)]
pub struct Progress {
    active: bool,
    hi: f64,
    rate: f64,
    axis: String,
    phase: &'static str,
    sample: Option<(Instant, f64)>,
}
impl Progress {
    pub fn begin(&mut self, lo: f64, hi: f64, seconds: f64) {
        *self = Self {
            active: true,
            hi,
            rate: ((hi - lo) / seconds.max(0.1)).max(0.1),
            axis: String::new(),
            phase: "preparing",
            sample: None,
        };
    }
    pub fn finish(&mut self) {
        *self = Self::default();
    }
    pub fn feed(&mut self, line: &str, now: Instant) {
        if !self.active {
            return;
        }
        if let Some((_, rest)) = line.split_once("Testing axis ") {
            self.axis = rest.trim().to_ascii_uppercase();
            self.sample = None;
            self.phase = "preparing";
        } else if let Some((_, rest)) = line.split_once("Testing frequency ") {
            if let Some(freq) = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|f| f.is_finite())
            {
                self.sample = Some((now, ((self.hi - freq) / self.rate).max(0.0)));
                self.phase = "sweep";
            }
        } else if line.contains("Calculating the best input shaper") {
            self.phase = "calculating";
            self.sample = None;
        } else if line.contains("Re-enabled [input_shaper]") {
            self.phase = "waiting";
            self.sample = None;
        }
    }
    pub fn view(&self, now: Instant) -> (&'static str, i32, &str) {
        if !self.active {
            return ("", -1, "");
        }
        let seconds = self
            .sample
            .map(|(at, left)| {
                (left - now.saturating_duration_since(at).as_secs_f64())
                    .ceil()
                    .max(0.0) as i32
            })
            .unwrap_or(-1);
        let phase = if self.phase == "sweep" && seconds == 0 {
            "waiting"
        } else {
            self.phase
        };
        (phase, seconds, &self.axis)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn countdown_starts_with_frequency_and_resets_per_axis_without_claiming_completion() {
        let now = Instant::now();
        let mut p = Progress::default();
        p.begin(5.0, 105.0, 100.0);
        assert_eq!(p.view(now).0, "preparing");
        p.feed("// Testing axis x", now);
        p.feed("// Testing frequency 15 Hz", now);
        assert_eq!(p.view(now + Duration::from_secs(5)), ("sweep", 85, "X"));
        assert_eq!(p.view(now + Duration::from_secs(100)).0, "waiting");
        p.feed("// Testing axis y", now + Duration::from_secs(101));
        assert_eq!(p.view(now + Duration::from_secs(101)).0, "preparing");
        p.feed("// Testing frequency 5 Hz", now + Duration::from_secs(102));
        assert_eq!(p.view(now + Duration::from_secs(102)), ("sweep", 100, "Y"));
        p.feed(
            "// Calculating the best input shaper parameters for x axis",
            now,
        );
        assert_eq!(p.view(now).0, "calculating");
        p.finish();
        assert_eq!(p.view(now), ("", -1, ""));
        p.feed("// Testing frequency 20 Hz", now);
        assert_eq!(p.view(now), ("", -1, ""));
    }
}
