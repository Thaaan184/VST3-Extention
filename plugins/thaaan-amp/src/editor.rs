use std::f32::consts::PI;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use nih_plug::prelude::{Editor, EnumParam, FloatParam, Param, ParamSetter};
use nih_plug_egui::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, Vec2,
};
use nih_plug_egui::{create_egui_editor, EguiState};
use thaaan_dsp::presets::PresetId;

use crate::{AmpChannel, CabSelect, SharedUiState, ThaaanAmpParams};

// Industrial Hardware Rack tokens (synced with DESIGN.md)
pub const BG_CANVAS: Color32 = Color32::from_rgb(0x14, 0x15, 0x17);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x1D, 0x1F, 0x23);
pub const BG_RECESSED: Color32 = Color32::from_rgb(0x10, 0x11, 0x13);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x23, 0x26, 0x2B);
pub const BG_CONTROL_HOVER: Color32 = Color32::from_rgb(0x2B, 0x2F, 0x36);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x2C, 0x30, 0x37);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xEA, 0xEC, 0xEF);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9A, 0xA1, 0xAC);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x6C, 0x73, 0x7F);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xE5, 0x95, 0x38);
pub const ACCENT_AMBER_DIM: Color32 = Color32::from_rgb(0x2E, 0x22, 0x15);
pub const SIGNAL_OK: Color32 = Color32::from_rgb(0x2F, 0xB3, 0x6D);
pub const SIGNAL_CLIP: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
pub const LED_OFF: Color32 = Color32::from_rgb(0x36, 0x3B, 0x44);

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub struct EditorViewState {
    pub in_meter: f32,
    pub out_meter_l: f32,
    pub out_meter_r: f32,
}

impl Default for EditorViewState {
    fn default() -> Self {
        Self {
            in_meter: 0.0,
            out_meter_l: 0.0,
            out_meter_r: 0.0,
        }
    }
}

pub fn create(params: Arc<ThaaanAmpParams>, ui_state: Arc<SharedUiState>) -> Option<Box<dyn Editor>> {
    let egui_state: Arc<EguiState> = params.editor_state.clone();
    create_egui_editor(
        egui_state,
        EditorViewState::default(),
        |egui_ctx, _state| {
            apply_rack_theme(egui_ctx);
        },
        move |egui_ctx, setter, view_state| {
            // Reclaim any retired cabinet IR buffer off the audio thread
            if let Some(mut trash) = ui_state.retired_ir.try_lock() {
                let _ = trash.take();
            }

            // Smooth meter ballistics
            let decay = 0.84_f32;
            view_state.in_meter = ui_state
                .in_peak
                .load(Ordering::Relaxed)
                .max(view_state.in_meter * decay);
            view_state.out_meter_l = ui_state
                .out_peak_l
                .load(Ordering::Relaxed)
                .max(view_state.out_meter_l * decay);
            view_state.out_meter_r = ui_state
                .out_peak_r
                .load(Ordering::Relaxed)
                .max(view_state.out_meter_r * decay);

            draw_editor(egui_ctx, setter, &params, &ui_state, view_state);
            egui_ctx.request_repaint();
        },
    )
}

pub fn apply_rack_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG_CANVAS;
    style.visuals.window_fill = BG_CANVAS;
    style.visuals.extreme_bg_color = BG_RECESSED;
    style.visuals.faint_bg_color = BG_SURFACE;
    style.visuals.selection.bg_fill = ACCENT_AMBER_DIM;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    style.visuals.widgets.inactive.bg_fill = BG_CONTROL;
    style.visuals.widgets.inactive.weak_bg_fill = BG_CONTROL;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.hovered.bg_fill = BG_CONTROL_HOVER;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.active.bg_fill = ACCENT_AMBER_DIM;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    ctx.set_style(style);
}

