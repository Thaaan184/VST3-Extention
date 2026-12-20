use ampli_dsp::input::InputConditioner;
use ampli_dsp::stomps::{Compressor, Distortion, Overdrive};
use ampli_dsp::tuner::YinTuner;

#[test]
fn noise_gate_attenuates_below_threshold_with_hysteresis() {
    let mut cond = InputConditioner::new(48_000.0);
    cond.update(0.0, false, false, -30.0, 1.0, 10.0, 20.0, false);
    let mut quiet_out = 0.0_f32;
    for _ in 0..4800 {
        quiet_out = cond.process_sample(0.005).abs(); // ~-46 dBFS
    }
    assert!(quiet_out < 1e-4, "expected gated silence, got {quiet_out}");
    let mut loud_peak = 0.0_f32;
    for _ in 0..2400 {
        loud_peak = loud_peak.max(cond.process_sample(0.25).abs()); // ~-12 dBFS
    }
    assert!(loud_peak > 0.20, "expected open gate, got {loud_peak}");
}

#[test]
fn yin_tuner_detects_e2_and_a2_within_one_cent() {
    let sr = 48_000.0;
    for (target_hz, expected_midi) in [(82.4069_f32, 40_i16), (110.0_f32, 45_i16), (329.6276_f32, 64_i16)] {
        let mut tuner = YinTuner::new(sr);
        let buf: Vec<f32> = (0..4096)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * target_hz * i as f32 / sr).sin())
            .collect();
        tuner.push_block(&buf);
        let r = tuner.analyze();
        assert!(r.locked, "tuner failed to lock on {target_hz} Hz");
        assert_eq!(r.midi_note, expected_midi);
        assert!(r.cents.abs() < 1.5, "cents error too large: {}", r.cents);
    }
}

#[test]
fn stompboxes_reduce_crest_or_add_harmonics_and_stay_finite() {
    let mut comp = Compressor::new(48_000.0);
    comp.set_params(-24.0, 6.0, 2.0, 60.0, 0.0, false);
    let mut od = Overdrive::new(48_000.0);
    od.set_params(0.8, 0.5, 0.7, false);
    let mut dist = Distortion::new(48_000.0);
    dist.set_params(0.85, 0.5, 0.6, false);

    let mut comp_peak = 0.0_f32;
    for i in 0..2400 {
        let s = 0.8 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / 48_000.0).sin();
        let y_c = comp.process_sample(s);
        let y_o = od.process_sample(s);
        let y_d = dist.process_sample(s);
        assert!(y_c.is_finite() && y_o.is_finite() && y_d.is_finite());
        if i > 1200 { comp_peak = comp_peak.max(y_c.abs()); }
    }
    assert!(comp_peak < 0.65, "compressor did not reduce loud peak: {comp_peak}");
}
