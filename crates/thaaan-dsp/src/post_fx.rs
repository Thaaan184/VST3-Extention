use std::f32::consts::TAU;

use crate::util::{sanitize_sample, Biquad, BiquadMode, OnePoleSmoother};

/// Tracks up to the last 4 tap intervals; resets if gap > 2500 ms.
#[derive(Debug, Clone)]
pub struct TapTempoTracker {
    last_tap_ms: Option<u64>,
    intervals: [f32; 4],
    count: usize,
    cursor: usize,
}

impl Default for TapTempoTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl TapTempoTracker {
    pub fn new() -> Self {
        Self {
            last_tap_ms: None,
            intervals: [0.0; 4],
            count: 0,
            cursor: 0,
        }
    }

    pub fn tap(&mut self, now_ms: u64) -> Option<f32> {
        let Some(prev) = self.last_tap_ms else {
            self.last_tap_ms = Some(now_ms);
            return None;
        };
        let delta = now_ms.saturating_sub(prev);
        self.last_tap_ms = Some(now_ms);
        if delta > 2500 || delta < 20 {
            self.count = 0;
            self.cursor = 0;
            return None;
        }
        let clamped = (delta as f32).clamp(20.0, 2000.0);
        self.intervals[self.cursor] = clamped;
        self.cursor = (self.cursor + 1) % 4;
        self.count = (self.count + 1).min(4);
        let sum: f32 = self.intervals[..self.count].iter().sum();
        Some((sum / self.count as f32).clamp(20.0, 2000.0))
    }
}

/// Stereo LFO-modulated fractional delay Chorus.
pub struct Chorus {
    sample_rate: f32,
    buf: Vec<f32>,
    write_pos: usize,
    phase: f32,
    rate_hz: f32,
    depth: OnePoleSmoother,
    mix: OnePoleSmoother,
}

impl Chorus {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let cap = (0.060 * sr) as usize + 16;
        let mut s = Self {
            sample_rate: sr,
            buf: vec![0.0; cap],
            write_pos: 0,
            phase: 0.0,
            rate_hz: 1.1,
            depth: OnePoleSmoother::new(0.35, 10.0, sr),
            mix: OnePoleSmoother::new(0.0, 10.0, sr),
        };
        s.set_params(1.1, 0.35, 0.30, true);
        s
    }

    pub fn set_params(&mut self, rate_hz: f32, depth: f32, mix: f32, bypass: bool) {
        self.rate_hz = rate_hz.clamp(0.1, 8.0);
        self.depth.set_target(depth.clamp(0.0, 1.0));
        self.mix.set_target(if bypass { 0.0 } else { mix.clamp(0.0, 1.0) });
    }

    #[inline]
    fn read_linear(&self, delay_samples: f32) -> f32 {
        let len = self.buf.len();
        let d = delay_samples.clamp(1.0, (len - 2) as f32);
        let i0 = d.floor() as usize;
        let frac = d - i0 as f32;
        let idx0 = (self.write_pos + len - i0) % len;
        let idx1 = (self.write_pos + len - (i0 + 1)) % len;
        self.buf[idx0] * (1.0 - frac) + self.buf[idx1] * frac
    }

    #[inline]
    pub fn process_stereo(&mut self, x: f32) -> (f32, f32) {
        let x = sanitize_sample(x);
        self.buf[self.write_pos] = x;
        let d = self.depth.next();
        let m = self.mix.next();

        let lfo_l = 0.5 + 0.5 * self.phase.sin();
        let lfo_r = 0.5 + 0.5 * (self.phase + std::f32::consts::FRAC_PI_2).sin();
        self.phase = (self.phase + TAU * self.rate_hz / self.sample_rate) % TAU;

        let base = 0.005 * self.sample_rate;
        let mod_depth = 0.010 * self.sample_rate * d;
        let wl = self.read_linear(base + lfo_l * mod_depth);
        let wr = self.read_linear(base + lfo_r * mod_depth);

        self.write_pos = (self.write_pos + 1) % self.buf.len();
        (
            sanitize_sample(x * (1.0 - m) + wl * m),
            sanitize_sample(x * (1.0 - m) + wr * m),
        )
    }
}

/// Mono/stereo-friendly feedback delay with clamped feedback (`<= 0.92`) and tone damping.
pub struct Delay {
    sample_rate: f32,
    buf: Vec<f32>,
    write_pos: usize,
    delay_samples: OnePoleSmoother,
    feedback: OnePoleSmoother,
    mix: OnePoleSmoother,
    tone_lpf: Biquad,
}

