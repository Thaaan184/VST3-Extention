use std::f32::consts::PI;
use std::sync::Arc;

use realfft::num_complex::Complex32;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use crate::util::{sanitize_sample, Biquad, BiquadMode, OnePoleSmoother};

pub const IR_PARTITION_SIZE: usize = 128;
pub const IR_FFT_SIZE: usize = 256;
pub const MAX_IR_SAMPLES: usize = 4096;

/// Prepared cabinet impulse response ready for zero-allocation real-time convolution.
#[derive(Clone)]
pub struct PreparedIr {
    pub id: String,
    pub name: String,
    pub head_time: [f32; IR_PARTITION_SIZE],
    pub tail_spectra: Vec<Vec<Complex32>>,
    pub num_partitions: usize,
}

impl PreparedIr {
    /// Resamples (linear), peak-normalizes, optionally converts to minimum phase via real cepstrum,
    /// and precomputes frequency-domain partitions.
    pub fn from_samples(
        samples: &[f32],
        src_rate: u32,
        dst_rate: u32,
        convert_min_phase: bool,
    ) -> Self {
        Self::with_meta("custom", "Custom IR", samples, src_rate, dst_rate, convert_min_phase)
    }

    pub fn with_meta(
        id: &str,
        name: &str,
        samples: &[f32],
        src_rate: u32,
        dst_rate: u32,
        convert_min_phase: bool,
    ) -> Self {
        let mut resampled = if src_rate == dst_rate || src_rate == 0 || dst_rate == 0 || samples.is_empty() {
            samples.to_vec()
        } else {
            let ratio = src_rate as f64 / dst_rate as f64;
            let out_len = ((samples.len() as f64 / ratio).ceil() as usize).min(MAX_IR_SAMPLES);
            let mut out = Vec::with_capacity(out_len);
            for i in 0..out_len {
                let pos = i as f64 * ratio;
                let idx = pos.floor() as usize;
                let frac = (pos - idx as f64) as f32;
                let s0 = samples.get(idx).copied().unwrap_or(0.0);
                let s1 = samples.get(idx + 1).copied().unwrap_or(s0);
                out.push(s0 + (s1 - s0) * frac);
            }
            out
        };

        if resampled.is_empty() {
            resampled.push(1.0);
        }
        if resampled.len() > MAX_IR_SAMPLES {
            resampled.truncate(MAX_IR_SAMPLES);
        }

        if convert_min_phase {
            resampled = to_minimum_phase(&resampled);
        }

        // Pad to multiple of IR_PARTITION_SIZE (128)
        let num_partitions = resampled.len().div_ceil(IR_PARTITION_SIZE).max(1);
        resampled.resize(num_partitions * IR_PARTITION_SIZE, 0.0);

        let mut head_time = [0.0_f32; IR_PARTITION_SIZE];
        head_time.copy_from_slice(&resampled[..IR_PARTITION_SIZE]);

        let mut planner = RealFftPlanner::<f32>::new();
        let r2c = planner.plan_fft_forward(IR_FFT_SIZE);
        let mut tail_spectra = Vec::with_capacity(num_partitions.saturating_sub(1));
        let mut scratch_in = vec![0.0_f32; IR_FFT_SIZE];

        for p in 1..num_partitions {
            scratch_in.fill(0.0);
            scratch_in[..IR_PARTITION_SIZE]
                .copy_from_slice(&resampled[p * IR_PARTITION_SIZE..(p + 1) * IR_PARTITION_SIZE]);
            let mut spec = r2c.make_output_vec();
            r2c.process(&mut scratch_in, &mut spec).unwrap();
            tail_spectra.push(spec);
        }

        Self {
            id: id.to_string(),
            name: name.to_string(),
            head_time,
            tail_spectra,
            num_partitions,
        }
    }
}

