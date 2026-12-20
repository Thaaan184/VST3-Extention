use std::f32::consts::PI;
use thaaan_dsp::cab_ir::builtin_factory_irs;
use thaaan_dsp::params::ParamUpdate;
use thaaan_dsp::post_fx::{Delay, PostFxChain, TapTempoTracker};
use thaaan_dsp::presets::PresetId;
use thaaan_dsp::rig::{GuitarRig, LIMITER_CEILING};

#[test]
fn tap_tempo_averages_last_four_intervals_and_resets_after_2500ms() {
    let mut tt = TapTempoTracker::new();
    assert_eq!(tt.tap(1000), None);
    assert!((tt.tap(1500).unwrap() - 500.0).abs() < 1e-3);
    assert!((tt.tap(2000).unwrap() - 500.0).abs() < 1e-3);
    assert!((tt.tap(2500).unwrap() - 500.0).abs() < 1e-3);
    assert_eq!(tt.tap(6000), None);
    assert!((tt.tap(6300).unwrap() - 300.0).abs() < 1e-3);
}

#[test]
fn delay_echoes_at_configured_time_and_clamps_feedback() {
    let mut d = Delay::new(48_000.0);
    d.set_params(100.0, 0.99, 6000.0, 0.5, false);
    let mut out = vec![0.0_f32; 9600];
    for (i, slot) in out.iter_mut().enumerate() {
        let x = if i == 0 { 1.0 } else { 0.0 };
        *slot = d.process_sample(x);
    }
    assert!(out[0] > 0.45);
    assert!(out[4800].abs() > 0.15, "missing 100ms echo at sample 4800");
    assert!(out.iter().all(|v| v.is_finite() && v.abs() <= 2.0));
}

#[test]
fn all_five_presets_produce_audible_finite_limiter_clamped_audio() {
    let sr = 48_000.0_f32;
    let factory = builtin_factory_irs(sr as u32);
    let pluck: Vec<f32> = (0..4096)
        .map(|i| {
            let t = i as f32 / sr;
            let env = (-t * 4.0).exp();
            env * (0.28 * (2.0 * PI * 196.0 * t).sin() + 0.12 * (2.0 * PI * 392.0 * t).sin())
        })
        .collect();

    for preset in PresetId::ALL {
        let mut rig = GuitarRig::new(sr);
        rig.swap_ir(factory[preset.cab_index()].clone());
        rig.apply_update(ParamUpdate::ApplyRigParams(Box::new(preset.params())));
        let mut out_l = vec![0.0_f32; pluck.len()];
        let mut out_r = vec![0.0_f32; pluck.len()];
        rig.process_block(&pluck, &mut out_l, &mut out_r);
        let max_abs = out_l.iter().chain(out_r.iter()).fold(0.0_f32, |a, &b| a.max(b.abs()));
        assert!(out_l.iter().chain(out_r.iter()).all(|v| v.is_finite()), "NaN/Inf in {:?}", preset);
        assert!(max_abs > 0.02, "preset {:?} produced near-silence ({max_abs})", preset);
        assert!(max_abs <= LIMITER_CEILING + 1e-4, "limiter exceeded in {:?}: {max_abs}", preset);
    }

    let mut post = PostFxChain::new(sr);
    let (l, r) = post.process_stereo(0.3);
    assert!(l.is_finite() && r.is_finite());
}
