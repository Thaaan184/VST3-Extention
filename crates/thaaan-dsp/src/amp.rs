use crate::oversample::Oversampler;
use crate::params::{AmpModel, OversamplingFactor};
use crate::util::{sanitize_sample, Biquad, BiquadMode, OnePoleSmoother};

/// Four-channel guitar amplifier head with HIIR minimum-phase oversampling (`1x/2x/4x`),
/// TMB tone stack, Presence shelf, and Master volume.
pub struct AmpHead {
    sample_rate: f32,
    model: AmpModel,
    oversampling: OversamplingFactor,
    oversampler: Oversampler,
    gain: OnePoleSmoother,
    master: OnePoleSmoother,
    wet_mix: OnePoleSmoother,
    pre_tight_hpf: Biquad,
    inter_stage_hpf: Biquad,
    dc_blocker_x1: f32,
    dc_blocker_y1: f32,
    bass_eq: Biquad,
    mid_eq: Biquad,
    treble_eq: Biquad,
    presence_eq: Biquad,
}

impl AmpHead {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut pre_tight_hpf = Biquad::new();
        pre_tight_hpf.configure(BiquadMode::HighPass { freq_hz: 85.0, q: 0.707 }, sr);
        let mut inter_stage_hpf = Biquad::new();
        inter_stage_hpf.configure(BiquadMode::HighPass { freq_hz: 110.0, q: 0.707 }, sr);

        let mut s = Self {
            sample_rate: sr,
            model: AmpModel::Crunch,
            oversampling: OversamplingFactor::X2,
            oversampler: Oversampler::new(),
            gain: OnePoleSmoother::new(0.48, 10.0, sr),
            master: OnePoleSmoother::new(0.65, 10.0, sr),
            wet_mix: OnePoleSmoother::new(1.0, 10.0, sr),
            pre_tight_hpf,
            inter_stage_hpf,
            dc_blocker_x1: 0.0,
            dc_blocker_y1: 0.0,
            bass_eq: Biquad::new(),
            mid_eq: Biquad::new(),
            treble_eq: Biquad::new(),
            presence_eq: Biquad::new(),
        };
        s.set_controls(0.48, 0.52, 0.56, 0.58, 0.50, 0.65, false);
        s
    }

    pub fn set_model(&mut self, model: AmpModel) {
        self.model = model;
    }

    pub fn set_oversampling(&mut self, factor: OversamplingFactor) {
        self.oversampling = factor;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_controls(
        &mut self,
        gain: f32,
        bass: f32,
        mid: f32,
        treble: f32,
        presence: f32,
        master: f32,
        bypass: bool,
    ) {
        self.gain.set_target(gain.clamp(0.0, 1.0));
        self.master.set_target(master.clamp(0.0, 1.5));
        self.wet_mix.set_target(if bypass { 0.0 } else { 1.0 });

        let bass_db = (bass.clamp(0.0, 1.0) - 0.5) * 16.0;
        let mid_db = (mid.clamp(0.0, 1.0) - 0.5) * 16.0;
        let treble_db = (treble.clamp(0.0, 1.0) - 0.5) * 16.0;
        let pres_db = (presence.clamp(0.0, 1.0) - 0.5) * 12.0;

        self.bass_eq.configure(
            BiquadMode::LowShelf { freq_hz: 135.0, q: 0.7, gain_db: bass_db },
            self.sample_rate,
        );
        self.mid_eq.configure(
            BiquadMode::Peaking { freq_hz: 750.0, q: 0.9, gain_db: mid_db },
            self.sample_rate,
        );
        self.treble_eq.configure(
            BiquadMode::HighShelf { freq_hz: 2400.0, q: 0.7, gain_db: treble_db },
            self.sample_rate,
        );
        self.presence_eq.configure(
            BiquadMode::HighShelf { freq_hz: 4600.0, q: 0.75, gain_db: pres_db },
            self.sample_rate,
        );
    }

    #[inline]
    fn shape_nonlinear(model: AmpModel, g: f32, s: f32) -> f32 {
        match model {
            AmpModel::Clean => {
                let drive = 1.0 + g * 3.5;
                let v = s * drive;
                (v + 0.03).tanh() - 0.03_f32.tanh()
            }
            AmpModel::Crunch => {
                let drive = 2.0 + g * 12.0;
                let s1 = (s * drive + 0.07).tanh() - 0.07_f32.tanh();
                (s1 * 1.8 - 0.04).tanh() + 0.04_f32.tanh()
            }
            AmpModel::Lead => {
                let d1 = 3.0 + g * 19.0;
                let s1 = (s * d1 + 0.09).tanh() - 0.09_f32.tanh();
                let s2 = (s1 * 2.2 - 0.06).tanh() + 0.06_f32.tanh();
                (s2 * 1.45).tanh()
            }
            AmpModel::Metal => {
                let d1 = 4.0 + g * 28.0;
                let s1 = (s * d1 + 0.12).tanh() - 0.12_f32.tanh();
                let s2 = (s1 * 2.8 - 0.09).tanh() + 0.09_f32.tanh();
                let s3 = (s2 * 2.2 + 0.05).tanh() - 0.05_f32.tanh();
                (s3 * 1.4).tanh()
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let x = sanitize_sample(x);
        let g = self.gain.next();
        let m = self.master.next();
        let wet = self.wet_mix.next();

        let pre = match self.model {
            AmpModel::Clean => x,
            AmpModel::Crunch | AmpModel::Lead => self.pre_tight_hpf.process(x),
            AmpModel::Metal => self.inter_stage_hpf.process(self.pre_tight_hpf.process(x)),
        };

        let model = self.model;
        let shaped = self
            .oversampler
            .process_sample(self.oversampling, pre, |v| Self::shape_nonlinear(model, g, v));

        // 1-pole DC blocker after asymmetric tube waveshaper
        let dc_out = shaped - self.dc_blocker_x1 + 0.995 * self.dc_blocker_y1;
        self.dc_blocker_x1 = shaped;
        self.dc_blocker_y1 = sanitize_sample(dc_out);

        let eq = self.presence_eq.process(
            self.treble_eq.process(
                self.mid_eq.process(self.bass_eq.process(dc_out)),
            ),
        );
        let out = eq * m * 0.55;
        sanitize_sample(x * (1.0 - wet) + out * wet)
    }
}
