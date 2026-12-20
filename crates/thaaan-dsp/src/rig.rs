use crate::amp::AmpHead;
use crate::cab_ir::{builtin_factory_irs, PreparedIr, ZeroLatencyConvolver};
use crate::input::InputConditioner;
use crate::params::{ModuleId, ParamTarget, ParamUpdate, RigParams};
use crate::post_fx::PostFxChain;
use crate::stomps::StompChain;
use crate::tuner::{TunerReading, YinTuner};
use crate::util::{db_to_linear, sanitize_sample, OnePoleSmoother};

const MAX_BLOCK_FRAMES: usize = 2048;
/// Brickwall ceiling at -0.3 dBFS to guarantee clip-free output into Voicemeeter / Discord.
pub const LIMITER_CEILING: f32 = 0.966_050_87;

/// Complete zero-latency left-to-right guitar signal chain:
/// Input Hi-Z (65 Hz HPF + 50/60 Hz Notch + Bright EQ + Gate) -> Tuner -> Stomps -> Amp -> Cab IR -> Post FX -> Limiter.
pub struct GuitarRig {
    params: RigParams,
    input: InputConditioner,
    tuner: YinTuner,
    stomps: StompChain,
    amp: AmpHead,
    cab: ZeroLatencyConvolver,
    post: PostFxChain,
    output_gain: OnePoleSmoother,
    scratch_mono: Vec<f32>,
    scratch_cab: Vec<f32>,
    limiter_env: f32,
    limiter_rel_coeff: f32,
    last_limiter_active: bool,
}

