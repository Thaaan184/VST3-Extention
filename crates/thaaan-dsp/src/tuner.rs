use crate::util::sanitize_sample;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TunerReading {
    pub freq_hz: f32,
    pub midi_note: i16,
    pub cents: f32,
    pub locked: bool,
}

impl Default for TunerReading {
    fn default() -> Self {
        Self {
            freq_hz: 0.0,
            midi_note: -1,
            cents: 0.0,
            locked: false,
        }
    }
}

/// Zero-allocation YIN pitch detector tuned for guitar fundamentals (60 Hz .. 1200 Hz).
pub struct YinTuner {
    sample_rate: f32,
    ring: Vec<f32>,
    write_pos: usize,
    analysis_buf: Vec<f32>,
    yin_buf: Vec<f32>,
}

impl YinTuner {
    const WINDOW_SIZE: usize = 2048;
    const RING_SIZE: usize = 4096;

    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(8_000.0),
            ring: vec![0.0; Self::RING_SIZE],
            write_pos: 0,
            analysis_buf: vec![0.0; Self::WINDOW_SIZE],
            yin_buf: vec![0.0; Self::WINDOW_SIZE / 2],
        }
    }

    #[inline]
    pub fn push_block(&mut self, samples: &[f32]) {
        for &s in samples {
            self.ring[self.write_pos] = sanitize_sample(s);
            self.write_pos = (self.write_pos + 1) % Self::RING_SIZE;
        }
    }

    pub fn analyze(&mut self) -> TunerReading {
        let n = Self::WINDOW_SIZE;
        let half = n / 2;
        let start = (self.write_pos + Self::RING_SIZE - n) % Self::RING_SIZE;
        let mut energy = 0.0_f32;
        for i in 0..n {
            let v = self.ring[(start + i) % Self::RING_SIZE];
            self.analysis_buf[i] = v;
            energy += v * v;
        }
        let rms = (energy / n as f32).sqrt();
        if rms < 0.0018 {
            return TunerReading::default();
        }

        let min_tau = ((self.sample_rate / 1200.0).floor() as usize).max(4);
        let max_tau = ((self.sample_rate / 55.0).ceil() as usize).min(half - 2);

        self.yin_buf[0] = 1.0;
        let mut running_sum = 0.0_f32;

        for tau in 1..half {
            let mut diff = 0.0_f32;
            for j in 0..half {
                let d = self.analysis_buf[j] - self.analysis_buf[j + tau];
                diff += d * d;
            }
            running_sum += diff;
            self.yin_buf[tau] = if running_sum > 1e-12 {
                diff * (tau as f32) / running_sum
            } else {
                1.0
            };
        }

        let threshold = 0.15_f32;
        let mut best_tau = None;
        for tau in min_tau..=max_tau {
            if self.yin_buf[tau] < threshold {
                let mut t = tau;
                while t + 1 <= max_tau && self.yin_buf[t + 1] < self.yin_buf[t] {
                    t += 1;
                }
                best_tau = Some(t);
                break;
            }
        }

        let Some(tau) = best_tau else {
            return TunerReading::default();
        };

        // Parabolic interpolation around tau
        let better_tau = if tau > 1 && tau + 1 < half {
            let s0 = self.yin_buf[tau - 1];
            let s1 = self.yin_buf[tau];
            let s2 = self.yin_buf[tau + 1];
            let denom = 2.0 * (2.0 * s1 - s2 - s0);
            if denom.abs() > 1e-9 {
                tau as f32 + (s2 - s0) / denom
            } else {
                tau as f32
            }
        } else {
            tau as f32
        };

        if better_tau <= 0.0 {
            return TunerReading::default();
        }

        let freq_hz = self.sample_rate / better_tau;
        if !(55.0..=1250.0).contains(&freq_hz) {
            return TunerReading::default();
        }

        let midi_float = 69.0 + 12.0 * (freq_hz / 440.0).log2();
        let midi_note = midi_float.round() as i16;
        let cents = (midi_float - midi_note as f32) * 100.0;

        TunerReading {
            freq_hz,
            midi_note,
            cents,
            locked: true,
        }
    }
}
