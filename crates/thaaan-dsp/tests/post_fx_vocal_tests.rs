use ampli_dsp::post_fx::{Delay, PostFxChain, TapTempoTracker};
use ampli_dsp::vocal::VocalStrip;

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
fn vocal_strip_removes_sub_80hz_rumble() {
    let mut vs = VocalStrip::new(48_000.0);
    vs.set_params(-60.0, 0.0, 0.0, 0.0, -12.0, 2.0, 0.2, false);
    let mut e_30hz = 0.0_f32;
    let mut e_1khz = 0.0_f32;
    for i in 0..4800 {
        let (y, _) = vs.process_sample(0.5 * (2.0 * std::f32::consts::PI * 30.0 * i as f32 / 48_000.0).sin());
        if i > 1000 { e_30hz += y * y; }
    }
    vs.reset();
    for i in 0..4800 {
        let (y, _) = vs.process_sample(0.5 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin());
        if i > 1000 { e_1khz += y * y; }
    }
    assert!(e_1khz > e_30hz * 10.0);
    let mut post = PostFxChain::new(48_000.0);
    let (l, r) = post.process_stereo(0.3);
    assert!(l.is_finite() && r.is_finite());
}
