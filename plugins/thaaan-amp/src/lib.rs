pub mod editor;
pub mod ir_loader;

use atomic_float::AtomicF32;
use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use parking_lot::Mutex;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::Arc;
use thaaan_dsp::cab_ir::{builtin_factory_irs, PreparedIr};
use thaaan_dsp::params::AmpModel;
use thaaan_dsp::presets::PresetId;
use thaaan_dsp::rig::GuitarRig;
use thaaan_dsp::util::sanitize_sample;

pub const EDITOR_WIDTH: u32 = 940;
pub const EDITOR_HEIGHT: u32 = 560;

#[derive(Enum, PartialEq, Eq, Clone, Copy, Debug)]
pub enum AmpChannel {
    #[name = "Clean"]
    Clean,
    #[name = "Crunch"]
    Crunch,
    #[name = "Lead"]
    Lead,
    #[name = "Metal"]
    Metal,
}

impl From<AmpChannel> for AmpModel {
    fn from(ch: AmpChannel) -> Self {
        match ch {
            AmpChannel::Clean => AmpModel::Clean,
            AmpChannel::Crunch => AmpModel::Crunch,
            AmpChannel::Lead => AmpModel::Lead,
            AmpChannel::Metal => AmpModel::Metal,
        }
    }
}

impl From<AmpModel> for AmpChannel {
    fn from(m: AmpModel) -> Self {
        match m {
            AmpModel::Clean => AmpChannel::Clean,
            AmpModel::Crunch => AmpChannel::Crunch,
            AmpModel::Lead => AmpChannel::Lead,
            AmpModel::Metal => AmpChannel::Metal,
        }
    }
}

#[derive(Enum, PartialEq, Eq, Clone, Copy, Debug)]
pub enum CabSelect {
    #[name = "1x12 Open Clean"]
    OpenClean1x12,
    #[name = "4x12 Vintage British"]
    VintageBritish4x12,
    #[name = "4x12 Modern Tight"]
    ModernTight4x12,
    #[name = "Custom WAV"]
    CustomWav,
}

impl CabSelect {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => CabSelect::OpenClean1x12,
            1 => CabSelect::VintageBritish4x12,
            2 => CabSelect::ModernTight4x12,
            _ => CabSelect::CustomWav,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            CabSelect::OpenClean1x12 => "1x12 Clean",
            CabSelect::VintageBritish4x12 => "4x12 British",
            CabSelect::ModernTight4x12 => "4x12 Modern",
            CabSelect::CustomWav => "Custom WAV",
        }
    }
}

#[derive(Params)]
pub struct ThaaanAmpParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,

    #[persist = "custom-ir-path"]
    pub custom_ir_path: Arc<Mutex<String>>,

    #[persist = "active-preset"]
    pub active_preset: Arc<AtomicU32>,

    #[id = "global_bypass"]
    pub global_bypass: BoolParam,

    #[id = "input_gain"]
    pub input_gain_db: FloatParam,
    #[id = "input_bright"]
    pub input_bright_eq: BoolParam,
    #[id = "input_hum"]
    pub input_hum_filter: BoolParam,
    #[id = "gate_bypass"]
    pub gate_bypass: BoolParam,
    #[id = "gate_thresh"]
    pub gate_thresh_db: FloatParam,

    #[id = "comp_bypass"]
    pub comp_bypass: BoolParam,
    #[id = "comp_amount"]
    pub comp_amount: FloatParam,

    #[id = "od_bypass"]
    pub od_bypass: BoolParam,
    #[id = "od_drive"]
    pub od_drive: FloatParam,
    #[id = "od_tone"]
    pub od_tone: FloatParam,

    #[id = "amp_bypass"]
    pub amp_bypass: BoolParam,
    #[id = "amp_channel"]
    pub amp_channel: EnumParam<AmpChannel>,
    #[id = "amp_gain"]
    pub amp_gain: FloatParam,
    #[id = "amp_bass"]
    pub amp_bass: FloatParam,
    #[id = "amp_mid"]
    pub amp_mid: FloatParam,
    #[id = "amp_treble"]
    pub amp_treble: FloatParam,
    #[id = "amp_presence"]
    pub amp_presence: FloatParam,
    #[id = "amp_master"]
    pub amp_master: FloatParam,

    #[id = "cab_bypass"]
    pub cab_bypass: BoolParam,
    #[id = "cab_select"]
    pub cab_select: EnumParam<CabSelect>,

    #[id = "chorus_bypass"]
    pub chorus_bypass: BoolParam,
    #[id = "chorus_mix"]
    pub chorus_mix: FloatParam,

    #[id = "delay_bypass"]
    pub delay_bypass: BoolParam,
    #[id = "delay_time"]
    pub delay_time_ms: FloatParam,
    #[id = "delay_feedback"]
    pub delay_feedback: FloatParam,
    #[id = "delay_mix"]
    pub delay_mix: FloatParam,

    #[id = "reverb_bypass"]
    pub reverb_bypass: BoolParam,
    #[id = "reverb_size"]
    pub reverb_size: FloatParam,
    #[id = "reverb_mix"]
    pub reverb_mix: FloatParam,

    #[id = "output_gain"]
    pub output_gain_db: FloatParam,
}