impl GuitarRig {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let [default_ir, _, _] = builtin_factory_irs(sr as u32);
        let params = RigParams::default();
        let mut rig = Self {
            input: InputConditioner::new(sr),
            tuner: YinTuner::new(sr),
            stomps: StompChain::new(sr),
            amp: AmpHead::new(sr),
            cab: ZeroLatencyConvolver::new(default_ir, sr),
            post: PostFxChain::new(sr),
            output_gain: OnePoleSmoother::new(1.0, 5.0, sr),
            scratch_mono: vec![0.0; MAX_BLOCK_FRAMES],
            scratch_cab: vec![0.0; MAX_BLOCK_FRAMES],
            limiter_env: 1.0,
            limiter_rel_coeff: (-1.0 / (0.060 * sr)).exp(),
            last_limiter_active: false,
            params: params.clone(),
        };
        rig.sync_all(&params);
        rig
    }

    pub fn params(&self) -> &RigParams {
        &self.params
    }

    pub fn gate_open(&self) -> bool {
        self.input.is_gate_open()
    }

    pub fn limiter_active(&self) -> bool {
        self.last_limiter_active
    }

    /// Hot-swaps the cabinet IR with zero heap allocations on the audio thread.
    pub fn swap_ir(&mut self, ir: PreparedIr) -> Option<PreparedIr> {
        self.cab.swap_ir(ir)
    }

    pub fn apply_update(&mut self, upd: ParamUpdate) {
        match upd {
            ParamUpdate::SetParam(target, v) => match target {
                ParamTarget::InputGainDb => self.params.input_gain_db = v,
                ParamTarget::GateThresholdDb => self.params.gate_threshold_db = v,
                ParamTarget::GateAttackMs => self.params.gate_attack_ms = v,
                ParamTarget::GateHoldMs => self.params.gate_hold_ms = v,
                ParamTarget::GateReleaseMs => self.params.gate_release_ms = v,
                ParamTarget::CompThresholdDb => self.params.comp_threshold_db = v,
                ParamTarget::CompRatio => self.params.comp_ratio = v,
                ParamTarget::CompAttackMs => self.params.comp_attack_ms = v,
                ParamTarget::CompReleaseMs => self.params.comp_release_ms = v,
                ParamTarget::CompMakeupDb => self.params.comp_makeup_db = v,
                ParamTarget::OdDrive => self.params.od_drive = v,
                ParamTarget::OdTone => self.params.od_tone = v,
                ParamTarget::OdLevel => self.params.od_level = v,
                ParamTarget::DistGain => self.params.dist_gain = v,
                ParamTarget::DistTone => self.params.dist_tone = v,
                ParamTarget::DistLevel => self.params.dist_level = v,
                ParamTarget::AmpGain => self.params.amp_gain = v,
                ParamTarget::AmpBass => self.params.amp_bass = v,
                ParamTarget::AmpMid => self.params.amp_mid = v,
                ParamTarget::AmpTreble => self.params.amp_treble = v,
                ParamTarget::AmpPresence => self.params.amp_presence = v,
                ParamTarget::AmpMaster => self.params.amp_master = v,
                ParamTarget::CabLoCutHz => self.params.cab_lo_cut_hz = v,
                ParamTarget::CabHiCutHz => self.params.cab_hi_cut_hz = v,
                ParamTarget::ChorusRateHz => self.params.chorus_rate_hz = v,
                ParamTarget::ChorusDepth => self.params.chorus_depth = v,
                ParamTarget::ChorusMix => self.params.chorus_mix = v,
                ParamTarget::DelayTimeMs => self.params.delay_time_ms = v,
                ParamTarget::DelayFeedback => self.params.delay_feedback = v,
                ParamTarget::DelayToneHz => self.params.delay_tone_hz = v,
                ParamTarget::DelayMix => self.params.delay_mix = v,
                ParamTarget::ReverbSize => self.params.reverb_size = v,
                ParamTarget::ReverbDamping => self.params.reverb_damping = v,
                ParamTarget::ReverbMix => self.params.reverb_mix = v,
                ParamTarget::OutputGainDb => self.params.output_gain_db = v,
                _ => {}
            },
            ParamUpdate::SetBoolParam(target, b) => match target {
                ParamTarget::InputBrightEq => self.params.input_bright_eq = b,
                ParamTarget::InputHumFilter => self.params.input_hum_filter = b,
                ParamTarget::InputPhaseInvert => self.params.input_phase_invert = b,
                _ => {}
            },
            ParamUpdate::SetBypass(module, b) => match module {
                ModuleId::NoiseGate => self.params.gate_bypass = b,
                ModuleId::Compressor => self.params.comp_bypass = b,
                ModuleId::Overdrive => self.params.od_bypass = b,
                ModuleId::Distortion => self.params.dist_bypass = b,
                ModuleId::AmpHead => self.params.amp_bypass = b,
                ModuleId::CabIr => self.params.cab_bypass = b,
                ModuleId::Chorus => self.params.chorus_bypass = b,
                ModuleId::Delay => self.params.delay_bypass = b,
                ModuleId::Reverb => self.params.reverb_bypass = b,
            },
            ParamUpdate::SetAmpModel(m) => self.params.amp_model = m,
            ParamUpdate::SetOversampling(os) => self.params.amp_oversampling = os,
            ParamUpdate::ApplyRigParams(boxed) => self.params = *boxed,
        }
        let p = self.params.clone();
        self.sync_all(&p);
    }

    /// Allocation-free parameter sync for VST3 per-block updates.
    #[allow(clippy::too_many_arguments)]
    pub fn sync_fast(
        &mut self,
        input_gain_db: f32,
        input_bright_eq: bool,
        input_hum_filter: bool,
        gate_threshold_db: f32,
        gate_bypass: bool,
        comp_amount: f32,
        comp_bypass: bool,
        od_drive: f32,
        od_tone: f32,
        od_bypass: bool,
        amp_model: crate::params::AmpModel,
        amp_gain: f32,
        amp_bass: f32,
        amp_mid: f32,
        amp_treble: f32,
        amp_presence: f32,
        amp_master: f32,
        amp_bypass: bool,
        cab_bypass: bool,
        chorus_mix: f32,
        chorus_bypass: bool,
        delay_time_ms: f32,
        delay_feedback: f32,
        delay_mix: f32,
        delay_bypass: bool,
        reverb_size: f32,
        reverb_mix: f32,
        reverb_bypass: bool,
        output_gain_db: f32,
    ) {
        let amt = comp_amount.clamp(0.0, 1.0);
        let comp_thresh = -12.0 - amt * 22.0;
        let comp_ratio = 1.8 + amt * 4.2;
        let comp_makeup = amt * 6.0;

        self.input.update(
            input_gain_db,
            input_bright_eq,
            input_hum_filter,
            false,
            gate_threshold_db,
            1.5,
            45.0,
            120.0,
            gate_bypass,
        );
        self.stomps.comp.set_params(comp_thresh, comp_ratio, 10.0, 90.0, comp_makeup, comp_bypass);
        self.stomps.od.set_params(od_drive, od_tone, 0.70, od_bypass);
        self.stomps.dist.set_params(0.60, 0.50, 0.55, true);
        self.amp.set_model(amp_model);
        self.amp.set_oversampling(self.params.amp_oversampling);
        self.amp.set_controls(amp_gain, amp_bass, amp_mid, amp_treble, amp_presence, amp_master, amp_bypass);
        self.cab.set_filters(75.0, 8500.0, cab_bypass);
        self.post.chorus.set_params(1.0, 0.34, chorus_mix, chorus_bypass);
        self.post.delay.set_params(delay_time_ms, delay_feedback, 4500.0, delay_mix, delay_bypass);
        self.post.reverb.set_params(reverb_size, 0.45, reverb_mix, reverb_bypass);
        self.output_gain.set_target(db_to_linear(output_gain_db.clamp(-24.0, 18.0)));
    }

    fn sync_all(&mut self, p: &RigParams) {
        self.input.update(
            p.input_gain_db,
            p.input_bright_eq,
            p.input_hum_filter,
            p.input_phase_invert,
            p.gate_threshold_db,
            p.gate_attack_ms,
            p.gate_hold_ms,
            p.gate_release_ms,
            p.gate_bypass,
        );
        self.stomps.comp.set_params(
            p.comp_threshold_db,
            p.comp_ratio,
            p.comp_attack_ms,
            p.comp_release_ms,
            p.comp_makeup_db,
            p.comp_bypass,
        );
        self.stomps.od.set_params(p.od_drive, p.od_tone, p.od_level, p.od_bypass);
        self.stomps.dist.set_params(p.dist_gain, p.dist_tone, p.dist_level, p.dist_bypass);
        self.amp.set_model(p.amp_model);
        self.amp.set_oversampling(p.amp_oversampling);
        self.amp.set_controls(
            p.amp_gain,
            p.amp_bass,
            p.amp_mid,
            p.amp_treble,
            p.amp_presence,
            p.amp_master,
            p.amp_bypass,
        );
        self.cab.set_filters(p.cab_lo_cut_hz, p.cab_hi_cut_hz, p.cab_bypass);
        self.post.chorus.set_params(p.chorus_rate_hz, p.chorus_depth, p.chorus_mix, p.chorus_bypass);
        self.post.delay.set_params(
            p.delay_time_ms,
            p.delay_feedback,
            p.delay_tone_hz,
            p.delay_mix,
            p.delay_bypass,
        );
        self.post.reverb.set_params(p.reverb_size, p.reverb_damping, p.reverb_mix, p.reverb_bypass);
        self.output_gain.set_target(db_to_linear(p.output_gain_db.clamp(-24.0, 18.0)));
    }

    /// Processes `mono_in` into stereo `out_l`/`out_r` with zero heap allocation
    /// and a smooth brickwall ceiling limiter at `-0.3 dBFS`.
    pub fn process_block(&mut self, mono_in: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let mut offset = 0;
        let total = mono_in.len().min(out_l.len()).min(out_r.len());
        let mut lim_hit = false;

        while offset < total {
            let n = (total - offset).min(MAX_BLOCK_FRAMES);
            self.tuner.push_block(&mono_in[offset..offset + n]);

            for i in 0..n {
                let x = self.input.process_sample(mono_in[offset + i]);
                let x = self.stomps.process_sample(x);
                self.scratch_mono[i] = self.amp.process_sample(x);
            }

            self.cab.process_block(&self.scratch_mono[..n], &mut self.scratch_cab[..n]);

            for i in 0..n {
                let g_out = self.output_gain.next();
                let (l_raw, r_raw) = self.post.process_stereo(self.scratch_cab[i]);
                let mut l = sanitize_sample(l_raw) * g_out;
                let mut r = sanitize_sample(r_raw) * g_out;

                let peak = l.abs().max(r.abs());
                let target_g = if peak > LIMITER_CEILING {
                    lim_hit = true;
                    LIMITER_CEILING / peak
                } else {
                    1.0
                };
                if target_g < self.limiter_env {
                    self.limiter_env = target_g;
                } else {
                    self.limiter_env = target_g + self.limiter_rel_coeff * (self.limiter_env - target_g);
                }
                l = (l * self.limiter_env).clamp(-LIMITER_CEILING, LIMITER_CEILING);
                r = (r * self.limiter_env).clamp(-LIMITER_CEILING, LIMITER_CEILING);

                out_l[offset + i] = sanitize_sample(l);
                out_r[offset + i] = sanitize_sample(r);
            }
            offset += n;
        }
        self.last_limiter_active = lim_hit;
    }

    pub fn tuner_reading(&mut self) -> TunerReading {
        self.tuner.analyze()
    }
}
