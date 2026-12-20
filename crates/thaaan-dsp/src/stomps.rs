use crate::util::{db_to_linear, linear_to_db, sanitize_sample, Biquad, BiquadMode, OnePoleSmoother};

/// Soft-knee VCA Compressor stompbox.
pub struct Compressor {
    sample_rate: f32,
    threshold_db: f32,
    ratio: f32,
    att_coeff: f32,
    rel_coeff: f32,
    makeup: OnePoleSmoother,
    wet_mix: OnePoleSmoother,
    env_db: f32,
}

impl Compressor {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut s = Self {
            sample_rate: sr,
            threshold_db: -18.0,
            ratio: 3.0,
            att_coeff: 0.0,
            rel_coeff: 0.0,
            makeup: OnePoleSmoother::new(1.0, 10.0, sr),
            wet_mix: OnePoleSmoother::new(0.0, 10.0, sr),
            env_db: -120.0,
        };
        s.set_params(-18.0, 3.0, 8.0, 90.0, 2.0, true);
        s
    }

    pub fn set_params(
        &mut self,
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
        bypass: bool,
    ) {
        self.threshold_db = threshold_db.clamp(-50.0, 0.0);
        self.ratio = ratio.clamp(1.0, 12.0);
        self.att_coeff = (-1.0 / (attack_ms.clamp(0.5, 100.0) * 0.001 * self.sample_rate)).exp();
        self.rel_coeff = (-1.0 / (release_ms.clamp(5.0, 1000.0) * 0.001 * self.sample_rate)).exp();
        self.makeup.set_target(db_to_linear(makeup_db.clamp(-12.0, 24.0)));
        self.wet_mix.set_target(if bypass { 0.0 } else { 1.0 });
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let x = sanitize_sample(x);
        let in_db = linear_to_db(x);
        let c = if in_db > self.env_db {
            self.att_coeff
        } else {
            self.rel_coeff
        };
        self.env_db = in_db + c * (self.env_db - in_db);

        let knee = 4.0_f32;
        let over = self.env_db - self.threshold_db;
        let gain_red_db = if 2.0 * over < -knee {
            0.0
        } else if 2.0 * over.abs() <= knee {
            let xk = over + knee * 0.5;
            (1.0 / self.ratio - 1.0) * (xk * xk) / (2.0 * knee)
        } else {
            over * (1.0 / self.ratio - 1.0)
        };

        let comp = x * db_to_linear(gain_red_db) * self.makeup.next();
        let m = self.wet_mix.next();
        sanitize_sample(x * (1.0 - m) + comp * m)
    }
}

/// Tube-Screamer style Overdrive: mid-hump pre-emphasis + asymmetric soft clipping + tone filter.
pub struct Overdrive {
    sample_rate: f32,
    pre_hpf: Biquad,
    mid_hump: Biquad,
    tone_lpf: Biquad,
    drive: OnePoleSmoother,
    level: OnePoleSmoother,
    wet_mix: OnePoleSmoother,
}

impl Overdrive {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut pre_hpf = Biquad::new();
        pre_hpf.configure(BiquadMode::HighPass { freq_hz: 120.0, q: 0.707 }, sr);
        let mut mid_hump = Biquad::new();
        mid_hump.configure(
            BiquadMode::Peaking { freq_hz: 720.0, q: 1.1, gain_db: 6.0 },
            sr,
        );
        let mut s = Self {
            sample_rate: sr,
            pre_hpf,
            mid_hump,
            tone_lpf: Biquad::new(),
            drive: OnePoleSmoother::new(4.0, 10.0, sr),
            level: OnePoleSmoother::new(0.65, 10.0, sr),
            wet_mix: OnePoleSmoother::new(0.0, 10.0, sr),
        };
        s.set_params(0.45, 0.55, 0.65, true);
        s
    }

    pub fn set_params(&mut self, drive: f32, tone: f32, level: f32, bypass: bool) {
        let d = drive.clamp(0.0, 1.0);
        self.drive.set_target(1.5 + d * 18.0);
        let cutoff = 900.0 + tone.clamp(0.0, 1.0) * 5100.0;
        self.tone_lpf.configure(BiquadMode::LowPass { freq_hz: cutoff, q: 0.707 }, self.sample_rate);
        self.level.set_target(level.clamp(0.0, 1.5));
        self.wet_mix.set_target(if bypass { 0.0 } else { 1.0 });
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let x = sanitize_sample(x);
        let pre = self.mid_hump.process(self.pre_hpf.process(x));
        let driven = pre * self.drive.next();
        // Asymmetric diode soft-clip
        let shaped = (driven + 0.08).tanh() - 0.08_f32.tanh();
        let toned = self.tone_lpf.process(shaped) * self.level.next();
        let m = self.wet_mix.next();
        sanitize_sample(x * (1.0 - m) + toned * m)
    }
}

/// Hard-clipping Distortion stompbox.
pub struct Distortion {
    sample_rate: f32,
    pre_hpf: Biquad,
    tone_lpf: Biquad,
    gain: OnePoleSmoother,
    level: OnePoleSmoother,
    wet_mix: OnePoleSmoother,
}

impl Distortion {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut pre_hpf = Biquad::new();
        pre_hpf.configure(BiquadMode::HighPass { freq_hz: 90.0, q: 0.707 }, sr);
        let mut s = Self {
            sample_rate: sr,
            pre_hpf,
            tone_lpf: Biquad::new(),
            gain: OnePoleSmoother::new(8.0, 10.0, sr),
            level: OnePoleSmoother::new(0.55, 10.0, sr),
            wet_mix: OnePoleSmoother::new(0.0, 10.0, sr),
        };
        s.set_params(0.6, 0.5, 0.55, true);
        s
    }

    pub fn set_params(&mut self, gain: f32, tone: f32, level: f32, bypass: bool) {
        self.gain.set_target(3.0 + gain.clamp(0.0, 1.0) * 35.0);
        let cutoff = 1100.0 + tone.clamp(0.0, 1.0) * 6500.0;
        self.tone_lpf.configure(BiquadMode::LowPass { freq_hz: cutoff, q: 0.75 }, self.sample_rate);
        self.level.set_target(level.clamp(0.0, 1.5));
        self.wet_mix.set_target(if bypass { 0.0 } else { 1.0 });
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let x = sanitize_sample(x);
        let pre = self.pre_hpf.process(x) * self.gain.next();
        // Hard-edged diode clip with smooth knee
        let clipped = pre.clamp(-0.65, 0.65) * 0.65 + (pre * 0.8).tanh() * 0.35;
        let toned = self.tone_lpf.process(clipped) * self.level.next();
        let m = self.wet_mix.next();
        sanitize_sample(x * (1.0 - m) + toned * m)
    }
}

pub struct StompChain {
    pub comp: Compressor,
    pub od: Overdrive,
    pub dist: Distortion,
}

impl StompChain {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            comp: Compressor::new(sample_rate),
            od: Overdrive::new(sample_rate),
            dist: Distortion::new(sample_rate),
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let x = self.comp.process_sample(x);
        let x = self.od.process_sample(x);
        self.dist.process_sample(x)
    }
}