impl Default for ThaaanAmpParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(EDITOR_WIDTH, EDITOR_HEIGHT),
            custom_ir_path: Arc::new(Mutex::new(String::new())),
            active_preset: Arc::new(AtomicU32::new(PresetId::CleanJernih as u32)),

            global_bypass: BoolParam::new("Global Bypass", false),

            input_gain_db: FloatParam::new(
                "Input Gain",
                0.0,
                FloatRange::Linear { min: -18.0, max: 18.0 },
            )
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            input_bright_eq: BoolParam::new("Hi-Z Bright", true),
            input_hum_filter: BoolParam::new("Hum Filter", true),
            gate_bypass: BoolParam::new("Gate Bypass", false),
            gate_thresh_db: FloatParam::new(
                "Gate Threshold",
                -54.0,
                FloatRange::Linear { min: -80.0, max: -18.0 },
            )
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),

            comp_bypass: BoolParam::new("Comp Bypass", false),
            comp_amount: FloatParam::new(
                "Comp Amount",
                0.30,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),

            od_bypass: BoolParam::new("Overdrive Bypass", true),
            od_drive: FloatParam::new("OD Drive", 0.30, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            od_tone: FloatParam::new("OD Tone", 0.55, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),

            amp_bypass: BoolParam::new("Amp Bypass", false),
            amp_channel: EnumParam::new("Amp Channel", AmpChannel::Clean),
            amp_gain: FloatParam::new("Amp Gain", 0.34, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            amp_bass: FloatParam::new("Bass", 0.48, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            amp_mid: FloatParam::new("Mid", 0.54, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            amp_treble: FloatParam::new("Treble", 0.66, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            amp_presence: FloatParam::new("Presence", 0.60, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            amp_master: FloatParam::new("Master", 0.78, FloatRange::Linear { min: 0.0, max: 1.2 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),

            cab_bypass: BoolParam::new("Cab Bypass", false),
            cab_select: EnumParam::new("Cabinet", CabSelect::OpenClean1x12),

            chorus_bypass: BoolParam::new("Chorus Bypass", true),
            chorus_mix: FloatParam::new("Chorus Mix", 0.22, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),

            delay_bypass: BoolParam::new("Delay Bypass", true),
            delay_time_ms: FloatParam::new(
                "Delay Time",
                320.0,
                FloatRange::Linear { min: 40.0, max: 900.0 },
            )
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            delay_feedback: FloatParam::new(
                "Delay Feedback",
                0.28,
                FloatRange::Linear { min: 0.0, max: 0.85 },
            )
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            delay_mix: FloatParam::new("Delay Mix", 0.18, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),

            reverb_bypass: BoolParam::new("Reverb Bypass", false),
            reverb_size: FloatParam::new("Reverb Size", 0.38, FloatRange::Linear { min: 0.1, max: 0.95 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            reverb_mix: FloatParam::new("Reverb Mix", 0.16, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),

            output_gain_db: FloatParam::new(
                "Output Gain",
                0.0,
                FloatRange::Linear { min: -24.0, max: 12.0 },
            )
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
        }
    }
}

pub struct SharedUiState {
    pub in_peak: AtomicF32,
    pub out_peak_l: AtomicF32,
    pub out_peak_r: AtomicF32,
    pub gate_open: AtomicBool,
    pub limiter_active: AtomicBool,
    pub tuner_freq: AtomicF32,
    pub tuner_midi: AtomicI32,
    pub tuner_cents: AtomicF32,
    pub tuner_locked: AtomicBool,
    pub sample_rate: AtomicU32,
    pub pending_ir: Mutex<Option<PreparedIr>>,
    pub retired_ir: Mutex<Option<PreparedIr>>,
    pub ir_status: Mutex<String>,
    pub ir_is_error: AtomicBool,
}

impl Default for SharedUiState {
    fn default() -> Self {
        Self {
            in_peak: AtomicF32::new(0.0),
            out_peak_l: AtomicF32::new(0.0),
            out_peak_r: AtomicF32::new(0.0),
            gate_open: AtomicBool::new(false),
            limiter_active: AtomicBool::new(false),
            tuner_freq: AtomicF32::new(0.0),
            tuner_midi: AtomicI32::new(-1),
            tuner_cents: AtomicF32::new(0.0),
            tuner_locked: AtomicBool::new(false),
            sample_rate: AtomicU32::new(48_000),
            pending_ir: Mutex::new(None),
            retired_ir: Mutex::new(None),
            ir_status: Mutex::new("Built-in: 1x12 Open Clean".to_string()),
            ir_is_error: AtomicBool::new(false),
        }
    }
}

pub struct ThaaanAmp {
    params: Arc<ThaaanAmpParams>,
    ui_state: Arc<SharedUiState>,
    rig: GuitarRig,
    factory_irs: [PreparedIr; 3],
    active_cab: CabSelect,
    custom_ir: Option<PreparedIr>,
    mono_scratch: Vec<f32>,
    out_l_scratch: Vec<f32>,
    out_r_scratch: Vec<f32>,
    tuner_tick: u32,
}

impl Default for ThaaanAmp {
    fn default() -> Self {
        let sr = 48_000.0;
        let factory_irs = builtin_factory_irs(sr as u32);
        let mut rig = GuitarRig::new(sr);
        rig.swap_ir(factory_irs[0].clone());
        Self {
            params: Arc::new(ThaaanAmpParams::default()),
            ui_state: Arc::new(SharedUiState::default()),
            rig,
            factory_irs,
            active_cab: CabSelect::OpenClean1x12,
            custom_ir: None,
            mono_scratch: vec![0.0; 2048],
            out_l_scratch: vec![0.0; 2048],
            out_r_scratch: vec![0.0; 2048],
            tuner_tick: 0,
        }
    }
}

impl ThaaanAmp {
    fn sync_rig(&mut self) {
        let p = &self.params;
        self.rig.sync_fast(
            p.input_gain_db.value(),
            p.input_bright_eq.value(),
            p.input_hum_filter.value(),
            p.gate_thresh_db.value(),
            p.gate_bypass.value(),
            p.comp_amount.value(),
            p.comp_bypass.value(),
            p.od_drive.value(),
            p.od_tone.value(),
            p.od_bypass.value(),
            p.amp_channel.value().into(),
            p.amp_gain.value(),
            p.amp_bass.value(),
            p.amp_mid.value(),
            p.amp_treble.value(),
            p.amp_presence.value(),
            p.amp_master.value(),
            p.amp_bypass.value(),
            p.cab_bypass.value(),
            p.chorus_mix.value(),
            p.chorus_bypass.value(),
            p.delay_time_ms.value(),
            p.delay_feedback.value(),
            p.delay_mix.value(),
            p.delay_bypass.value(),
            p.reverb_size.value(),
            p.reverb_mix.value(),
            p.reverb_bypass.value(),
            p.output_gain_db.value(),
        );
    }

    fn apply_cab_selection(&mut self) {
        // Pick up any freshly loaded custom IR off-audio-thread without blocking
        if let Some(mut guard) = self.ui_state.pending_ir.try_lock() {
            if let Some(new_ir) = guard.take() {
                if let Some(old) = self.rig.swap_ir(new_ir.clone()) {
                    if let Some(mut trash) = self.ui_state.retired_ir.try_lock() {
                        *trash = Some(old);
                    }
                }
                self.custom_ir = Some(new_ir);
                self.active_cab = CabSelect::CustomWav;
                return;
            }
        }

        let desired = self.params.cab_select.value();
        if desired != self.active_cab {
            let next_ir = match desired {
                CabSelect::OpenClean1x12 => Some(self.factory_irs[0].clone()),
                CabSelect::VintageBritish4x12 => Some(self.factory_irs[1].clone()),
                CabSelect::ModernTight4x12 => Some(self.factory_irs[2].clone()),
                CabSelect::CustomWav => self.custom_ir.clone(),
            };
            if let Some(ir) = next_ir {
                if let Some(old) = self.rig.swap_ir(ir) {
                    if let Some(mut trash) = self.ui_state.retired_ir.try_lock() {
                        *trash = Some(old);
                    }
                }
            }
            self.active_cab = desired;
        }
    }
}

impl Plugin for ThaaanAmp {
    const NAME: &'static str = "Thaaan Amp";
    const VENDOR: &'static str = "Thaaan";
    const URL: &'static str = "https://github.com/Thaaan184/VST3-Extention";
    const EMAIL: &'static str = "Thaaan184@gmail.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.ui_state.clone())
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        let sr = buffer_config.sample_rate.max(8_000.0);
        let max_buf = (buffer_config.max_buffer_size as usize).max(2048);
        self.ui_state.sample_rate.store(sr as u32, Ordering::Relaxed);
        self.factory_irs = builtin_factory_irs(sr as u32);
        self.rig = GuitarRig::new(sr);
        self.mono_scratch = vec![0.0; max_buf];
        self.out_l_scratch = vec![0.0; max_buf];
        self.out_r_scratch = vec![0.0; max_buf];

        // Restore persisted custom IR when project/host reloads
        let saved_path = self.params.custom_ir_path.lock().clone();
        if !saved_path.is_empty() {
            let p = PathBuf::from(&saved_path);
            if p.exists() {
                if let Ok(ir) = ir_loader::load_wav_ir(&p, sr as u32) {
                    *self.ui_state.ir_status.lock() = format!("Custom: {}", ir.name);
                    self.ui_state.ir_is_error.store(false, Ordering::Relaxed);
                    self.custom_ir = Some(ir);
                }
            }
        }

        let desired = self.params.cab_select.value();
        let initial_ir = match desired {
            CabSelect::OpenClean1x12 => self.factory_irs[0].clone(),
            CabSelect::VintageBritish4x12 => self.factory_irs[1].clone(),
            CabSelect::ModernTight4x12 => self.factory_irs[2].clone(),
            CabSelect::CustomWav => self
                .custom_ir
                .clone()
                .unwrap_or_else(|| self.factory_irs[0].clone()),
        };
        self.rig.swap_ir(initial_ir);
        self.active_cab = desired;
        self.sync_rig();
        true
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let num_samples = buffer.samples();
        if num_samples == 0 {
            return ProcessStatus::Normal;
        }

        let channels = buffer.as_slice();
        let num_ch = channels.len();
        if num_ch == 0 {
            return ProcessStatus::Normal;
        }

        if self.params.global_bypass.value() {
            let mut in_pk = 0.0_f32;
            for i in 0..num_samples {
                let s = sanitize_sample(channels[0][i]);
                in_pk = in_pk.max(s.abs());
            }
            self.ui_state.in_peak.store(in_pk, Ordering::Relaxed);
            self.ui_state.out_peak_l.store(in_pk, Ordering::Relaxed);
            self.ui_state
                .out_peak_r
                .store(if num_ch > 1 { in_pk } else { 0.0 }, Ordering::Relaxed);
            self.ui_state.limiter_active.store(false, Ordering::Relaxed);
            return ProcessStatus::Normal;
        }

        self.sync_rig();
        self.apply_cab_selection();

        let mut offset = 0;
        let mut in_pk = 0.0_f32;
        let mut out_pk_l = 0.0_f32;
        let mut out_pk_r = 0.0_f32;
        let max_chunk = self.mono_scratch.len();

        while offset < num_samples {
            let n = (num_samples - offset).min(max_chunk);
            for i in 0..n {
                let s = if num_ch >= 2 {
                    let l = sanitize_sample(channels[0][offset + i]);
                    let r = sanitize_sample(channels[1][offset + i]);
                    // Support guitar plugged into Left/Mono or summed stereo Line In
                    if r.abs() < 1e-6 {
                        l
                    } else if l.abs() < 1e-6 {
                        r
                    } else {
                        0.5 * (l + r)
                    }
                } else {
                    sanitize_sample(channels[0][offset + i])
                };
                in_pk = in_pk.max(s.abs());
                self.mono_scratch[i] = s;
            }

            self.rig.process_block(
                &self.mono_scratch[..n],
                &mut self.out_l_scratch[..n],
                &mut self.out_r_scratch[..n],
            );

            for i in 0..n {
                let l = self.out_l_scratch[i];
                let r = self.out_r_scratch[i];
                out_pk_l = out_pk_l.max(l.abs());
                out_pk_r = out_pk_r.max(r.abs());
                channels[0][offset + i] = l;
                if num_ch >= 2 {
                    channels[1][offset + i] = r;
                }
            }
            offset += n;
        }

        self.ui_state.in_peak.store(in_pk, Ordering::Relaxed);
        self.ui_state.out_peak_l.store(out_pk_l, Ordering::Relaxed);
        self.ui_state.out_peak_r.store(out_pk_r, Ordering::Relaxed);
        self.ui_state.gate_open.store(self.rig.gate_open(), Ordering::Relaxed);
        self.ui_state
            .limiter_active
            .store(self.rig.limiter_active(), Ordering::Relaxed);

        self.tuner_tick = self.tuner_tick.wrapping_add(num_samples as u32);
        if self.tuner_tick >= 1024 {
            self.tuner_tick = 0;
            let tr = self.rig.tuner_reading();
            self.ui_state.tuner_freq.store(tr.freq_hz, Ordering::Relaxed);
            self.ui_state.tuner_midi.store(tr.midi_note as i32, Ordering::Relaxed);
            self.ui_state.tuner_cents.store(tr.cents, Ordering::Relaxed);
            self.ui_state.tuner_locked.store(tr.locked, Ordering::Relaxed);
        }

        ProcessStatus::Normal
    }
}

impl Vst3Plugin for ThaaanAmp {
    const VST3_CLASS_ID: [u8; 16] = *b"ThaaanAmpVst3001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nih_export_vst3!(ThaaanAmp);

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn all_five_presets_process_through_vst3_rig_cleanly() {
        let sr = 48_000.0;
        let factory = builtin_factory_irs(sr as u32);
        let pluck: Vec<f32> = (0..2048)
            .map(|i| {
                let t = i as f32 / sr;
                (-t * 3.5).exp() * 0.28 * (2.0 * PI * 196.0 * t).sin()
            })
            .collect();

        for preset in PresetId::ALL {
            let mut plugin = ThaaanAmp::default();
            let rp = preset.params();
            plugin.rig.swap_ir(factory[preset.cab_index()].clone());
            plugin.rig.apply_update(thaaan_dsp::params::ParamUpdate::ApplyRigParams(Box::new(rp)));
            let mut l = vec![0.0_f32; pluck.len()];
            let mut r = vec![0.0_f32; pluck.len()];
            plugin.rig.process_block(&pluck, &mut l, &mut r);
            let pk = l.iter().chain(r.iter()).fold(0.0_f32, |a, &b| a.max(b.abs()));
            assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()));
            assert!(pk > 0.02, "preset {:?} too quiet: {pk}", preset);
            assert!(pk <= thaaan_dsp::rig::LIMITER_CEILING + 1e-4);
        }
    }
}