fn draw_editor(
    ctx: &egui::Context,
    setter: &ParamSetter,
    params: &ThaaanAmpParams,
    ui_state: &SharedUiState,
    view: &EditorViewState,
) {
    let global_bypass = params.global_bypass.value();

    // Top rack bar
    egui::TopBottomPanel::top("rack_header")
        .exact_height(50.0)
        .frame(
            egui::Frame::NONE
                .fill(BG_SURFACE)
                .inner_margin(egui::Margin::symmetric(14, 8))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                // Brand wordmark + live power dot
                let dot_color = if global_bypass { SIGNAL_CLIP } else { SIGNAL_OK };
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 3.8, dot_color);
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("THAAAN AMP")
                        .size(14.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );

                ui.add_space(12.0);
                draw_vsep(ui, 26.0);
                ui.add_space(10.0);

                // 5 Preset buttons
                let active_idx = params.active_preset.load(Ordering::Relaxed);
                for preset in PresetId::ALL {
                    let is_active = active_idx == preset as u32;
                    let fill = if is_active { ACCENT_AMBER_DIM } else { BG_RECESSED };
                    let stroke = if is_active {
                        Stroke::new(1.0_f32, ACCENT_AMBER)
                    } else {
                        Stroke::new(1.0_f32, BORDER_SUBTLE)
                    };
                    let txt_col = if is_active { TEXT_PRIMARY } else { TEXT_SECONDARY };
                    let btn = egui::Button::new(
                        egui::RichText::new(preset.name()).size(11.0).color(txt_col),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(btn).clicked() {
                        apply_preset(setter, params, preset);
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Global Bypass button
                    let bp_fill = if global_bypass {
                        Color32::from_rgb(0x3C, 0x1A, 0x1C)
                    } else {
                        BG_RECESSED
                    };
                    let bp_stroke = if global_bypass {
                        Stroke::new(1.0_f32, SIGNAL_CLIP)
                    } else {
                        Stroke::new(1.0_f32, BORDER_SUBTLE)
                    };
                    let bp_txt = if global_bypass { SIGNAL_CLIP } else { TEXT_SECONDARY };
                    let bp_label = if global_bypass { "BYPASSED" } else { "BYPASS" };
                    let bp_btn = egui::Button::new(
                        egui::RichText::new(bp_label).size(10.5).strong().color(bp_txt),
                    )
                    .fill(bp_fill)
                    .stroke(bp_stroke)
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(72.0, 26.0));
                    if ui.add(bp_btn).clicked() {
                        setter.begin_set_parameter(&params.global_bypass);
                        setter.set_parameter(&params.global_bypass, !global_bypass);
                        setter.end_set_parameter(&params.global_bypass);
                    }

                    ui.add_space(10.0);
                    draw_tuner_bay(ui, ui_state);
                });
            });
        });

    // Main rack canvas
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(BG_CANVAS)
                .inner_margin(egui::Margin::symmetric(14, 12)),
        )
        .show(ctx, |ui| {
            let full_w = ui.available_width();
            let gap = 10.0_f32;

            // ROW 1: Input / Hi-Z | Compressor | Overdrive
            let r1_h = 148.0_f32;
            let w_input = ((full_w - gap * 2.0) * 0.49).floor();
            let w_comp = ((full_w - gap * 2.0) * 0.19).floor();
            let w_od = (full_w - gap * 2.0 - w_input - w_comp).floor();

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // INPUT / HI-Z
                rack_panel(ui, w_input, r1_h, |ui| {
                    let gate_open = ui_state.gate_open.load(Ordering::Relaxed);
                    panel_header_simple(ui, "INPUT / HI-Z LINE-IN", Some(("GATE", gate_open, SIGNAL_OK)));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        draw_meter_column(ui, "IN", view.in_meter, 74.0);
                        param_knob(ui, setter, &params.input_gain_db, "GAIN", 22.0, true);
                        param_knob(ui, setter, &params.gate_thresh_db, "GATE", 22.0, !params.gate_bypass.value());
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.add_space(2.0);
                            led_toggle_btn(ui, setter, &params.input_bright_eq, "HI-Z BRIGHT", ACCENT_AMBER, 134.0);
                            led_toggle_btn(ui, setter, &params.input_hum_filter, "HUM 50/60 HZ", ACCENT_AMBER, 134.0);
                            let gate_on = !params.gate_bypass.value();
                            if raw_led_btn(ui, "NOISE GATE", gate_on, SIGNAL_OK, 134.0).clicked() {
                                toggle_bool(setter, &params.gate_bypass, params.gate_bypass.value());
                            }
                        });
                    });
                });

                // COMPRESSOR
                let comp_on = !params.comp_bypass.value();
                rack_panel(ui, w_comp, r1_h, |ui| {
                    panel_header_bypass(ui, "COMPRESSOR", setter, &params.comp_bypass);
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| {
                        param_knob(ui, setter, &params.comp_amount, "AMOUNT", 24.0, comp_on);
                    });
                });

                // OVERDRIVE
                let od_on = !params.od_bypass.value();
                rack_panel(ui, w_od, r1_h, |ui| {
                    panel_header_bypass(ui, "OVERDRIVE", setter, &params.od_bypass);
                    ui.add_space(12.0);
                    let kb = ui.available_width() / 2.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (p, lbl) in [(&params.od_drive, "DRIVE"), (&params.od_tone, "TONE")] {
                            ui.allocate_ui_with_layout(
                                Vec2::new(kb, 92.0),
                                Layout::top_down(Align::Center),
                                |ui| param_knob(ui, setter, p, lbl, 24.0, od_on),
                            );
                        }
                    });
                });
            });

            ui.add_space(gap);

            // ROW 2: Amp Head | Cabinet IR
            let r2_h = 166.0_f32;
            let w_amp = ((full_w - gap) * 0.65).floor();
            let w_cab = (full_w - gap - w_amp).floor();

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // AMP HEAD
                let amp_on = !params.amp_bypass.value();
                rack_panel(ui, w_amp, r2_h, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("AMP HEAD")
                                .size(11.0)
                                .strong()
                                .color(if amp_on { TEXT_PRIMARY } else { TEXT_MUTED }),
                        );
                        ui.add_space(10.0);
                        let cur_ch = params.amp_channel.value();
                        for (ch, lbl) in [
                            (AmpChannel::Clean, "CLEAN"),
                            (AmpChannel::Crunch, "CRUNCH"),
                            (AmpChannel::Lead, "LEAD"),
                            (AmpChannel::Metal, "METAL"),
                        ] {
                            let active = cur_ch == ch && amp_on;
                            let btn = egui::Button::new(
                                egui::RichText::new(lbl)
                                    .size(10.0)
                                    .strong()
                                    .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                            )
                            .fill(if active { ACCENT_AMBER_DIM } else { BG_RECESSED })
                            .stroke(Stroke::new(1.0_f32, if active { ACCENT_AMBER } else { BORDER_SUBTLE }))
                            .corner_radius(CornerRadius::same(4))
                            .min_size(Vec2::new(60.0, 22.0));
                            if ui.add(btn).clicked() {
                                set_enum(setter, &params.amp_channel, ch);
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            bypass_led_pill(ui, setter, &params.amp_bypass);
                        });
                    });
                    ui.add_space(16.0);
                    let knob_box = ui.available_width() / 6.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (p, lbl) in [
                            (&params.amp_gain, "GAIN"),
                            (&params.amp_bass, "BASS"),
                            (&params.amp_mid, "MID"),
                            (&params.amp_treble, "TREBLE"),
                            (&params.amp_presence, "PRESENCE"),
                            (&params.amp_master, "MASTER"),
                        ] {
                            ui.allocate_ui_with_layout(
                                Vec2::new(knob_box, 102.0),
                                Layout::top_down(Align::Center),
                                |ui| param_knob(ui, setter, p, lbl, 24.0, amp_on),
                            );
                        }
                    });
                });

                // CABINET IR
                let cab_on = !params.cab_bypass.value();
                rack_panel(ui, w_cab, r2_h, |ui| {
                    panel_header_bypass(ui, "CABINET IR", setter, &params.cab_bypass);
                    ui.add_space(5.0);
                    let cur_cab = params.cab_select.value();
                    let inner_w = ui.available_width();
                    let btn_w = ((inner_w - 6.0) * 0.5).floor();
                    let cabs = [
                        CabSelect::OpenClean1x12,
                        CabSelect::VintageBritish4x12,
                        CabSelect::ModernTight4x12,
                        CabSelect::CustomWav,
                    ];
                    for pair in cabs.chunks(2) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for cab in pair {
                                let active = cur_cab == *cab && cab_on;
                                let btn = egui::Button::new(
                                    egui::RichText::new(cab.short_label())
                                        .size(10.0)
                                        .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                                )
                                .fill(if active { ACCENT_AMBER_DIM } else { BG_RECESSED })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if active { ACCENT_AMBER } else { BORDER_SUBTLE },
                                ))
                                .corner_radius(CornerRadius::same(4))
                                .min_size(Vec2::new(btn_w, 22.0));
                                if ui.add(btn).clicked() {
                                    set_enum(setter, &params.cab_select, *cab);
                                    if *cab != CabSelect::CustomWav {
                                        *ui_state.ir_status.lock() =
                                            format!("Built-in: {}", cab.short_label());
                                        ui_state.ir_is_error.store(false, Ordering::Relaxed);
                                    }
                                }
                            }
                        });
                    }
                    ui.add_space(2.0);
                    let load_btn = egui::Button::new(
                        egui::RichText::new("Load Custom .WAV IR")
                            .size(10.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    )
                    .fill(BG_CONTROL)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(inner_w, 22.0));
                    if ui.add(load_btn).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Impulse Response WAV", &["wav"])
                            .pick_file()
                        {
                            let sr = ui_state.sample_rate.load(Ordering::Relaxed).max(8_000);
                            match crate::ir_loader::load_wav_ir(&path, sr) {
                                Ok(ir) => {
                                    let status = format!("Custom: {}", ir.name);
                                    *params.custom_ir_path.lock() =
                                        path.to_string_lossy().to_string();
                                    *ui_state.pending_ir.lock() = Some(ir);
                                    *ui_state.ir_status.lock() = status;
                                    ui_state.ir_is_error.store(false, Ordering::Relaxed);
                                    set_enum(setter, &params.cab_select, CabSelect::CustomWav);
                                }
                                Err(err) => {
                                    *ui_state.ir_status.lock() = err;
                                    ui_state.ir_is_error.store(true, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                    ui.add_space(3.0);
                    let status_text = ui_state.ir_status.lock().clone();
                    let is_err = ui_state.ir_is_error.load(Ordering::Relaxed);
                    egui::Frame::NONE
                        .fill(BG_RECESSED)
                        .stroke(Stroke::new(1.0_f32, if is_err { SIGNAL_CLIP } else { BORDER_SUBTLE }))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.set_width((inner_w - 18.0).max(0.0));
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(status_text)
                                        .size(9.5)
                                        .color(if is_err { SIGNAL_CLIP } else { TEXT_SECONDARY }),
                                )
                                .truncate(),
                            );
                        });
                });
            });

            ui.add_space(gap);

            // ROW 3: Chorus | Delay | Reverb | Output
            let r3_h = 150.0_f32;
            let w_cho = ((full_w - gap * 3.0) * 0.14).floor();
            let w_dly = ((full_w - gap * 3.0) * 0.34).floor();
            let w_rev = ((full_w - gap * 3.0) * 0.24).floor();
            let w_out = (full_w - gap * 3.0 - w_cho - w_dly - w_rev).floor();

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                let cho_on = !params.chorus_bypass.value();
                rack_panel(ui, w_cho, r3_h, |ui| {
                    panel_header_bypass(ui, "CHORUS", setter, &params.chorus_bypass);
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| {
                        param_knob(ui, setter, &params.chorus_mix, "MIX", 22.0, cho_on);
                    });
                });

                let dly_on = !params.delay_bypass.value();
                rack_panel(ui, w_dly, r3_h, |ui| {
                    panel_header_bypass(ui, "DELAY", setter, &params.delay_bypass);
                    ui.add_space(12.0);
                    let kb = ui.available_width() / 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (p, lbl) in [
                            (&params.delay_time_ms, "TIME"),
                            (&params.delay_feedback, "FDBK"),
                            (&params.delay_mix, "MIX"),
                        ] {
                            ui.allocate_ui_with_layout(
                                Vec2::new(kb, 90.0),
                                Layout::top_down(Align::Center),
                                |ui| param_knob(ui, setter, p, lbl, 22.0, dly_on),
                            );
                        }
                    });
                });

                let rev_on = !params.reverb_bypass.value();
                rack_panel(ui, w_rev, r3_h, |ui| {
                    panel_header_bypass(ui, "REVERB", setter, &params.reverb_bypass);
                    ui.add_space(12.0);
                    let kb = ui.available_width() / 2.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (p, lbl) in [
                            (&params.reverb_size, "SIZE"),
                            (&params.reverb_mix, "MIX"),
                        ] {
                            ui.allocate_ui_with_layout(
                                Vec2::new(kb, 90.0),
                                Layout::top_down(Align::Center),
                                |ui| param_knob(ui, setter, p, lbl, 22.0, rev_on),
                            );
                        }
                    });
                });

                let lim_hit = ui_state.limiter_active.load(Ordering::Relaxed);
                rack_panel(ui, w_out, r3_h, |ui| {
                    panel_header_simple(ui, "OUTPUT  -0.3 dB", Some(("LIM", lim_hit, SIGNAL_CLIP)));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        param_knob(ui, setter, &params.output_gain_db, "LEVEL", 22.0, true);
                        ui.add_space(4.0);
                        draw_meter_column(ui, "L", view.out_meter_l, 74.0);
                        draw_meter_column(ui, "R", view.out_meter_r, 74.0);
                        let pk_db = linear_to_db_str(view.out_meter_l.max(view.out_meter_r));
                        ui.vertical(|ui| {
                            ui.add_space(24.0);
                            ui.label(egui::RichText::new("PEAK").size(9.0).color(TEXT_MUTED));
                            ui.label(
                                egui::RichText::new(pk_db)
                                    .size(10.5)
                                    .monospace()
                                    .color(TEXT_PRIMARY),
                            );
                        });
                    });
                });
            });
        });
}

