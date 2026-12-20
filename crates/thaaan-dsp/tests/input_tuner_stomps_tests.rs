use std::f32::consts::PI;
use thaaan_dsp::input::InputConditioner;
use thaaan_dsp::stomps::{Compressor, Distortion, Overdrive};
use thaaan_dsp::tuner::YinTuner;

#[test]
fn noise_gate_attenuates_below_threshold_with_hysteresis() {
    let mut cond = InputConditioner::new(48_000.0);
    cond.update(0.0, false, false, false, -30.0, 1.0, 10.0, 20.0, false);
    let mut quiet_out = 0.0_f32;
    for _ in 0..4800 {
        quiet_out = cond.process_sample(0.005).abs();
    }
    assert!(quiet_out < 1e-4, "expected gated silence, got {quiet_out}");
    assert!(!cond.is_gate_open());
    let mut loud_peak = 0.0_f32;
    for _ in 0..2400 {
        loud_peak = loud_peak.max(cond.process_sample(0.25).abs());
    }
    assert!(loud_peak > 0.20, "expected open gate, got {loud_peak}");
    assert!(cond.is_gate_open());
}

#[test]
fn hum_filter_attenuates_50hz_and_60hz_while_preserving_guitar_fundamentals() {
    let sr = 48_000.0;
    let measure = |freq: f32| -> f32 {
        let mut cond = InputConditioner::new(sr);
        cond.update(0.0, false, true, false, -80.0, 1.0, 10.0, 20.0, true);
        let mut energy = 0.0_f32;
        for i in 0..9600 {
            let y = cond.process_sample(0.5 * (2.0 * PI * freq * i as f32 / sr).sin());
            if i >= 4800 {
                energy += y * y;
            }
        }
        (energy / 4800.0).sqrt()
    };

    let rms_50 = measure(50.0);
    let rms_60 = measure(60.0);
    let rms_330 = measure(330.0);
    assert!(rms_330 > rms_50 * 4.0, "50 Hz hum not attenuated enough: 50Hz={rms_50}, 330Hz={rms_330}");
    assert!(rms_330 > rms_60 * 4.0, "60 Hz hum not attenuated enough: 60Hz={rms_60}, 330Hz={rms_330}");
}

#[test]
fn hiz_bright_eq_boosts_high_shelf_above_3200hz() {
    let sr = 48_000.0;
    let measure = |bright: bool| -> f32 {
        let mut cond = InputConditioner::new(sr);
        cond.update(0.0, bright, false, false, -80.0, 1.0, 10.0, 20.0, true);
        let mut energy = 0.0_f32;
        for i in 0..4800 {
            let y = cond.process_sample(0.25 * (2.0 * PI * 6000.0 * i as f32 / sr).sin());
            if i >= 1200 {
                energy += y * y;
            }
        }
        (energy / 3600.0).sqrt()
    };
    assert!(measure(true) > measure(false) * 1.4, "Hi-Z Bright EQ did not boost 6 kHz");
}

#[test]
fn yin_tuner_detects_e2_a2_and_e4_within_cents() {
    let sr = 48_000.0;
    for (target_hz, expected_midi) in [(82.4069_f32, 40_i16), (110.0_f32, 45_i16), (329.6276_f32, 64_i16)] {
        let mut tuner = YinTuner::new(sr);
        let buf: Vec<f32> = (0..4096)
            .map(|i| 0.5 * (2.0 * PI * target_hz * i as f32 / sr).sin())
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
        let s = 0.8 * (2.0 * PI * 220.0 * i as f32 / 48_000.0).sin();
        let y_c = comp.process_sample(s);
        let y_o = od.process_sample(s);
        let y_d = dist.process_sample(s);
        assert!(y_c.is_finite() && y_o.is_finite() && y_d.is_finite());
        if i > 1200 {
            comp_peak = comp_peak.max(y_c.abs());
        }
    }
    assert!(comp_peak < 0.65, "compressor did not reduce loud peak: {comp_peak}");
}