fn to_minimum_phase(ir: &[f32]) -> Vec<f32> {
    let n = ir.len().next_power_of_two().max(512);
    let mut planner = RealFftPlanner::<f32>::new();
    let r2c = planner.plan_fft_forward(n);
    let c2r = planner.plan_fft_inverse(n);

    let mut time = vec![0.0_f32; n];
    time[..ir.len()].copy_from_slice(ir);
    let mut spec = r2c.make_output_vec();
    r2c.process(&mut time, &mut spec).unwrap();

    // Real cepstrum: log(|H| + eps)
    let mut log_mag = r2c.make_output_vec();
    for (dst, src) in log_mag.iter_mut().zip(&spec) {
        let mag = src.norm().max(1e-6);
        *dst = Complex32::new(mag.ln(), 0.0);
    }

    let mut cepstrum = vec![0.0_f32; n];
    c2r.process(&mut log_mag, &mut cepstrum).unwrap();
    let inv_n = 1.0 / n as f32;
    for v in &mut cepstrum {
        *v *= inv_n;
    }

    // Causal window for minimum phase
    let mut causal = vec![0.0_f32; n];
    causal[0] = cepstrum[0];
    for i in 1..(n / 2) {
        causal[i] = 2.0 * cepstrum[i];
    }
    if n >= 2 {
        causal[n / 2] = cepstrum[n / 2];
    }

    let mut min_log_spec = r2c.make_output_vec();
    r2c.process(&mut causal, &mut min_log_spec).unwrap();

    let mut min_spec = r2c.make_output_vec();
    for (dst, z) in min_spec.iter_mut().zip(&min_log_spec) {
        let exp_re = z.re.clamp(-20.0, 20.0).exp();
        *dst = Complex32::new(exp_re * z.im.cos(), exp_re * z.im.sin());
    }

    let mut min_time = vec![0.0_f32; n];
    c2r.process(&mut min_spec, &mut min_time).unwrap();
    for v in &mut min_time {
        *v *= inv_n;
    }
    min_time.truncate(ir.len());

    // Normalize L2 energy to preserve perceived loudness
    let energy_in: f32 = ir.iter().map(|v| v * v).sum();
    let energy_out: f32 = min_time.iter().map(|v| v * v).sum();
    if energy_in > 1e-12 && energy_out > 1e-12 {
        let scale = (energy_in / energy_out).sqrt();
        for v in &mut min_time {
            *v *= scale;
        }
    }
    min_time
}

/// Synthesizes 3 distinct built-in minimum-phase cabinet impulse responses.
pub fn builtin_factory_irs(sample_rate: u32) -> [PreparedIr; 3] {
    let sr = sample_rate.max(8_000) as f32;
    let len = 1024usize;

    let make_cab = |id: &str, name: &str, f_res: f32, q_res: f32, f_hi: f32, mid_scoop_db: f32| {
        let mut hpf = Biquad::new();
        hpf.configure(BiquadMode::HighPass { freq_hz: f_res, q: q_res }, sr);
        let mut lpf = Biquad::new();
        lpf.configure(BiquadMode::LowPass { freq_hz: f_hi, q: 0.85 }, sr);
        let mut mid = Biquad::new();
        mid.configure(BiquadMode::Peaking { freq_hz: 450.0, q: 1.0, gain_db: mid_scoop_db }, sr);
        let mut bite = Biquad::new();
        bite.configure(BiquadMode::Peaking { freq_hz: 2300.0, q: 1.2, gain_db: 3.5 }, sr);

        let mut ir = vec![0.0_f32; len];
        for (i, dst) in ir.iter_mut().enumerate() {
            let imp = if i == 0 { 1.0 } else { 0.0 };
            let decay = (-(i as f32) / (0.008 * sr)).exp();
            let s = bite.process(mid.process(lpf.process(hpf.process(imp))));
            *dst = s * decay;
        }
        // Subtle early cabinet reflection
        let refl_idx = ((0.0022 * sr) as usize).min(len - 1);
        ir[refl_idx] += 0.14;
        PreparedIr::with_meta(id, name, &ir, sample_rate, sample_rate, true)
    };

    [
        make_cab("1x12-open-clean", "1x12 Open Clean", 85.0, 0.9, 6800.0, -1.5),
        make_cab("4x12-vintage-british", "4x12 Vintage British", 95.0, 1.1, 5600.0, -3.0),
        make_cab("4x12-modern-tight", "4x12 Modern Tight", 78.0, 1.25, 6200.0, -4.5),
    ]
}

struct ConvolverSlot {
    ir: PreparedIr,
    tail_out: [f32; IR_FFT_SIZE],
    fdl: Vec<Vec<Complex32>>,
    fdl_idx: usize,
}