fn draw_tuner_bay(ui: &mut egui::Ui, state: &SharedUiState) {
    let locked = state.tuner_locked.load(Ordering::Relaxed);
    let midi = state.tuner_midi.load(Ordering::Relaxed);
    let cents = state.tuner_cents.load(Ordering::Relaxed).clamp(-50.0, 50.0);

    let (note_str, in_tune) = if locked && midi >= 0 {
        let idx = (midi % 12) as usize;
        let oct = midi / 12 - 1;
        (format!("{}{}", NOTE_NAMES[idx], oct), cents.abs() <= 5.0)
    } else {
        ("---".to_string(), false)
    };

    egui::Frame::NONE
        .fill(BG_RECESSED)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.set_min_size(Vec2::new(178.0, 22.0));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(note_str)
                        .size(14.5)
                        .strong()
                        .monospace()
                        .color(if !locked {
                            TEXT_MUTED
                        } else if in_tune {
                            SIGNAL_OK
                        } else {
                            ACCENT_AMBER
                        }),
                );
                ui.add_space(6.0);
                let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(78.0, 12.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(bar_rect, 2.0, Color32::from_rgb(0x18, 0x1A, 0x1E));
                let cx = bar_rect.center().x;
                painter.line_segment(
                    [Pos2::new(cx, bar_rect.top() + 1.0), Pos2::new(cx, bar_rect.bottom() - 1.0)],
                    Stroke::new(1.0_f32, TEXT_MUTED),
                );
                if locked {
                    let norm = cents / 50.0;
                    let mx = cx + norm * (bar_rect.width() * 0.44);
                    let col = if in_tune { SIGNAL_OK } else { ACCENT_AMBER };
                    painter.rect_filled(
                        Rect::from_center_size(Pos2::new(mx, bar_rect.center().y), Vec2::new(4.0, 10.0)),
                        1.0,
                        col,
                    );
                }
                ui.add_space(6.0);
                let cents_txt = if locked {
                    format!("{:+.0}c", cents)
                } else {
                    "TUNER".to_string()
                };
                ui.label(
                    egui::RichText::new(cents_txt)
                        .size(9.5)
                        .monospace()
                        .color(TEXT_SECONDARY),
                );
            });
        });
}

