use thaaan_dsp::util::{db_to_linear, linear_to_db, sanitize_sample, Biquad, BiquadMode, OnePoleSmoother};

#[test]
fn sanitize_sample_flushes_non_finite_and_denormals() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(1e-35_f32), 0.0);
    assert!((sanitize_sample(0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn db_roundtrip_and_floor() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!((db_to_linear(-6.0206) - 0.5).abs() < 1e-3);
    assert!(linear_to_db(0.0) <= -120.0);
}

#[test]
fn smoother_converges_without_overshoot() {
    let mut s = OnePoleSmoother::new(0.0, 10.0, 48_000.0);
    s.set_target(1.0);
    let mut last = 0.0;
    for _ in 0..2400 {
        let v = s.next();
        assert!(v >= last && v <= 1.0 + 1e-6);
        last = v;
    }
    assert!(last > 0.99);
}

#[test]
fn biquad_high_shelf_boosts_high_frequencies() {
    let mut f = Biquad::new();
    f.configure(BiquadMode::HighShelf { freq_hz: 3200.0, q: 0.7, gain_db: 4.5 }, 48_000.0);
    let mut low_energy = 0.0_f32;
    let mut high_energy = 0.0_f32;
    for i in 0..4800 {
        let s_low = (2.0 * std::f32::consts::PI * 200.0 * i as f32 / 48_000.0).sin();
        let y_low = f.process(s_low);
        if i > 1000 { low_energy += y_low * y_low; }
    }
    f.reset();
    for i in 0..4800 {
        let s_hi = (2.0 * std::f32::consts::PI * 8000.0 * i as f32 / 48_000.0).sin();
        let y_hi = f.process(s_hi);
        if i > 1000 { high_energy += y_hi * y_hi; }
    }
    assert!(high_energy > low_energy * 2.0);
}
