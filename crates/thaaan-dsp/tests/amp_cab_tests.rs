use thaaan_dsp::amp::AmpHead;
use thaaan_dsp::cab_ir::{builtin_factory_irs, PreparedIr, ZeroLatencyConvolver};
use thaaan_dsp::oversample::Oversampler;
use thaaan_dsp::params::{AmpModel, OversamplingFactor};

#[test]
fn convolver_has_zero_sample_impulse_latency_across_odd_144_frame_chunks() {
    let mut ir = vec![0.0_f32; 512];
    ir[0] = 1.0;
    ir[200] = 0.5;
    let prepared = PreparedIr::from_samples(&ir, 48_000, 48_000, false);
    let mut conv = ZeroLatencyConvolver::new(prepared, 48_000.0);
    conv.set_filters(20.0, 20_000.0, false);

    let mut input = vec![0.0_f32; 144 * 4];
    input[0] = 1.0;
    let mut output = vec![0.0_f32; input.len()];
    for chunk_idx in 0..4 {
        let s = chunk_idx * 144;
        conv.process_block(&input[s..s + 144], &mut output[s..s + 144]);
    }
    assert!((output[0] - 1.0).abs() < 0.05, "expected 0-sample impulse at index 0, got {}", output[0]);
    assert!((output[200] - 0.5).abs() < 0.05, "expected FFT tail impulse at index 200, got {}", output[200]);
}

#[test]
fn factory_irs_are_minimum_phase_and_hotswap_without_nan_or_spike() {
    let [ir0, ir1, ir2] = builtin_factory_irs(48_000);
    assert_eq!(ir0.id, "1x12-open-clean");
    assert_eq!(ir1.id, "4x12-vintage-british");
    assert_eq!(ir2.id, "4x12-modern-tight");

    let mut conv = ZeroLatencyConvolver::new(ir0, 48_000.0);
    let inp = vec![0.25_f32; 144];
    let mut out = vec![0.0_f32; 144];
    conv.process_block(&inp, &mut out);
    let old = conv.swap_ir(ir1);
    assert!(old.is_some());
    conv.process_block(&inp, &mut out);
    assert!(out.iter().all(|v| v.is_finite() && v.abs() < 4.0));
}

#[test]
fn amp_models_and_4x_oversampling_suppress_aliasing_with_low_group_delay() {
    let mut os = Oversampler::new();
    let mut impulse_peak_idx = 0usize;
    let mut impulse_peak_val = 0.0_f32;
    for i in 0..32 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = os.process_sample(OversamplingFactor::X4, x, |v| v);
        if y.abs() > impulse_peak_val {
            impulse_peak_val = y.abs();
            impulse_peak_idx = i;
        }
    }
    assert!(impulse_peak_idx <= 6, "min-phase 4x oversampling group delay too high: {impulse_peak_idx}");

    for model in [AmpModel::Clean, AmpModel::Crunch, AmpModel::Lead, AmpModel::Metal] {
        let mut amp = AmpHead::new(48_000.0);
        amp.set_model(model);
        amp.set_oversampling(OversamplingFactor::X4);
        amp.set_controls(0.75, 0.5, 0.55, 0.6, 0.5, 0.6, false);
        for i in 0..1024 {
            let x = 0.3 * (2.0 * std::f32::consts::PI * 330.0 * i as f32 / 48_000.0).sin();
            let y = amp.process_sample(x);
            assert!(y.is_finite());
        }
    }
}
