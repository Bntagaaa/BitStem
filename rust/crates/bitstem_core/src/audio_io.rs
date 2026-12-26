//! Pure-Rust audio decoding (`symphonia`), resampling (`rubato`), waveform peak
//! extraction, and export (`hound` WAV, `flacenc` FLAC, optional MP3 feature).

use std::fs::File;
use std::path::Path;

use flacenc::bitsink::ByteSink;
use flacenc::component::BitRepr;
use flacenc::config;
use flacenc::error::Verify;
use flacenc::source::MemSource;
use rubato::{FftFixedIn, Resampler};
use serde::{Deserialize, Serialize};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::error::{BitStemError, Result};
use crate::separator::{StemBuffer, SAMPLE_RATE};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Wav16,
    Wav24,
    Flac,
    Mp3,
}

/// Decodes any supported audio file into planar 44.1 kHz stereo `f32`.
///
/// Uses pure-Rust `symphonia` first and falls back to desktop `ffmpeg` for
/// codecs/containers like Opus inside `.webm`.
pub fn decode_to_stereo_44k(path: &Path) -> Result<StemBuffer> {
    match decode_with_symphonia(path) {
        Ok(buf) => Ok(buf),
        Err(symphonia_err) => decode_via_ffmpeg(path).map_err(|ffmpeg_err| {
            BitStemError::Decode(format!("{symphonia_err}; ffmpeg fallback: {ffmpeg_err}"))
        }),
    }
}

fn decode_with_symphonia(path: &Path) -> Result<StemBuffer> {
    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| BitStemError::Decode(e.to_string()))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| BitStemError::Decode("No supported audio track found".into()))?;

    let track_id = track.id;
    let src_rate = track.codec_params.sample_rate.unwrap_or(SAMPLE_RATE);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| BitStemError::Decode(e.to_string()))?;

    let mut left = Vec::<f32>::new();
    let mut right = Vec::<f32>::new();

    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let frames = decoded.frames();
        let mut sbuf = SampleBuffer::<f32>::new(frames as u64, spec);
        sbuf.copy_interleaved_ref(decoded);
        let samples = sbuf.samples();

        for i in 0..frames {
            let l = samples[i * channels];
            let r = if channels >= 2 {
                samples[i * channels + 1]
            } else {
                l
            };
            left.push(l);
            right.push(r);
        }
    }

    if left.is_empty() {
        return Err(BitStemError::Decode("Decoded audio buffer is empty".into()));
    }

    if src_rate == SAMPLE_RATE {
        Ok(StemBuffer { left, right })
    } else {
        resample_stereo(&left, &right, src_rate, SAMPLE_RATE)
    }
}

fn decode_via_ffmpeg(path: &Path) -> Result<StemBuffer> {
    let output = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            &path.to_string_lossy(),
            "-f",
            "f32le",
            "-ac",
            "2",
            "-ar",
            &SAMPLE_RATE.to_string(),
            "pipe:1",
        ])
        .output()
        .map_err(|e| BitStemError::Decode(format!("ffmpeg unavailable: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(BitStemError::Decode(format!(
            "ffmpeg exited with {}: {}",
            output.status,
            stderr.trim()
        )));
    }

    let bytes = output.stdout;
    if bytes.len() < 8 {
        return Err(BitStemError::Decode("ffmpeg returned empty audio".into()));
    }

    let frames = bytes.len() / 8;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);

    for chunk in bytes.as_chunks::<8>().0 {
        let l = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let r = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        left.push(l);
        right.push(r);
    }

    Ok(StemBuffer { left, right })
}

fn resample_stereo(
    left: &[f32],
    right: &[f32],
    from_rate: u32,
    to_rate: u32,
) -> Result<StemBuffer> {
    let chunk_size = 1024usize;
    let mut resampler =
        FftFixedIn::<f32>::new(from_rate as usize, to_rate as usize, chunk_size, 2, 2)
            .map_err(|e| BitStemError::Resample(e.to_string()))?;

    let mut out_left =
        Vec::with_capacity((left.len() as f64 * to_rate as f64 / from_rate as f64) as usize + 1024);
    let mut out_right = Vec::with_capacity(out_left.capacity());

    let mut pos = 0usize;
    while pos < left.len() {
        let end = (pos + chunk_size).min(left.len());
        let mut l_chunk = left[pos..end].to_vec();
        let mut r_chunk = right[pos..end].to_vec();
        if l_chunk.len() < chunk_size {
            l_chunk.resize(chunk_size, 0.0);
            r_chunk.resize(chunk_size, 0.0);
        }
        let processed = resampler
            .process(&[l_chunk, r_chunk], None)
            .map_err(|e| BitStemError::Resample(e.to_string()))?;
        out_left.extend_from_slice(&processed[0]);
        out_right.extend_from_slice(&processed[1]);
        pos = end;
    }

    let expected_len = (left.len() as f64 * to_rate as f64 / from_rate as f64).round() as usize;
    out_left.truncate(expected_len);
    out_right.truncate(expected_len);
    Ok(StemBuffer {
        left: out_left,
        right: out_right,
    })
}

