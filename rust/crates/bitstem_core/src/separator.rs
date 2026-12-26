//! SCNet 4-stem ONNX separator and Hann overlap-add resynthesis.
//!
//! Direct port of BitChord's `StemSeparator.kt` and `StemCut.kt`.

use std::path::Path;

use crate::error::{BitStemError, Result};
use crate::fft::{periodic_hann_window, transform, FFT_SIZE};

pub const SAMPLE_RATE: u32 = 44_100;
pub const SEGMENT_SAMPLES: usize = 343_980;
pub const HOP_SIZE: usize = 1024;
pub const BINS: usize = FFT_SIZE / 2 + 1;
pub const CHANNELS: usize = 2;
pub const PADDED_SAMPLES: usize = 345_088;
pub const FRAMES: usize = PADDED_SAMPLES / HOP_SIZE + 1;
pub const OVERLAP_NORM: f32 = 1.5;

pub const STEMS: usize = 4;
pub const DRUMS: usize = 0;
pub const BASS: usize = 1;
pub const OTHER: usize = 2;
pub const VOCALS: usize = 3;

/// Planar stereo audio buffer at `SAMPLE_RATE` (44,100 Hz).
#[derive(Debug, Clone)]
pub struct StemBuffer {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl StemBuffer {
    pub fn zeros(len: usize) -> Self {
        Self {
            left: vec![0.0; len],
            right: vec![0.0; len],
        }
    }