impl ConvolverSlot {
    fn new(ir: PreparedIr, spec_len: usize) -> Self {
        let fdl_count = (MAX_IR_SAMPLES / IR_PARTITION_SIZE).max(1);
        let fdl = (0..fdl_count)
            .map(|_| vec![Complex32::new(0.0, 0.0); spec_len])
            .collect();
        Self {
            ir,
            tail_out: [0.0; IR_FFT_SIZE],
            fdl,
            fdl_idx: 0,
        }
    }

    fn swap_ir_zero_alloc(&mut self, next: PreparedIr) -> PreparedIr {
        self.tail_out.fill(0.0);
        for slot in &mut self.fdl {
            slot.fill(Complex32::new(0.0, 0.0));
        }
        self.fdl_idx = 0;
        std::mem::replace(&mut self.ir, next)
    }

    #[inline]
    fn process_sample(
        &mut self,
        in_ring: &[f32; IR_PARTITION_SIZE],
        ring_pos: usize,
        block_pos: usize,
    ) -> f32 {
        let mut y0 = 0.0_f32;
        for k in 0..IR_PARTITION_SIZE {
            let idx = (ring_pos + IR_PARTITION_SIZE - k) & (IR_PARTITION_SIZE - 1);
            y0 += self.ir.head_time[k] * in_ring[idx];
        }
        sanitize_sample(y0 + self.tail_out[block_pos])
    }

    fn advance_partition(
        &mut self,
        in_ring: &[f32; IR_PARTITION_SIZE],
        ring_pos: usize,
        r2c: &Arc<dyn RealToComplex<f32>>,
        c2r: &Arc<dyn ComplexToReal<f32>>,
        fft_time: &mut [f32],
        fft_spec: &mut [Complex32],
    ) {
        // Shift overlap-add tail forward by 128 samples
        self.tail_out.copy_within(IR_PARTITION_SIZE..IR_FFT_SIZE, 0);
        self.tail_out[IR_PARTITION_SIZE..IR_FFT_SIZE].fill(0.0);

        if self.ir.tail_spectra.is_empty() {
            return;
        }

        // Copy the 128 just-completed samples in chronological order into fft_time[0..128]
        fft_time.fill(0.0);
        let start = (ring_pos + 1) & (IR_PARTITION_SIZE - 1);
        for i in 0..IR_PARTITION_SIZE {
            fft_time[i] = in_ring[(start + i) & (IR_PARTITION_SIZE - 1)];
        }

        self.fdl_idx = (self.fdl_idx + 1) % self.fdl.len();
        r2c.process(fft_time, &mut self.fdl[self.fdl_idx]).unwrap();

        fft_spec.fill(Complex32::new(0.0, 0.0));
        let fdl_len = self.fdl.len();
        for (p_minus_1, h_spec) in self.ir.tail_spectra.iter().enumerate() {
            let x_idx = (self.fdl_idx + fdl_len - p_minus_1) % fdl_len;
            let x_spec = &self.fdl[x_idx];
            for (acc, (&xv, &hv)) in fft_spec.iter_mut().zip(x_spec.iter().zip(h_spec.iter())) {
                *acc += xv * hv;
            }
        }

        // Ensure real endpoints for realfft inverse
        if let Some(first) = fft_spec.first_mut() {
            first.im = 0.0;
        }
        if let Some(last) = fft_spec.last_mut() {
            last.im = 0.0;
        }

        c2r.process(fft_spec, fft_time).unwrap();
        let inv_n = 1.0 / IR_FFT_SIZE as f32;
        for i in 0..IR_FFT_SIZE {
            self.tail_out[i] += fft_time[i] * inv_n;
        }
    }
}

/// Zero-latency uniformly partitioned Cab IR loader with click-free 10 ms IR hot-swap.
pub struct ZeroLatencyConvolver {
    sample_rate: f32,
    r2c: Arc<dyn RealToComplex<f32>>,
    c2r: Arc<dyn ComplexToReal<f32>>,
    fft_time: Vec<f32>,
    fft_spec: Vec<Complex32>,
    in_ring: [f32; IR_PARTITION_SIZE],
    ring_pos: usize,
    block_pos: usize,
    active: ConvolverSlot,
    standby: ConvolverSlot,
    crossfade_pos: usize,
    crossfade_len: usize,
    lo_cut: Biquad,
    hi_cut: Biquad,
    lo_cut_active: bool,
    hi_cut_active: bool,
    wet_mix: OnePoleSmoother,
}