fn rack_panel(ui: &mut egui::Ui, width: f32, height: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect(
        rect,
        6.0,
        BG_SURFACE,
        Stroke::new(1.0_f32, BORDER_SUBTLE),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(Vec2::new(12.0, 10.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.set_clip_rect(inner);
    add_contents(&mut child);
}

fn panel_header_simple(ui: &mut egui::Ui, title: &str, led: Option<(&str, bool, Color32)>) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(11.0).strong().color(TEXT_PRIMARY));
        if let Some((lbl, on, col)) = led {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(lbl)
                        .size(9.5)
                        .color(if on { col } else { TEXT_MUTED }),
                );
                let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.2, if on { col } else { LED_OFF });
            });
        }
    });
}

fn panel_header_bypass(ui: &mut egui::Ui, title: &str, setter: &ParamSetter, bypass: &nih_plug::params::BoolParam) {
    let is_on = !bypass.value();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .size(11.0)
                .strong()
                .color(if is_on { TEXT_PRIMARY } else { TEXT_MUTED }),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            bypass_led_pill(ui, setter, bypass);
        });
    });
}

fn bypass_led_pill(ui: &mut egui::Ui, setter: &ParamSetter, bypass: &nih_plug::params::BoolParam) {
    let is_on = !bypass.value();
    let label = if is_on { "ON" } else { "OFF" };
    let col = if is_on { ACCENT_AMBER } else { TEXT_MUTED };
    let fill = if is_on { ACCENT_AMBER_DIM } else { BG_RECESSED };
    let btn = egui::Button::new(egui::RichText::new(label).size(9.5).strong().color(col))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, if is_on { ACCENT_AMBER } else { BORDER_SUBTLE }))
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(36.0, 20.0));
    if ui.add(btn).clicked() {
        toggle_bool(setter, bypass, bypass.value());
    }
}

