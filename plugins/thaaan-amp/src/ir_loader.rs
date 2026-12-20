use std::path::Path;
use thaaan_dsp::cab_ir::PreparedIr;

/// Loads a mono or stereo PCM/float WAV file into a minimum-phase `PreparedIr`.
/// Intended strictly for non-audio threads.
pub fn load_wav_ir(path: &Path, target_sample_rate: u32) -> Result<PreparedIr, String> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("custom.wav");

    let mut reader = hound::WavReader::open(path)
        .map_err(|e| format!("Gagal membuka {file_name}: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;

    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Data float tidak valid di {file_name}: {e}"))?,
        hound::SampleFormat::Int => {
            let max_val = match spec.bits_per_sample {
                8 => 128.0_f32,
                16 => 32_768.0_f32,
                24 => 8_388_608.0_f32,
                32 => 2_147_483_648.0_f32,
                bits => return Err(format!("Kedalaman bit {bits} tidak didukung di {file_name}")),
            };
            reader
                .samples::<i32>()
                .map(|r| r.map(|v| v as f32 / max_val))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Data PCM tidak valid di {file_name}: {e}"))?
        }
    };

    if samples.is_empty() {
        return Err(format!("Berkas {file_name} kosong"));
    }

    let mono: Vec<f32> = if channels == 1 {
        samples
    } else {
        samples
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    if mono.is_empty() {
        return Err(format!("Tidak ada frame audio yang valid di {file_name}"));
    }

    Ok(PreparedIr::with_meta(
        "custom",
        file_name,
        &mono,
        spec.sample_rate,
        target_sample_rate,
        true,
    ))
}
