//! Real-time lock-free stereo stem playback using `cpal`.
//!
//! Runs the platform audio stream on a dedicated worker thread so the player
//! handle itself is `Send + Sync` across all platforms (desktop and mobile).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use crate::separator::{SeparatedStems, SAMPLE_RATE};

#[derive(Debug, Clone)]
pub struct PlayerSnapshot {
    pub playing: bool,
    pub position: f32,
}

#[cfg(feature = "audio-playback")]
enum PlayerCmd {
    EnsureStream,
}

/// Real-time 4-stem mixer player with linear resampling from 44.1 kHz to the
/// host device's output sample rate.
pub struct StemPlayer {
    playing: Arc<AtomicBool>,
    sample_pos_bits: Arc<AtomicU64>,
    gains: Arc<[AtomicU32; 4]>,
    stems: Arc<RwLock<Option<Arc<SeparatedStems>>>>,
    #[cfg(feature = "audio-playback")]
    cmd_tx: std::sync::mpsc::Sender<PlayerCmd>,
}

impl Default for StemPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl StemPlayer {
    pub fn new() -> Self {
        let playing = Arc::new(AtomicBool::new(false));
        let sample_pos_bits = Arc::new(AtomicU64::new(0.0f64.to_bits()));
        let gains = Arc::new([
            AtomicU32::new(1.0f32.to_bits()),
            AtomicU32::new(1.0f32.to_bits()),
            AtomicU32::new(1.0f32.to_bits()),
            AtomicU32::new(1.0f32.to_bits()),
        ]);
        let stems: Arc<RwLock<Option<Arc<SeparatedStems>>>> = Arc::new(RwLock::new(None));

        #[cfg(feature = "audio-playback")]
        let cmd_tx = {
            let (tx, rx) = std::sync::mpsc::channel::<PlayerCmd>();
            let p_playing = Arc::clone(&playing);
            let p_pos = Arc::clone(&sample_pos_bits);
            let p_gains = Arc::clone(&gains);
            let p_stems = Arc::clone(&stems);
            std::thread::Builder::new()
                .name("bitstem-audio".into())
                .spawn(move || {
                    audio_thread_main(rx, p_playing, p_pos, p_gains, p_stems);
                })
                .ok();
            tx
        };

        Self {
            playing,
            sample_pos_bits,
            gains,
            stems,
            #[cfg(feature = "audio-playback")]
            cmd_tx,
        }
    }

    pub fn load(&self, new_stems: Arc<SeparatedStems>) {
        if let Ok(mut guard) = self.stems.write() {
            *guard = Some(new_stems);
        }
        self.sample_pos_bits
            .store(0.0f64.to_bits(), Ordering::Relaxed);
        #[cfg(feature = "audio-playback")]
        let _ = self.cmd_tx.send(PlayerCmd::EnsureStream);
    }

    pub fn set_playing(&self, play: bool) {
        #[cfg(feature = "audio-playback")]
        if play {
            let _ = self.cmd_tx.send(PlayerCmd::EnsureStream);
        }
        self.playing.store(play, Ordering::Relaxed);
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    pub fn seek(&self, fraction: f32) {
        let frac = fraction.clamp(0.0, 1.0) as f64;
        let len = self
            .stems
            .read()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.drums.len()))
            .unwrap_or(0);
        if len > 0 {
            let target = frac * (len as f64);
            self.sample_pos_bits
                .store(target.to_bits(), Ordering::Relaxed);
        }
    }

    /// Sets effective linear gains in model order `[drums, bass, other, vocals]`.
    pub fn set_gains(&self, values: [f32; 4]) {
        for (slot, &val) in self.gains.iter().zip(values.iter()) {
            slot.store(val.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
        }
    }

    pub fn position(&self) -> f32 {
        let len = self
            .stems
            .read()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.drums.len()))
            .unwrap_or(0);
        if len == 0 {
            return 0.0;
        }
        let pos = f64::from_bits(self.sample_pos_bits.load(Ordering::Relaxed));
        (pos / (len as f64)).clamp(0.0, 1.0) as f32
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        PlayerSnapshot {
            playing: self.is_playing(),
            position: self.position(),
        }
    }
}

#[cfg(feature = "audio-playback")]
fn audio_thread_main(
    rx: std::sync::mpsc::Receiver<PlayerCmd>,
    playing: Arc<AtomicBool>,
    sample_pos_bits: Arc<AtomicU64>,
    gains: Arc<[AtomicU32; 4]>,
    stems: Arc<RwLock<Option<Arc<SeparatedStems>>>>,
) {
    let mut _stream: Option<cpal::Stream> = None;

    while let Ok(cmd) = rx.recv() {
        match cmd {
            PlayerCmd::EnsureStream => {
                if _stream.is_some() {
                    continue;
                }
                match open_output_stream(
                    Arc::clone(&playing),
                    Arc::clone(&sample_pos_bits),
                    Arc::clone(&gains),
                    Arc::clone(&stems),
                ) {
                    Ok(stream) => {
                        _stream = Some(stream);
                    }
                    Err(err) => {
                        log::warn!("Audio output unavailable: {err}");
                    }
                }
            }
        }
    }
}