fn led_toggle_btn(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &nih_plug::params::BoolParam,
    label: &str,
    color: Color32,
    width: f32,
) {
    let on = param.value();
    if raw_led_btn(ui, label, on, color, width).clicked() {
        toggle_bool(setter, param, on);
    }
}

fn raw_led_btn(ui: &mut egui::Ui, label: &str, on: bool, color: Color32, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let bg = if resp.hovered() {
        BG_CONTROL_HOVER
    } else if on {
        Color32::from_rgb(0x25, 0x22, 0x1D)
    } else {
        BG_RECESSED
    };
    let border = if resp.hovered() || on { color } else { BORDER_SUBTLE };
    let p = ui.painter();
    p.rect(rect, 4.0, bg, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let led_pos = Pos2::new(rect.left() + 11.0, rect.center().y);
    p.circle_filled(led_pos, 3.2, if on { color } else { LED_OFF });
    p.text(
        Pos2::new(rect.left() + 21.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.0),
        if on { TEXT_PRIMARY } else { TEXT_SECONDARY },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn param_knob(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    label: &str,
    radius: f32,
    enabled: bool,
) {
    let norm = param.modulated_normalized_value();
    let val_str = param.normalized_value_to_string(norm, true);
    let size = Vec2::new(radius * 2.0 + 18.0, radius * 2.0 + 34.0);

    let (full_rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let center = Pos2::new(full_rect.center().x, full_rect.top() + radius + 12.0);

    if resp.drag_started() {
        setter.begin_set_parameter(param);
    }
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let sens = if fine { 0.0018 } else { 0.006 };
        let delta = -resp.drag_delta().y * sens;
        let next = (param.unmodulated_normalized_value() + delta).clamp(0.0, 1.0);
        setter.set_parameter_normalized(param, next);
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(param);
    }
    if resp.double_clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter_normalized(param, param.default_normalized_value());
        setter.end_set_parameter(param);
    }

    let p = ui.painter();
    // Label above knob
    p.text(
        Pos2::new(full_rect.center().x, full_rect.top() + 5.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.5),
        if enabled { TEXT_SECONDARY } else { TEXT_MUTED },
    );

    // 270 deg rotary track (from 135 deg to 405 deg)
    let start_ang = PI * 0.75;
    let sweep = PI * 1.5;
    let cur_ang = start_ang + norm.clamp(0.0, 1.0) * sweep;
    let track_r = radius - 1.0;

    draw_arc(p, center, track_r, start_ang, start_ang + sweep, Stroke::new(3.0_f32, BORDER_SUBTLE));
    let arc_col = if enabled { ACCENT_AMBER } else { TEXT_MUTED };
    if norm > 0.005 {
        draw_arc(p, center, track_r, start_ang, cur_ang, Stroke::new(3.0_f32, arc_col));
    }

    // Dial cap
    let cap_r = radius - 6.0;
    let ring_col = if resp.hovered() || resp.dragged() {
        ACCENT_AMBER
    } else {
        Color32::from_rgb(0x34, 0x38, 0x41)
    };
    p.circle_filled(center, cap_r, Color32::from_rgb(0x16, 0x18, 0x1C));
    p.circle_stroke(center, cap_r, Stroke::new(1.0_f32, ring_col));

    // Pointer notch
    let p_in = Pos2::new(center.x + cur_ang.cos() * (cap_r * 0.28), center.y + cur_ang.sin() * (cap_r * 0.28));
    let p_out = Pos2::new(center.x + cur_ang.cos() * (cap_r * 0.86), center.y + cur_ang.sin() * (cap_r * 0.86));
    p.line_segment(
        [p_in, p_out],
        Stroke::new(2.2_f32, if enabled { TEXT_PRIMARY } else { TEXT_MUTED }),
    );

    // Numeric value below knob
    p.text(
        Pos2::new(full_rect.center().x, full_rect.bottom() - 7.0),
        Align2::CENTER_CENTER,
        val_str,
        FontId::monospace(10.0),
        if enabled { TEXT_PRIMARY } else { TEXT_MUTED },
    );

    resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
}

fn draw_arc(painter: &egui::Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
    let steps = 28usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start + (end - start) * t;
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(Shape::line(pts, stroke));
}

fn draw_meter_column(ui: &mut egui::Ui, label: &str, linear_peak: f32, height: f32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, height), Sense::hover());
        let p = ui.painter();
        p.rect(rect, 3.0, BG_RECESSED, Stroke::new(1.0_f32, BORDER_SUBTLE), StrokeKind::Inside);

        let db = if linear_peak <= 1e-5 {
            -60.0
        } else {
            (20.0 * linear_peak.log10()).clamp(-60.0, 0.0)
        };
        let norm = (db + 60.0) / 60.0;
        let segs = 14usize;
        let inner = rect.shrink(2.0);
        let seg_h = (inner.height() - (segs - 1) as f32 * 2.0) / segs as f32;

        for i in 0..segs {
            let threshold = (i as f32 + 0.5) / segs as f32;
            let lit = norm >= threshold;
            let y1 = inner.bottom() - i as f32 * (seg_h + 2.0);
            let y0 = y1 - seg_h;
            let col = if !lit {
                Color32::from_rgb(0x1C, 0x1F, 0x24)
            } else if i >= segs - 1 {
                SIGNAL_CLIP
            } else if i >= segs - 3 {
                ACCENT_AMBER
            } else {
                SIGNAL_OK
            };
            p.rect_filled(Rect::from_min_max(Pos2::new(inner.left(), y0), Pos2::new(inner.right(), y1)), 1.0, col);
        }

        ui.label(egui::RichText::new(label).size(9.0).color(TEXT_MUTED));
    });
}

