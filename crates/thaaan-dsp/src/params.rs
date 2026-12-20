use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AmpModel {
    Clean,
    Crunch,
    HighGain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OversamplingFactor {
    X1 = 1,
    X2 = 2,
    X4 = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModuleId {
    NoiseGate,
    Compressor,
    Overdrive,
    Distortion,
    AmpHead,
    CabIr,
    Chorus,
    Delay,
    Reverb,
    VocalStrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ParamTarget {
    InputGainDb,
    InputBrightEq,
    InputPhaseInvert,
    GateThresholdDb,
    GateAttackMs,
    GateHoldMs,
    GateReleaseMs,
    CompThresholdDb,
    CompRatio,
    CompAttackMs,
    CompReleaseMs,
    CompMakeupDb,
    OdDrive,
    OdTone,
    OdLevel,
    DistGain,
    DistTone,
    DistLevel,
    AmpGain,
    AmpBass,
    AmpMid,
    AmpTreble,
    AmpPresence,
    AmpMaster,
    CabLoCutHz,
    CabHiCutHz,
    ChorusRateHz,
    ChorusDepth,
    ChorusMix,
    DelayTimeMs,
    DelayFeedback,
    DelayToneHz,
    DelayMix,
    ReverbSize,
    ReverbDamping,
    ReverbMix,
    VocalGateThreshDb,
    VocalLowDb,
    VocalMidDb,
    VocalHighDb,
    VocalCompThreshDb,
    VocalCompRatio,
    VocalReverbSend,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigParams {
    pub input_gain_db: f32,
    pub input_bright_eq: bool,
    pub input_phase_invert: bool,
    pub gate_bypass: bool,
    pub gate_threshold_db: f32,
    pub gate_attack_ms: f32,
    pub gate_hold_ms: f32,
    pub gate_release_ms: f32,
    pub comp_bypass: bool,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    pub comp_attack_ms: f32,
    pub comp_release_ms: f32,
    pub comp_makeup_db: f32,
    pub od_bypass: bool,
    pub od_drive: f32,
    pub od_tone: f32,
    pub od_level: f32,
    pub dist_bypass: bool,
    pub dist_gain: f32,
    pub dist_tone: f32,
    pub dist_level: f32,
    pub amp_bypass: bool,
    pub amp_model: AmpModel,
    pub amp_oversampling: OversamplingFactor,
    pub amp_gain: f32,
    pub amp_bass: f32,
    pub amp_mid: f32,
    pub amp_treble: f32,
    pub amp_presence: f32,
    pub amp_master: f32,
    pub cab_bypass: bool,
    pub cab_ir_id: String,
    pub cab_lo_cut_hz: f32,
    pub cab_hi_cut_hz: f32,
    pub chorus_bypass: bool,
    pub chorus_rate_hz: f32,
    pub chorus_depth: f32,
    pub chorus_mix: f32,
    pub delay_bypass: bool,
    pub delay_time_ms: f32,
    pub delay_feedback: f32,
    pub delay_tone_hz: f32,
    pub delay_mix: f32,
    pub reverb_bypass: bool,
    pub reverb_size: f32,
    pub reverb_damping: f32,
    pub reverb_mix: f32,
}

impl Default for RigParams {
    fn default() -> Self {
        Self {
            input_gain_db: 0.0,
            input_bright_eq: true,
            input_phase_invert: false,
            gate_bypass: false,
            gate_threshold_db: -55.0,
            gate_attack_ms: 1.5,
            gate_hold_ms: 45.0,
            gate_release_ms: 120.0,
            comp_bypass: true,
            comp_threshold_db: -18.0,
            comp_ratio: 3.0,
            comp_attack_ms: 8.0,
            comp_release_ms: 90.0,
            comp_makeup_db: 2.0,
            od_bypass: true,
            od_drive: 0.45,
            od_tone: 0.55,
            od_level: 0.65,
            dist_bypass: true,
            dist_gain: 0.60,
            dist_tone: 0.50,
            dist_level: 0.55,
            amp_bypass: false,
            amp_model: AmpModel::Crunch,
            amp_oversampling: OversamplingFactor::X2,
            amp_gain: 0.48,
            amp_bass: 0.52,
            amp_mid: 0.56,
            amp_treble: 0.58,
            amp_presence: 0.50,
            amp_master: 0.65,
            cab_bypass: false,
            cab_ir_id: "4x12-vintage-british".to_string(),
            cab_lo_cut_hz: 75.0,
            cab_hi_cut_hz: 8500.0,
            chorus_bypass: true,
            chorus_rate_hz: 1.1,
            chorus_depth: 0.35,
            chorus_mix: 0.30,
            delay_bypass: true,
            delay_time_ms: 360.0,
            delay_feedback: 0.32,
            delay_tone_hz: 4500.0,
            delay_mix: 0.24,
            reverb_bypass: false,
            reverb_size: 0.42,
            reverb_damping: 0.45,
            reverb_mix: 0.18,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocalParams {
    pub bypass: bool,
    pub gate_threshold_db: f32,
    pub low_db: f32,
    pub mid_db: f32,
    pub high_db: f32,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    pub reverb_send: f32,
}

impl Default for VocalParams {
    fn default() -> Self {
        Self {
            bypass: false,
            gate_threshold_db: -52.0,
            low_db: 0.0,
            mid_db: 1.0,
            high_db: 2.0,
            comp_threshold_db: -18.0,
            comp_ratio: 2.8,
            reverb_send: 0.14,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixerStripParams {
    pub gain_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub send_bus_a: bool,
    pub send_bus_b: bool,
}

impl Default for MixerStripParams {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            send_bus_a: true,
            send_bus_b: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ParamUpdate {
    SetParam(ParamTarget, f32),
    SetBoolParam(ParamTarget, bool),
    SetBypass(ModuleId, bool),
    SetAmpModel(AmpModel),
    SetOversampling(OversamplingFactor),
    ApplyRigParams(Box<RigParams>),
}