    pub fn len(&self) -> usize {
        self.left.len()
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }
}

/// Complete 4-stem separation output matching SCNet's stem order.
#[derive(Debug, Clone)]
pub struct SeparatedStems {
    pub sample_rate: u32,
    pub drums: StemBuffer,
    pub bass: StemBuffer,
    pub other: StemBuffer,
    pub vocals: StemBuffer,
}

impl SeparatedStems {
    /// Returns the combined instrumental stem (`drums + bass + other`).
    pub fn instrumental(&self) -> StemBuffer {
        let len = self.drums.len();
        let mut left = vec![0.0f32; len];
        let mut right = vec![0.0f32; len];
        for i in 0..len {
            left[i] =
                (self.drums.left[i] + self.bass.left[i] + self.other.left[i]).clamp(-1.0, 1.0);
            right[i] =
                (self.drums.right[i] + self.bass.right[i] + self.other.right[i]).clamp(-1.0, 1.0);
        }
        StemBuffer { left, right }
    }
}

/// Quantized per-bin stem power shares (`0..=255`), layout `[stem][channel][bin][frame]`.
#[derive(Debug, Clone)]
pub struct StemShares {
    pub values: Vec<u8>,
    pub frames: usize,
}

impl StemShares {
    #[inline]
    pub fn share(&self, stem: usize, channel: usize, bin: usize, frame: usize) -> f32 {
        let idx = ((stem * CHANNELS + channel) * BINS + bin) * self.frames + frame;
        (self.values[idx] as f32) / 255.0
    }
}

/// Normalized STFT input tensor and its normalization statistics.
pub struct NormalizedSpectrum {
    pub data: Vec<f32>,
    pub mean: f32,
    pub std: f32,
}

/// Computes SCNet's rectangular-window, normalized STFT with reflect padding and
/// global mean/std standardization. Shape is `[1, 4, BINS, FRAMES]`.
pub fn build_scnet_input(left: &[f32], right: &[f32]) -> Result<NormalizedSpectrum> {
    if left.len() != right.len() || left.is_empty() || left.len() > SEGMENT_SAMPLES {
        return Err(BitStemError::InvalidInput(format!(
            "Segment length must be 1..={SEGMENT_SAMPLES} matching stereo channels"
        )));
    }

    let count = 4 * BINS * FRAMES;
    let mut data = vec![0.0f32; count];

    fill_channel_stft(left, 0, &mut data);
    fill_channel_stft(right, 1, &mut data);

    let mut sum = 0.0f64;
    for &v in &data {
        sum += v as f64;
    }
    let mean = (sum / count as f64) as f32;

    let mut sq = 0.0f64;
    for &v in &data {
        let d = (v - mean) as f64;
        sq += d * d;
    }
    let std = (sq / (count - 1) as f64).sqrt() as f32;
    let scale = 1.0f32 / (1e-5f32 + std);

    for v in &mut data {
        *v = (*v - mean) * scale;
    }

    Ok(NormalizedSpectrum { data, mean, std })
}

fn fill_channel_stft(samples: &[f32], channel: usize, into: &mut [f32]) {
    let half = FFT_SIZE / 2;
    let mut padded = vec![0.0f32; PADDED_SAMPLES + FFT_SIZE];

    let at = |i: usize| -> f32 {
        if i < samples.len() {
            samples[i]
        } else {
            0.0
        }
    };

    for i in 0..PADDED_SAMPLES {
        padded[half + i] = at(i);
    }
    for i in 1..=half {
        padded[half - i] = at(i);
        padded[half + PADDED_SAMPLES - 1 + i] = at(PADDED_SAMPLES - 1 - i);
    }

    let mut re = vec![0.0f32; FFT_SIZE];
    let mut im = vec![0.0f32; FFT_SIZE];
    let norm = 1.0f32 / (FFT_SIZE as f32).sqrt();
    let real_base = (2 * channel) * BINS * FRAMES;
    let imag_base = (2 * channel + 1) * BINS * FRAMES;

    for frame in 0..FRAMES {
        let start = frame * HOP_SIZE;
        re.copy_from_slice(&padded[start..start + FFT_SIZE]);
        im.fill(0.0);
        transform(&mut re, &mut im, false);
        for bin in 0..BINS {
            into[real_base + bin * FRAMES + frame] = re[bin] * norm;
            into[imag_base + bin * FRAMES + frame] = im[bin] * norm;
        }
    }
}

/// Converts SCNet's `[1, 16, BINS, FRAMES]` output tensor into per-bin power shares.
pub fn shares_from_output(out: &[f32], mean: f32, std: f32, frames: usize) -> StemShares {
    let mut values = vec![0u8; STEMS * CHANNELS * BINS * frames];
    let mut power = [0.0f32; STEMS];

    for channel in 0..CHANNELS {
        for bin in 0..BINS {
            for frame in 0..frames {
                let mut total = 0.0f32;
                for stem in 0..STEMS {
                    let re_idx = ((stem * 4 + 2 * channel) * BINS + bin) * FRAMES + frame;
                    let im_idx = ((stem * 4 + 2 * channel + 1) * BINS + bin) * FRAMES + frame;
                    let re = out[re_idx] * std + mean;
                    let im = out[im_idx] * std + mean;
                    power[stem] = re * re + im * im;
                    total += power[stem];
                }
                for (stem, &p) in power.iter().enumerate() {
                    let share = if total > 0.0 { p / total } else { 0.25 };
                    let dst = ((stem * CHANNELS + channel) * BINS + bin) * frames + frame;
                    values[dst] = (share * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    StemShares { values, frames }
}

/// Applies Hann overlap-add resynthesis using per-bin stem masks.
///
/// Matches BitChord's `StemCut.kt` windowing (`OVERLAP = 1.5`) so applying uniform
/// gain `1.0` across all stems reconstructs the input signal accurately.
pub fn apply_stem_mask(
    left: &[f32],
    right: &[f32],
    shares: &StemShares,
    levels: [f32; STEMS],
) -> StemBuffer {
    let len = left.len().min(right.len());
    let window = periodic_hann_window();
    let pad = FFT_SIZE / 2;
    let total_padded = len + FFT_SIZE;
    let num_frames = (len.saturating_sub(1)) / HOP_SIZE + 1;

    let mut out_left = vec![0.0f32; total_padded];
    let mut out_right = vec![0.0f32; total_padded];
    let mut re = vec![0.0f32; FFT_SIZE];
    let mut im = vec![0.0f32; FFT_SIZE];

    for (channel, (src, dst)) in [(left, &mut out_left), (right, &mut out_right)]
        .into_iter()
        .enumerate()
    {
        for frame in 0..num_frames {
            let start = frame * HOP_SIZE;
            for t in 0..FFT_SIZE {
                let src_idx = (start + t) as isize - pad as isize;
                let sample = if src_idx >= 0 && (src_idx as usize) < len {
                    src[src_idx as usize]
                } else {
                    0.0
                };
                re[t] = sample * window[t];
                im[t] = 0.0;
            }

            transform(&mut re, &mut im, false);

            let share_frame = frame.min(shares.frames.saturating_sub(1));
            for bin in 0..BINS {
                let mut kept = 0.0f32;
                let mut total = 0.0f32;
                for (stem, &lvl) in levels.iter().enumerate() {
                    let s = shares.share(stem, channel, bin, share_frame);
                    kept += lvl * s;
                    total += s;
                }
                let gain = if total > 0.0 { kept / total } else { 1.0 };
                re[bin] *= gain;
                im[bin] *= gain;
            }
            for bin in 1..(FFT_SIZE / 2) {
                re[FFT_SIZE - bin] = re[bin];
                im[FFT_SIZE - bin] = -im[bin];
            }

            transform(&mut re, &mut im, true);

            for t in 0..FFT_SIZE {
                dst[start + t] += re[t] * window[t] / OVERLAP_NORM;
            }
        }
    }

    StemBuffer {
        left: out_left[pad..pad + len].to_vec(),
        right: out_right[pad..pad + len].to_vec(),
    }
}

/// SCNet ONNX runtime wrapper.
pub struct StemSeparator {
    #[cfg(feature = "onnx")]
    session: ort::session::Session,
    #[cfg(not(feature = "onnx"))]
    _model_path: String,
}

impl StemSeparator {
    /// Loads `stems_scnet_q8.onnx` from disk.
    #[cfg(feature = "onnx")]
    pub fn load(model_path: &Path, threads: usize) -> Result<Self> {
        let session = ort::session::Session::builder()
            .map_err(|e| BitStemError::Inference(e.to_string()))?
            .with_intra_threads(threads.max(1))
            .map_err(|e| BitStemError::Inference(e.to_string()))?
            .commit_from_file(model_path)
            .map_err(|e| BitStemError::Inference(e.to_string()))?;
        Ok(Self { session })
    }

    #[cfg(not(feature = "onnx"))]
    pub fn load(model_path: &Path, _threads: usize) -> Result<Self> {
        if !model_path.is_file() {
            return Err(BitStemError::ModelUnavailable(
                model_path.to_string_lossy().into_owned(),
            ));
        }
        Ok(Self {
            _model_path: model_path.to_string_lossy().into_owned(),
        })
    }

    /// Separates a full stereo track into 4 stems (`drums`, `bass`, `other`, `vocals`),
    /// processing in `SEGMENT_SAMPLES` (~7.8 s) windows with progress reporting.
    pub fn separate_track<F>(
        &mut self,
        input: &StemBuffer,
        mut on_progress: F,
    ) -> Result<SeparatedStems>
    where
        F: FnMut(f32),
    {
        let total_len = input.left.len().min(input.right.len());
        if total_len == 0 {
            return Err(BitStemError::InvalidInput("Audio buffer is empty".into()));
        }

        let mut drums = StemBuffer::zeros(total_len);
        let mut bass = StemBuffer::zeros(total_len);
        let mut other = StemBuffer::zeros(total_len);
        let mut vocals = StemBuffer::zeros(total_len);

        let mut offset = 0usize;
        while offset < total_len {
            let end = (offset + SEGMENT_SAMPLES).min(total_len);
            let seg_l = &input.left[offset..end];
            let seg_r = &input.right[offset..end];

            let shares = self.separate_segment(seg_l, seg_r)?;
            let seg_drums = apply_stem_mask(seg_l, seg_r, &shares, [1.0, 0.0, 0.0, 0.0]);
            let seg_bass = apply_stem_mask(seg_l, seg_r, &shares, [0.0, 1.0, 0.0, 0.0]);
            let seg_other = apply_stem_mask(seg_l, seg_r, &shares, [0.0, 0.0, 1.0, 0.0]);
            let seg_vocals = apply_stem_mask(seg_l, seg_r, &shares, [0.0, 0.0, 0.0, 1.0]);

            drums.left[offset..end].copy_from_slice(&seg_drums.left);
            drums.right[offset..end].copy_from_slice(&seg_drums.right);
            bass.left[offset..end].copy_from_slice(&seg_bass.left);
            bass.right[offset..end].copy_from_slice(&seg_bass.right);
            other.left[offset..end].copy_from_slice(&seg_other.left);
            other.right[offset..end].copy_from_slice(&seg_other.right);
            vocals.left[offset..end].copy_from_slice(&seg_vocals.left);
            vocals.right[offset..end].copy_from_slice(&seg_vocals.right);

            offset = end;
            on_progress(offset as f32 / total_len as f32);
        }

        Ok(SeparatedStems {
            sample_rate: SAMPLE_RATE,
            drums,
            bass,
            other,
            vocals,
        })
    }

    #[cfg(feature = "onnx")]
    pub fn separate_segment(&mut self, left: &[f32], right: &[f32]) -> Result<StemShares> {
        let spec = build_scnet_input(left, right)?;
        let shape = [1usize, 4, BINS, FRAMES];
        let input_tensor = ort::value::Tensor::from_array((shape, spec.data))
            .map_err(|e| BitStemError::Inference(e.to_string()))?;

        let input_name = self
            .session
            .inputs
            .first()
            .map(|i| i.name.clone())
            .ok_or_else(|| BitStemError::Inference("Model has no input tensor".into()))?;

        let outputs = self
            .session
            .run(ort::inputs![input_name => input_tensor])
            .map_err(|e| BitStemError::Inference(e.to_string()))?;

        let (_out_shape, out_data) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| BitStemError::Inference(e.to_string()))?;

        let frames = (left.len().saturating_sub(1)) / HOP_SIZE + 1;
        Ok(shares_from_output(out_data, spec.mean, spec.std, frames))
    }

    #[cfg(not(feature = "onnx"))]
    pub fn separate_segment(&mut self, _left: &[f32], _right: &[f32]) -> Result<StemShares> {
        Err(BitStemError::Inference(
            "bitstem_core compiled without `onnx` feature".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hann_overlap_add_unity_gain_reconstructs_signal() {
        let len = 16_384;
        let frames = (len - 1) / HOP_SIZE + 1;
        let shares = StemShares {
            values: vec![64u8; STEMS * CHANNELS * BINS * frames],
            frames,
        };

        let left: Vec<f32> = (0..len)
            .map(|i| {
                (2.0 * std::f32::consts::PI * 440.0 * i as f32 / SAMPLE_RATE as f32).sin() * 0.5
            })
            .collect();
        let right = left.clone();

        let out = apply_stem_mask(&left, &right, &shares, [1.0, 1.0, 1.0, 1.0]);

        // Skip edges where reflect/zero padding tapers the Hann window.
        let max_err = (FFT_SIZE..(len - FFT_SIZE))
            .map(|i| (left[i] - out.left[i]).abs())
            .fold(0.0f32, f32::max);

        assert!(
            max_err < 1e-4,
            "overlap-add unity gain error too large: {max_err}"
        );
    }
}