impl Delay {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let cap = (2.1 * sr) as usize + 16;
        let mut s = Self {
            sample_rate: sr,
            buf: vec![0.0; cap],
            write_pos: 0,
            delay_samples: OnePoleSmoother::new(0.36 * sr, 25.0, sr),
            feedback: OnePoleSmoother::new(0.32, 10.0, sr),
            mix: OnePoleSmoother::new(0.0, 10.0, sr),
            tone_lpf: Biquad::new(),
        };
        s.set_params(360.0, 0.32, 4500.0, 0.24, true);
        s
    }

    pub fn set_params(&mut self, time_ms: f32, feedback: f32, tone_hz: f32, mix: f32, bypass: bool) {
        let samp = time_ms.clamp(20.0, 2000.0) * 0.001 * self.sample_rate;
        let fb = feedback.clamp(0.0, 0.92);
        let m = if bypass { 0.0 } else { mix.clamp(0.0, 1.0) };
        if self.write_pos == 0 {
            self.delay_samples.reset(samp);
            self.feedback.reset(fb);
            self.mix.reset(m);
        } else {
            self.delay_samples.set_target(samp);
            self.feedback.set_target(fb);
            self.mix.set_target(m);
        }
        self.tone_lpf.configure(
            BiquadMode::LowPass { freq_hz: tone_hz.clamp(500.0, 14_000.0), q: 0.707 },
            self.sample_rate,
        );
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let x = sanitize_sample(x);
        let len = self.buf.len();
        let d = self.delay_samples.next().clamp(1.0, (len - 2) as f32);
        let fb = self.feedback.next();
        let m = self.mix.next();

        let i0 = d.floor() as usize;
        let frac = d - i0 as f32;
        let idx0 = (self.write_pos + len - i0) % len;
        let idx1 = (self.write_pos + len - (i0 + 1)) % len;
        let delayed = self.buf[idx0] * (1.0 - frac) + self.buf[idx1] * frac;

        let fb_sig = self.tone_lpf.process(delayed);
        self.buf[self.write_pos] = sanitize_sample(x + fb_sig * fb);
        self.write_pos = (self.write_pos + 1) % len;

        sanitize_sample(x * (1.0 - m) + delayed * m)
    }
}

/// 4-channel Hadamard Feedback Delay Network (FDN) stereo reverb.
pub struct StereoReverb {
    lines: [Vec<f32>; 4],
    pos: [usize; 4],
    lp_state: [f32; 4],
    feedback: OnePoleSmoother,
    damping: OnePoleSmoother,
    mix: OnePoleSmoother,
}

impl StereoReverb {
    const BASE_DELAYS_MS: [f32; 4] = [29.7, 37.1, 41.1, 43.7];

    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let lines = Self::BASE_DELAYS_MS.map(|ms| vec![0.0_f32; ((ms * 0.001 * sr) as usize).max(32)]);
        let mut s = Self {
            lines,
            pos: [0; 4],
            lp_state: [0.0; 4],
            feedback: OnePoleSmoother::new(0.75, 15.0, sr),
            damping: OnePoleSmoother::new(0.45, 15.0, sr),
            mix: OnePoleSmoother::new(0.18, 15.0, sr),
        };
        s.set_params(0.42, 0.45, 0.18, false);
        s
    }

    pub fn set_params(&mut self, size: f32, damping: f32, mix: f32, bypass: bool) {
        let fb = 0.45 + size.clamp(0.0, 1.0) * 0.44; // max 0.89
        self.feedback.set_target(fb);
        self.damping.set_target(damping.clamp(0.05, 0.92));
        self.mix.set_target(if bypass { 0.0 } else { mix.clamp(0.0, 1.0) });
    }

    #[inline]
    pub fn process_stereo(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let in_l = sanitize_sample(in_l);
        let in_r = sanitize_sample(in_r);
        let fb = self.feedback.next();
        let damp = self.damping.next();
        let m = self.mix.next();

        let mut d = [0.0_f32; 4];
        for i in 0..4 {
            let raw = self.lines[i][self.pos[i]];
            self.lp_state[i] = sanitize_sample(raw * (1.0 - damp) + self.lp_state[i] * damp);
            d[i] = self.lp_state[i];
        }

        // 4x4 Hadamard orthogonal mixing matrix (scaled by 0.5)
        let h0 = 0.5 * (d[0] + d[1] + d[2] + d[3]);
        let h1 = 0.5 * (d[0] - d[1] + d[2] - d[3]);
        let h2 = 0.5 * (d[0] + d[1] - d[2] - d[3]);
        let h3 = 0.5 * (d[0] - d[1] - d[2] + d[3]);
        let h = [h0, h1, h2, h3];

        let inj = [in_l, in_r, 0.7 * in_l, 0.7 * in_r];
        for i in 0..4 {
            self.lines[i][self.pos[i]] = sanitize_sample(inj[i] * 0.5 + h[i] * fb);
            self.pos[i] = (self.pos[i] + 1) % self.lines[i].len();
        }

        let wet_l = 0.5 * (d[0] + d[2]);
        let wet_r = 0.5 * (d[1] + d[3]);
        (
            sanitize_sample(in_l * (1.0 - m) + wet_l * m),
            sanitize_sample(in_r * (1.0 - m) + wet_r * m),
        )
    }
}

pub struct PostFxChain {
    pub chorus: Chorus,
    pub delay: Delay,
    pub reverb: StereoReverb,
}

impl PostFxChain {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            chorus: Chorus::new(sample_rate),
            delay: Delay::new(sample_rate),
            reverb: StereoReverb::new(sample_rate),
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, mono_in: f32) -> (f32, f32) {
        let delayed = self.delay.process_sample(mono_in);
        let (cl, cr) = self.chorus.process_stereo(delayed);
        self.reverb.process_stereo(cl, cr)
    }
}