fn draw_vsep(ui: &mut egui::Ui, h: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, h), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER_SUBTLE);
}

fn toggle_bool(setter: &ParamSetter, param: &nih_plug::params::BoolParam, current: bool) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, !current);
    setter.end_set_parameter(param);
}

fn set_enum<T: nih_plug::prelude::Enum + PartialEq>(
    setter: &ParamSetter,
    param: &EnumParam<T>,
    value: T,
) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn set_float(setter: &ParamSetter, param: &FloatParam, value: f32) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn set_bool(setter: &ParamSetter, param: &nih_plug::params::BoolParam, value: bool) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn apply_preset(setter: &ParamSetter, params: &ThaaanAmpParams, preset: PresetId) {
    let rp = preset.params();
    params.active_preset.store(preset as u32, Ordering::Relaxed);
    set_float(setter, &params.input_gain_db, rp.input_gain_db);
    set_bool(setter, &params.input_bright_eq, rp.input_bright_eq);
    set_bool(setter, &params.input_hum_filter, rp.input_hum_filter);
    set_bool(setter, &params.gate_bypass, rp.gate_bypass);
    set_float(setter, &params.gate_thresh_db, rp.gate_threshold_db);
    set_bool(setter, &params.comp_bypass, rp.comp_bypass);
    let comp_amt = ((-12.0 - rp.comp_threshold_db) / 22.0).clamp(0.0, 1.0);
    set_float(setter, &params.comp_amount, comp_amt);
    set_bool(setter, &params.od_bypass, rp.od_bypass);
    set_float(setter, &params.od_drive, rp.od_drive);
    set_float(setter, &params.od_tone, rp.od_tone);
    set_bool(setter, &params.amp_bypass, rp.amp_bypass);
    set_enum(setter, &params.amp_channel, rp.amp_model.into());
    set_float(setter, &params.amp_gain, rp.amp_gain);
    set_float(setter, &params.amp_bass, rp.amp_bass);
    set_float(setter, &params.amp_mid, rp.amp_mid);
    set_float(setter, &params.amp_treble, rp.amp_treble);
    set_float(setter, &params.amp_presence, rp.amp_presence);
    set_float(setter, &params.amp_master, rp.amp_master);
    set_bool(setter, &params.cab_bypass, rp.cab_bypass);
    set_enum(setter, &params.cab_select, CabSelect::from_index(preset.cab_index()));
    set_bool(setter, &params.chorus_bypass, rp.chorus_bypass);
    set_float(setter, &params.chorus_mix, rp.chorus_mix);
    set_bool(setter, &params.delay_bypass, rp.delay_bypass);
    set_float(setter, &params.delay_time_ms, rp.delay_time_ms);
    set_float(setter, &params.delay_feedback, rp.delay_feedback);
    set_float(setter, &params.delay_mix, rp.delay_mix);
    set_bool(setter, &params.reverb_bypass, rp.reverb_bypass);
    set_float(setter, &params.reverb_size, rp.reverb_size);
    set_float(setter, &params.reverb_mix, rp.reverb_mix);
    set_float(setter, &params.output_gain_db, rp.output_gain_db);
}

fn linear_to_db_str(lin: f32) -> String {
    if lin <= 1e-4 {
        "-inf dB".to_string()
    } else {
        format!("{:+.1} dB", (20.0 * lin.log10()).clamp(-60.0, 0.0))
    }
}