/// Computes a normalized peak envelope (`0.0..=1.0`) for Flutter's `WaveformView`.
pub fn waveform_peaks(buffer: &StemBuffer, bars: usize) -> Vec<f32> {
    if bars == 0 || buffer.is_empty() {
        return vec![0.0; bars];
    }
    let len = buffer.len();
    let step = (len as f32 / bars as f32).max(1.0);
    let mut peaks = Vec::with_capacity(bars);
    let mut global_max = 0.0f32;

    for b in 0..bars {
        let start = (b as f32 * step) as usize;
        let end = (((b + 1) as f32 * step) as usize).min(len).max(start + 1);
        let mut peak = 0.0f32;
        for i in start..end {
            let v = buffer.left[i].abs().max(buffer.right[i].abs());
            if v > peak {
                peak = v;
            }
        }
        global_max = global_max.max(peak);
        peaks.push(peak);
    }

    if global_max > 0.0 {
        for p in &mut peaks {
            *p /= global_max;
        }
    }
    peaks
}

/// Exports a stereo `StemBuffer` to disk in the chosen format.
pub fn export_stem(buffer: &StemBuffer, path: &Path, format: ExportFormat) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match format {
        ExportFormat::Wav16 => write_wav(buffer, path, 16),
        ExportFormat::Wav24 => write_wav(buffer, path, 24),
        ExportFormat::Flac => write_flac(buffer, path),
        ExportFormat::Mp3 => Err(BitStemError::Encode(
            "MP3 export requires the optional `mp3` feature or external encoder".into(),
        )),
    }
}

fn write_wav(buffer: &StemBuffer, path: &Path, bits_per_sample: u16) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer =
        hound::WavWriter::create(path, spec).map_err(|e| BitStemError::Encode(e.to_string()))?;

    let len = buffer.left.len().min(buffer.right.len());
    for i in 0..len {
        let l = buffer.left[i].clamp(-1.0, 1.0);
        let r = buffer.right[i].clamp(-1.0, 1.0);
        if bits_per_sample == 16 {
            writer
                .write_sample((l * i16::MAX as f32) as i16)
                .map_err(|e| BitStemError::Encode(e.to_string()))?;
            writer
                .write_sample((r * i16::MAX as f32) as i16)
                .map_err(|e| BitStemError::Encode(e.to_string()))?;
        } else {
            let max24 = ((1i32 << 23) - 1) as f32;
            writer
                .write_sample((l * max24) as i32)
                .map_err(|e| BitStemError::Encode(e.to_string()))?;
            writer
                .write_sample((r * max24) as i32)
                .map_err(|e| BitStemError::Encode(e.to_string()))?;
        }
    }
    writer
        .finalize()
        .map_err(|e| BitStemError::Encode(e.to_string()))?;
    Ok(())
}

fn write_flac(buffer: &StemBuffer, path: &Path) -> Result<()> {
    let len = buffer.left.len().min(buffer.right.len());
    let mut interleaved = Vec::with_capacity(len * 2);
    for i in 0..len {
        interleaved.push((buffer.left[i].clamp(-1.0, 1.0) * i16::MAX as f32) as i32);
        interleaved.push((buffer.right[i].clamp(-1.0, 1.0) * i16::MAX as f32) as i32);
    }

    let cfg = config::Encoder::default()
        .into_verified()
        .map_err(|(_, e)| BitStemError::Encode(format!("{e:?}")))?;
    let source = MemSource::from_samples(&interleaved, 2, 16, SAMPLE_RATE as usize);
    let flac_stream = flacenc::encode_with_fixed_block_size(&cfg, source, cfg.block_size)
        .map_err(|e| BitStemError::Encode(format!("{e:?}")))?;

    let mut sink = ByteSink::new();
    flac_stream
        .write(&mut sink)
        .map_err(|e| BitStemError::Encode(format!("{e:?}")))?;
    std::fs::write(path, sink.as_slice())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waveform_peaks_normalizes_to_unit_range() {
        let buf = StemBuffer {
            left: vec![0.0, 0.25, -0.5, 0.1, 0.0, 0.2, 0.4, 0.0],
            right: vec![0.0, 0.25, -0.5, 0.1, 0.0, 0.2, 0.4, 0.0],
        };
        let peaks = waveform_peaks(&buf, 4);
        assert_eq!(peaks.len(), 4);
        assert!((peaks[1] - 1.0).abs() < 1e-6);
        assert!((peaks[3] - 0.8).abs() < 1e-6);
    }
}