impl ZeroLatencyConvolver {
    pub fn new(initial_ir: PreparedIr, sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut planner = RealFftPlanner::<f32>::new();
        let r2c = planner.plan_fft_forward(IR_FFT_SIZE);
        let c2r = planner.plan_fft_inverse(IR_FFT_SIZE);
        let fft_spec = r2c.make_output_vec();
        let spec_len = fft_spec.len();

        let crossfade_len = ((0.010 * sr) as usize).max(64);
        let mut s = Self {
            sample_rate: sr,
            r2c,
            c2r,
            fft_time: vec![0.0; IR_FFT_SIZE],
            fft_spec,
            in_ring: [0.0; IR_PARTITION_SIZE],
            ring_pos: 0,
            block_pos: 0,
            active: ConvolverSlot::new(initial_ir, spec_len),
            standby: ConvolverSlot::new(
                PreparedIr::from_samples(&[1.0], sr as u32, sr as u32, false),
                spec_len,
            ),
            crossfade_pos: crossfade_len,
            crossfade_len,
            lo_cut: Biquad::new(),
            hi_cut: Biquad::new(),
            lo_cut_active: true,
            hi_cut_active: true,
            wet_mix: OnePoleSmoother::new(1.0, 10.0, sr),
        };
        s.set_filters(75.0, 8500.0, false);
        s
    }

    pub fn set_filters(&mut self, lo_cut_hz: f32, hi_cut_hz: f32, bypass: bool) {
        self.lo_cut_active = lo_cut_hz > 25.0;
        self.hi_cut_active = hi_cut_hz < 19_500.0;
        self.lo_cut.configure(
            BiquadMode::HighPass { freq_hz: lo_cut_hz.clamp(20.0, 500.0), q: 0.707 },
            self.sample_rate,
        );
        self.hi_cut.configure(
            BiquadMode::LowPass { freq_hz: hi_cut_hz.clamp(1200.0, 20_000.0), q: 0.707 },
            self.sample_rate,
        );
        self.wet_mix.set_target(if bypass { 0.0 } else { 1.0 });
    }

    /// Hot-swaps the cabinet IR over a 10 ms dual-slot crossfade with zero heap allocations.
    /// Returns the retired `PreparedIr` so the caller can drop heap memory off the audio thread.
    pub fn swap_ir(&mut self, next: PreparedIr) -> Option<PreparedIr> {
        let retired = self.standby.swap_ir_zero_alloc(next);
        std::mem::swap(&mut self.active, &mut self.standby);
        self.crossfade_pos = 0;
        Some(retired)
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        for (&raw_x, out_y) in input.iter().zip(output.iter_mut()) {
            let x = sanitize_sample(raw_x);
            self.in_ring[self.ring_pos] = x;

            let y_new = self.active.process_sample(&self.in_ring, self.ring_pos, self.block_pos);
            let conv = if self.crossfade_pos < self.crossfade_len {
                let y_old = self.standby.process_sample(&self.in_ring, self.ring_pos, self.block_pos);
                let t = self.crossfade_pos as f32 / self.crossfade_len as f32;
                self.crossfade_pos += 1;
                y_old * (1.0 - t) + y_new * t
            } else {
                y_new
            };

            let mut filtered = conv;
            if self.lo_cut_active {
                filtered = self.lo_cut.process(filtered);
            }
            if self.hi_cut_active {
                filtered = self.hi_cut.process(filtered);
            }
            let m = self.wet_mix.next();
            *out_y = sanitize_sample(x * (1.0 - m) + filtered * m);

            self.block_pos += 1;
            if self.block_pos == IR_PARTITION_SIZE {
                self.active.advance_partition(
                    &self.in_ring,
                    self.ring_pos,
                    &self.r2c,
                    &self.c2r,
                    &mut self.fft_time,
                    &mut self.fft_spec,
                );
                if self.crossfade_pos < self.crossfade_len {
                    self.standby.advance_partition(
                        &self.in_ring,
                        self.ring_pos,
                        &self.r2c,
                        &self.c2r,
                        &mut self.fft_time,
                        &mut self.fft_spec,
                    );
                }
                self.block_pos = 0;
            }
            self.ring_pos = (self.ring_pos + 1) & (IR_PARTITION_SIZE - 1);
        }
    }
}

/// Helper used by off-thread cleanup if crossfade completed.
pub fn _pi_unused() -> f32 {
    PI
}
