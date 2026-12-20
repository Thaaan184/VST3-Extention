use crate::util::{db_to_linear, linear_to_db, sanitize_sample, Biquad, BiquadMode, OnePoleSmoother};

/// Input Hi-Z conditioning stage tailored for onboard motherboard Line In (e.g. Realtek ALC897):
/// gain trim, optional phase invert, sub-rumble HPF (65 Hz) + 50/60 Hz hum notches,
/// Line-In Bright EQ compensating treble roll-off, and an adaptive noise gate with 4 dB hysteresis.
pub struct InputConditioner {
    sample_rate: f32,
    gain_smoother: OnePoleSmoother,
    bright_mix: OnePoleSmoother,
    hum_mix: OnePoleSmoother,
    gate_mix: OnePoleSmoother,
    phase_invert: bool,
    bright_eq: Biquad,
    rumble_hpf: Biquad,
    notch_50: Biquad,
    notch_60: Biquad,
    gate_bypass: bool,
    open_thresh_db: f32,
    close_thresh_db: f32,
    env_coeff_attack: f32,
    env_coeff_release: f32,
    hold_samples: usize,
    hold_counter: usize,
    gate_open: bool,
    detector_env: f32,
    gate_env: f32,
    gate_att_coeff: f32,
    gate_rel_coeff: f32,
}

impl InputConditioner {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut bright_eq = Biquad::new();
        bright_eq.configure(
            BiquadMode::HighShelf {
                freq_hz: 3200.0,
                q: 0.7,
                gain_db: 4.5,
            },
            sr,
        );
        let mut rumble_hpf = Biquad::new();
        rumble_hpf.configure(BiquadMode::HighPass { freq_hz: 65.0, q: 0.707 }, sr);
        let mut notch_50 = Biquad::new();
        notch_50.configure(BiquadMode::Notch { freq_hz: 50.0, q: 12.0 }, sr);
        let mut notch_60 = Biquad::new();
        notch_60.configure(BiquadMode::Notch { freq_hz: 60.0, q: 12.0 }, sr);

        let mut s = Self {
            sample_rate: sr,
            gain_smoother: OnePoleSmoother::new(1.0, 5.0, sr),
            bright_mix: OnePoleSmoother::new(1.0, 10.0, sr),
            hum_mix: OnePoleSmoother::new(1.0, 10.0, sr),
            gate_mix: OnePoleSmoother::new(1.0, 10.0, sr),
            phase_invert: false,
            bright_eq,
            rumble_hpf,
            notch_50,
            notch_60,
            gate_bypass: false,
            open_thresh_db: -54.0,
            close_thresh_db: -58.0,
            env_coeff_attack: (-1.0 / (0.002 * sr)).exp(),
            env_coeff_release: (-1.0 / (0.050 * sr)).exp(),
            hold_samples: (0.045 * sr) as usize,
            hold_counter: 0,
            gate_open: false,
            detector_env: 0.0,
            gate_env: 0.0,
            gate_att_coeff: 0.0,
            gate_rel_coeff: 0.0,
        };
        s.update(0.0, true, true, false, -54.0, 1.5, 45.0, 120.0, false);
        s
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gain_db: f32,
        bright_eq: bool,
        hum_filter: bool,
        phase_invert: bool,
        gate_thresh_db: f32,
        gate_attack_ms: f32,
        gate_hold_ms: f32,
        gate_release_ms: f32,
        gate_bypass: bool,
    ) {
        self.gain_smoother
            .set_target(db_to_linear(gain_db.clamp(-24.0, 24.0)));
        self.bright_mix.set_target(if bright_eq { 1.0 } else { 0.0 });
        self.hum_mix.set_target(if hum_filter { 1.0 } else { 0.0 });
        self.phase_invert = phase_invert;
        self.gate_bypass = gate_bypass;
        self.gate_mix.set_target(if gate_bypass { 0.0 } else { 1.0 });

        let t = gate_thresh_db.clamp(-80.0, -10.0);
        self.open_thresh_db = t;
        self.close_thresh_db = t - 4.0;
        self.hold_samples = ((gate_hold_ms.clamp(5.0, 500.0) * 0.001) * self.sample_rate) as usize;

        let att_s = gate_attack_ms.clamp(0.2, 50.0) * 0.001 * self.sample_rate;
        let rel_s = gate_release_ms.clamp(5.0, 1000.0) * 0.001 * self.sample_rate;
        self.gate_att_coeff = (-1.0 / att_s.max(1.0)).exp();
        self.gate_rel_coeff = (-1.0 / rel_s.max(1.0)).exp();
    }

    #[inline]
    pub fn is_gate_open(&self) -> bool {
        self.gate_bypass || self.gate_open
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let mut s = sanitize_sample(x) * self.gain_smoother.next();
        if self.phase_invert {
            s = -s;
        }

        // Sub-rumble HPF (65 Hz) + narrow 50 Hz / 60 Hz mains hum notch
        let cleaned = self.notch_60.process(self.notch_50.process(self.rumble_hpf.process(s)));
        let hm = self.hum_mix.next();
        s = s * (1.0 - hm) + cleaned * hm;

        // Compensate passive pickup into low-Z Line-In treble roll-off
        let bright = self.bright_eq.process(s);
        let bm = self.bright_mix.next();
        s = s * (1.0 - bm) + bright * bm;

        // Envelope follower for adaptive gate
        let abs_s = s.abs();
        let det_c = if abs_s > self.detector_env {
            self.env_coeff_attack
        } else {
            self.env_coeff_release
        };
        self.detector_env = abs_s + det_c * (self.detector_env - abs_s);
        let level_db = linear_to_db(self.detector_env);

        if self.gate_open {
            if level_db < self.close_thresh_db {
                if self.hold_counter > 0 {
                    self.hold_counter -= 1;
                } else {
                    self.gate_open = false;
                }
            } else {
                self.hold_counter = self.hold_samples;
            }
        } else if level_db >= self.open_thresh_db {
            self.gate_open = true;
            self.hold_counter = self.hold_samples;
        }

        let target_gate = if self.gate_open { 1.0 } else { 0.0 };
        let g_c = if target_gate > self.gate_env {
            self.gate_att_coeff
        } else {
            self.gate_rel_coeff
        };
        self.gate_env = target_gate + g_c * (self.gate_env - target_gate);

        let gm = self.gate_mix.next();
        let gated = s * self.gate_env;
        sanitize_sample(s * (1.0 - gm) + gated * gm)
    }
}
