use crate::params::OversamplingFactor;
use crate::util::sanitize_sample;

/// 2-path polyphase all-pass IIR half-band stage (HIIR topology, minimum-phase).
/// Provides steep anti-aliasing with minimal group delay (~1.5 samples per 2x stage).
#[derive(Clone, Copy)]
struct HalfBandAllpass2x {
    // Path A (even) and Path B (odd) 1st-order all-pass sections: y = a * (x - y_prev) + x_prev
    a_x: [f32; 2],
    a_y: [f32; 2],
    b_x: [f32; 2],
    b_y: [f32; 2],
    prev_out: f32,
}

impl HalfBandAllpass2x {
    // Standard HIIR 2+2 coefficient pair (~75 dB stopband attenuation)
    const COEFF_A: [f32; 2] = [0.079866426, 0.54535365];
    const COEFF_B: [f32; 2] = [0.28382934, 0.83441189];

    fn new() -> Self {
        Self {
            a_x: [0.0; 2],
            a_y: [0.0; 2],
            b_x: [0.0; 2],
            b_y: [0.0; 2],
            prev_out: 0.0,
        }
    }

    #[inline]
    fn process_allpass_pair(x: f32, coeffs: &[f32; 2], sx: &mut [f32; 2], sy: &mut [f32; 2]) -> f32 {
        let mut v = x;
        for i in 0..2 {
            let y = coeffs[i] * (v - sy[i]) + sx[i];
            sx[i] = v;
            sy[i] = y;
            v = y;
        }
        v
    }

    #[inline]
    fn upsample(&mut self, x: f32) -> [f32; 2] {
        let e = Self::process_allpass_pair(x, &Self::COEFF_A, &mut self.a_x, &mut self.a_y);
        let o = Self::process_allpass_pair(x, &Self::COEFF_B, &mut self.b_x, &mut self.b_y);
        [e, o]
    }

    #[inline]
    fn downsample(&mut self, s0: f32, s1: f32) -> f32 {
        let e = Self::process_allpass_pair(s0, &Self::COEFF_A, &mut self.a_x, &mut self.a_y);
        let o = Self::process_allpass_pair(s1, &Self::COEFF_B, &mut self.b_x, &mut self.b_y);
        let out = 0.5 * (e + o);
        self.prev_out = sanitize_sample(out);
        self.prev_out
    }
}

/// Minimum-phase `1x / 2x / 4x` oversampler wrapping nonlinear waveshapers.
pub struct Oversampler {
    up_2x: HalfBandAllpass2x,
    down_2x: HalfBandAllpass2x,
    up_4x_a: HalfBandAllpass2x,
    up_4x_b: HalfBandAllpass2x,
    down_4x_a: HalfBandAllpass2x,
    down_4x_b: HalfBandAllpass2x,
}

impl Default for Oversampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Oversampler {
    pub fn new() -> Self {
        Self {
            up_2x: HalfBandAllpass2x::new(),
            down_2x: HalfBandAllpass2x::new(),
            up_4x_a: HalfBandAllpass2x::new(),
            up_4x_b: HalfBandAllpass2x::new(),
            down_4x_a: HalfBandAllpass2x::new(),
            down_4x_b: HalfBandAllpass2x::new(),
        }
    }

    #[inline]
    pub fn process_sample<F: FnMut(f32) -> f32>(
        &mut self,
        factor: OversamplingFactor,
        x: f32,
        mut f: F,
    ) -> f32 {
        let x = sanitize_sample(x);
        match factor {
            OversamplingFactor::X1 => sanitize_sample(f(x)),
            OversamplingFactor::X2 => {
                let [u0, u1] = self.up_2x.upsample(x);
                let y0 = f(u0);
                let y1 = f(u1);
                self.down_2x.downsample(y0, y1)
            }
            OversamplingFactor::X4 => {
                let [m0, m1] = self.up_2x.upsample(x);
                let [q0, q1] = self.up_4x_a.upsample(m0);
                let [q2, q3] = self.up_4x_b.upsample(m1);
                let y0 = f(q0);
                let y1 = f(q1);
                let y2 = f(q2);
                let y3 = f(q3);
                let d0 = self.down_4x_a.downsample(y0, y1);
                let d1 = self.down_4x_b.downsample(y2, y3);
                self.down_2x.downsample(d0, d1)
            }
        }
    }
}
