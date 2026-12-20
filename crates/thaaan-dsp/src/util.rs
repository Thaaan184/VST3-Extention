use std::f32::consts::PI;

/// Minimum dB floor used across meters and gain conversions.
pub const DB_FLOOR: f32 = -120.0;

/// Converts decibels to linear amplitude.
#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if db <= DB_FLOOR {
        0.0
    } else {
        10.0_f32.powf(db * 0.05)
    }
}

/// Converts linear amplitude to decibels, floored at `-120.0 dB`.
#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let abs = linear.abs();
    if !abs.is_finite() || abs <= 1e-6 {
        DB_FLOOR
    } else {
        (20.0 * abs.log10()).max(DB_FLOOR)
    }
}

/// Flushes NaN, Inf, and subnormal/denormal values to `0.0`.
#[inline]
pub fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

/// Exponential one-pole parameter smoother preventing zipper noise on the audio thread.
#[derive(Debug, Clone, Copy)]
pub struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    /// Creates a new smoother initialized to `initial` with `time_ms` time constant.
    pub fn new(initial: f32, time_ms: f32, sample_rate: f32) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 0.0,
        };
        s.set_time(time_ms, sample_rate);
        s
    }

    pub fn set_time(&mut self, time_ms: f32, sample_rate: f32) {
        let tau = (time_ms * 0.001).max(0.0001) * sample_rate.max(1.0);
        self.coeff = (-1.0 / tau).exp();
    }

    #[inline]
    pub fn set_target(&mut self, target: f32) {
        self.target = sanitize_sample(target);
    }

    #[inline]
    pub fn reset(&mut self, value: f32) {
        let v = sanitize_sample(value);
        self.current = v;
        self.target = v;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        self.current = self.target + self.coeff * (self.current - self.target);
        self.current = sanitize_sample(self.current);
        self.current
    }

    #[inline]
    pub fn current(&self) -> f32 {
        self.current
    }
}

/// Supported RBJ biquad filter modes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BiquadMode {
    LowPass { freq_hz: f32, q: f32 },
    HighPass { freq_hz: f32, q: f32 },
    BandPass { freq_hz: f32, q: f32 },
    Notch { freq_hz: f32, q: f32 },
    Peaking { freq_hz: f32, q: f32, gain_db: f32 },
    LowShelf { freq_hz: f32, q: f32, gain_db: f32 },
    HighShelf { freq_hz: f32, q: f32, gain_db: f32 },
}

/// Transposed Direct Form II biquad IIR filter.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::new()
    }
}

impl Biquad {
    pub fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn configure(&mut self, mode: BiquadMode, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let nyq_limit = sr * 0.49;

        let (b0, b1, b2, a0, a1, a2) = match mode {
            BiquadMode::LowPass { freq_hz, q } => {
                let w0 = 2.0 * PI * freq_hz.clamp(10.0, nyq_limit) / sr;
                let cos_w0 = w0.cos();
                let alpha = w0.sin() / (2.0 * q.max(0.1));
                let b1 = 1.0 - cos_w0;
                let b0 = b1 * 0.5;
                (b0, b1, b0, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
            }
            BiquadMode::HighPass { freq_hz, q } => {
                let w0 = 2.0 * PI * freq_hz.clamp(10.0, nyq_limit) / sr;
                let cos_w0 = w0.cos();
                let alpha = w0.sin() / (2.0 * q.max(0.1));
                let b1 = -(1.0 + cos_w0);
                let b0 = (1.0 + cos_w0) * 0.5;
                (b0, b1, b0, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
            }
            BiquadMode::BandPass { freq_hz, q } => {
                let w0 = 2.0 * PI * freq_hz.clamp(10.0, nyq_limit) / sr;
                let cos_w0 = w0.cos();
                let alpha = w0.sin() / (2.0 * q.max(0.1));
                (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
            }
            BiquadMode::Notch { freq_hz, q } => {
                let w0 = 2.0 * PI * freq_hz.clamp(10.0, nyq_limit) / sr;
                let cos_w0 = w0.cos();
                let alpha = w0.sin() / (2.0 * q.max(0.1));
                (1.0, -2.0 * cos_w0, 1.0, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
            }
            BiquadMode::Peaking { freq_hz, q, gain_db } => {
                let w0 = 2.0 * PI * freq_hz.clamp(10.0, nyq_limit) / sr;
                let cos_w0 = w0.cos();
                let alpha = w0.sin() / (2.0 * q.max(0.1));
                let a = 10.0_f32.powf(gain_db / 40.0);
                (
                    1.0 + alpha * a,
                    -2.0 * cos_w0,
                    1.0 - alpha * a,
                    1.0 + alpha / a,
                    -2.0 * cos_w0,
                    1.0 - alpha / a,
                )
            }
            BiquadMode::LowShelf { freq_hz, q, gain_db } => {
                let w0 = 2.0 * PI * freq_hz.clamp(10.0, nyq_limit) / sr;
                let cos_w0 = w0.cos();
                let sin_w0 = w0.sin();
                let a = 10.0_f32.powf(gain_db / 40.0);
                let alpha = sin_w0 / (2.0 * q.max(0.1));
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
            BiquadMode::HighShelf { freq_hz, q, gain_db } => {
                let w0 = 2.0 * PI * freq_hz.clamp(10.0, nyq_limit) / sr;
                let cos_w0 = w0.cos();
                let sin_w0 = w0.sin();
                let a = 10.0_f32.powf(gain_db / 40.0);
                let alpha = sin_w0 / (2.0 * q.max(0.1));
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
        };

        let inv_a0 = 1.0 / a0;
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let x = sanitize_sample(x);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample(self.b2 * x - self.a2 * y);
        sanitize_sample(y)
    }
}