#[cfg(feature = "audio-playback")]
fn open_output_stream(
    playing: Arc<AtomicBool>,
    sample_pos_bits: Arc<AtomicU64>,
    gains: Arc<[AtomicU32; 4]>,
    stems: Arc<RwLock<Option<Arc<SeparatedStems>>>>,
) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No default audio output device".to_string())?;
    let supported = device
        .default_output_config()
        .map_err(|e| format!("Failed to get default output config: {e}"))?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let channels = config.channels as usize;
    let out_rate = config.sample_rate.0 as f64;
    let step = (SAMPLE_RATE as f64) / out_rate.max(1.0);

    let err_fn = |err| {
        log::warn!("Audio stream error: {err}");
    };

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                fill_buffer(
                    data,
                    channels,
                    step,
                    &playing,
                    &sample_pos_bits,
                    &gains,
                    &stems,
                );
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            &config,
            move |data: &mut [i16], _| {
                let mut tmp = vec![0.0f32; data.len()];
                fill_buffer(
                    &mut tmp,
                    channels,
                    step,
                    &playing,
                    &sample_pos_bits,
                    &gains,
                    &stems,
                );
                for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                    *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                }
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_output_stream(
            &config,
            move |data: &mut [u16], _| {
                let mut tmp = vec![0.0f32; data.len()];
                fill_buffer(
                    &mut tmp,
                    channels,
                    step,
                    &playing,
                    &sample_pos_bits,
                    &gains,
                    &stems,
                );
                for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                    let norm = (src.clamp(-1.0, 1.0) + 1.0) * 0.5;
                    *dst = (norm * u16::MAX as f32) as u16;
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("Unsupported sample format: {other:?}")),
    }
    .map_err(|e| format!("Failed to build output stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("Failed to start output stream: {e}"))?;
    Ok(stream)
}

#[cfg(feature = "audio-playback")]
fn fill_buffer(
    output: &mut [f32],
    channels: usize,
    step: f64,
    playing: &AtomicBool,
    sample_pos_bits: &AtomicU64,
    gains: &[AtomicU32; 4],
    stems: &RwLock<Option<Arc<SeparatedStems>>>,
) {
    output.fill(0.0);
    if !playing.load(Ordering::Relaxed) || channels == 0 {
        return;
    }

    let Ok(guard) = stems.try_read() else {
        return;
    };
    let Some(active) = guard.as_ref() else {
        return;
    };
    let len = active.drums.len();
    if len == 0 {
        return;
    }

    let g_drums = f32::from_bits(gains[0].load(Ordering::Relaxed));
    let g_bass = f32::from_bits(gains[1].load(Ordering::Relaxed));
    let g_other = f32::from_bits(gains[2].load(Ordering::Relaxed));
    let g_vocals = f32::from_bits(gains[3].load(Ordering::Relaxed));

    let mut pos = f64::from_bits(sample_pos_bits.load(Ordering::Relaxed));
    let last_idx = len - 1;

    for frame in output.chunks_exact_mut(channels) {
        if pos >= len as f64 {
            playing.store(false, Ordering::Relaxed);
            pos = 0.0;
            break;
        }
        let i0 = (pos as usize).min(last_idx);
        let i1 = (i0 + 1).min(last_idx);
        let frac = (pos - i0 as f64) as f32;
        let inv = 1.0 - frac;

        let mix = |l_arr: &[f32], r_arr: &[f32]| -> (f32, f32) {
            (
                l_arr[i0] * inv + l_arr[i1] * frac,
                r_arr[i0] * inv + r_arr[i1] * frac,
            )
        };
        let (dl, dr) = mix(&active.drums.left, &active.drums.right);
        let (bl, br) = mix(&active.bass.left, &active.bass.right);
        let (ol, or) = mix(&active.other.left, &active.other.right);
        let (vl, vr) = mix(&active.vocals.left, &active.vocals.right);

        let l = (dl * g_drums + bl * g_bass + ol * g_other + vl * g_vocals).clamp(-1.0, 1.0);
        let r = (dr * g_drums + br * g_bass + or * g_other + vr * g_vocals).clamp(-1.0, 1.0);

        frame[0] = l;
        if channels >= 2 {
            frame[1] = r;
            for extra in &mut frame[2..] {
                *extra = 0.5 * (l + r);
            }
        }
        pos += step;
    }

    sample_pos_bits.store(pos.to_bits(), Ordering::Relaxed);
}
