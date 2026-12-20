use crate::amp::AmpHead;
use crate::cab_ir::{builtin_factory_irs, PreparedIr, ZeroLatencyConvolver};
use crate::input::InputConditioner;
use crate::params::{ModuleId, ParamTarget, ParamUpdate, RigParams};
use crate::post_fx::PostFxChain;
use crate::stomps::StompChain;
use crate::tuner::{TunerReading, YinTuner};
use crate::util::sanitize_sample;

const MAX_BLOCK_FRAMES: usize = 2048;

/// Complete zero-latency left-to-right guitar signal chain:
/// Input Hi-Z -> Tuner -> Gate -> Stomps -> Amp Head -> Cab IR -> Post FX.
pub struct GuitarRig {
    params: RigParams,
    input: InputConditioner,
    tuner: YinTuner,
    stomps: StompChain,
    amp: AmpHead,
    cab: ZeroLatencyConvolver,
    post: PostFxChain,
    scratch_mono: Vec<f32>,
    scratch_cab: Vec<f32>,
}

impl GuitarRig {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let [_, default_ir, _] = builtin_factory_irs(sr as u32);
        let params = RigParams::default();
        let mut rig = Self {
            input: InputConditioner::new(sr),
            tuner: YinTuner::new(sr),
            stomps: StompChain::new(sr),
            amp: AmpHead::new(sr),
            cab: ZeroLatencyConvolver::new(default_ir, sr),
            post: PostFxChain::new(sr),
            scratch_mono: vec![0.0; MAX_BLOCK_FRAMES],
            scratch_cab: vec![0.0; MAX_BLOCK_FRAMES],
            params: params.clone(),
        };
        rig.sync_all(&params);
        rig
    }

    pub fn params(&self) -> &RigParams {
        &self.params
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
                _ => {}
            },
            ParamUpdate::SetBoolParam(target, b) => match target {
                ParamTarget::InputBrightEq => self.params.input_bright_eq = b,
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
                ModuleId::VocalStrip => {}
            },
            ParamUpdate::SetAmpModel(m) => self.params.amp_model = m,
            ParamUpdate::SetOversampling(os) => self.params.amp_oversampling = os,
            ParamUpdate::ApplyRigParams(boxed) => self.params = *boxed,
        }
        let p = self.params.clone();
        self.sync_all(&p);
    }

    fn sync_all(&mut self, p: &RigParams) {
        self.input.update(
            p.input_gain_db,
            p.input_bright_eq,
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
    }

    /// Processes `mono_in` into stereo `out_l`/`out_r` with zero heap allocation.
    pub fn process_block(&mut self, mono_in: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = mono_in.len().min(out_l.len()).min(out_r.len()).min(MAX_BLOCK_FRAMES);
        self.tuner.push_block(&mono_in[..n]);

        for i in 0..n {
            let x = self.input.process_sample(mono_in[i]);
            let x = self.stomps.process_sample(x);
            self.scratch_mono[i] = self.amp.process_sample(x);
        }

        self.cab.process_block(&self.scratch_mono[..n], &mut self.scratch_cab[..n]);

        for i in 0..n {
            let (l, r) = self.post.process_stereo(self.scratch_cab[i]);
            out_l[i] = sanitize_sample(l);
            out_r[i] = sanitize_sample(r);
        }
    }

    pub fn tuner_reading(&mut self) -> TunerReading {
        self.tuner.analyze()
    }
}
