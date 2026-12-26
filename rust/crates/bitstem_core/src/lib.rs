//! `bitstem_core`: Native Rust engine for BitStem.
//!
//! Components:
//! - [`model`]: SCNet ONNX model manager with BitChord cache auto-detection & SHA-256 verification.
//! - [`fft`]: Radix-2 4096-point FFT/IFFT ported from BitChord `KaraokeFft.kt`.
//! - [`separator`]: SCNet 4-stem separator & Hann overlap-add resynthesis (`StemCut.kt`).
//! - [`mixer`]: 2-stem / 4-stem real-time mixer state and custom mix renderer.
//! - [`player`]: Lock-free `cpal` real-time stem playback engine.
//! - [`audio_io`]: Audio decoding (`symphonia` + `ffmpeg` fallback), resampling (`rubato`), waveforms, and WAV/FLAC export.
//! - [`innertube`]: YouTube / YT Music URL parser, InnerTube search, and windowed downloader.
//! - [`queue`]: Sequential multi-track processing queue.

pub mod audio_io;
pub mod error;
pub mod fft;
pub mod innertube;
pub mod mixer;
pub mod model;
pub mod player;
pub mod queue;
pub mod separator;

pub use error::{BitStemError, Result};
pub use mixer::{ChannelStrip, StemMixerState, StemMode};
pub use model::{ModelOrigin, ModelStatus};
pub use player::{PlayerSnapshot, StemPlayer};
pub use queue::{JobSource, JobStage, QueueJob, SeparationQueue};
pub use separator::{SeparatedStems, StemBuffer, StemSeparator};

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use audio_io::{decode_to_stereo_44k, export_stem, waveform_peaks, ExportFormat};

struct JobRuntimeState {
    stage: &'static str,
    progress: f32,
    error: Option<String>,
    title: String,
    duration_secs: f32,
    waveform: Vec<f32>,
    stems: Option<Arc<SeparatedStems>>,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct ModelDownloadState {
    downloading: bool,
    downloaded: u64,
    total: u64,
    error: Option<String>,
}

struct Engine {
    runtime: tokio::runtime::Runtime,
    jobs: Mutex<HashMap<String, JobRuntimeState>>,
    player: StemPlayer,
    model_download: Mutex<ModelDownloadState>,
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .expect("failed to build bitstem Tokio runtime");
        Engine {
            runtime,
            jobs: Mutex::new(HashMap::new()),
            player: StemPlayer::new(),
            model_download: Mutex::new(ModelDownloadState::default()),
        }
    })
}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new("{}").unwrap())
        .into_raw()
}

unsafe fn read_c_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok()
}

fn sanitize_filename(name: &str) -> String {
    let base = name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "bitstem".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

/// Returns the core library version string (C-ABI safe for Dart FFI).
#[no_mangle]
pub extern "C" fn bitstem_version() -> *const c_char {
    c"0.1.0".as_ptr()
}

/// Returns JSON describing current SCNet model status and live download progress.
/// Caller must free with [`bitstem_free_string`].
#[no_mangle]
pub extern "C" fn bitstem_model_status_json() -> *mut c_char {
    let eng = engine();
    if let Ok(dl) = eng.model_download.lock() {
        if dl.downloading {
            let total = dl.total.max(model::MODEL_EXPECTED_SIZE);
            let progress = (dl.downloaded as f64 / total as f64).clamp(0.0, 1.0);
            let json = serde_json::json!({
                "state": "downloading",
                "downloaded": dl.downloaded,
                "total": total,
                "progress": progress,
            });
            return to_c_string(json.to_string());
        }
    }
    let status = model::inspect_model();
    let json = serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string());
    to_c_string(json)
}

/// Starts downloading the SCNet ONNX model asynchronously on the core runtime.
/// Returns `1` if started or already downloading, `0` if already ready.
#[no_mangle]
pub extern "C" fn bitstem_download_model() -> i32 {
    if matches!(model::inspect_model(), ModelStatus::Ready { .. }) {
        return 0;
    }
    let eng = engine();
    {
        let Ok(mut dl) = eng.model_download.lock() else {
            return -1;
        };
        if dl.downloading {
            return 1;
        }
        dl.downloading = true;
        dl.downloaded = 0;
        dl.total = model::MODEL_EXPECTED_SIZE;
        dl.error = None;
    }

    #[cfg(feature = "network")]
    eng.runtime.spawn(async {
        let res = model::download_model(|done, total| {
            if let Ok(mut dl) = engine().model_download.lock() {
                dl.downloaded = done;
                dl.total = total;
            }
        })
        .await;
        if let Ok(mut dl) = engine().model_download.lock() {
            dl.downloading = false;
            if let Err(err) = res {
                dl.error = Some(err.to_string());
            }
        }
    });

    #[cfg(not(feature = "network"))]
    if let Ok(mut dl) = eng.model_download.lock() {
        dl.downloading = false;
        dl.error = Some("Compiled without network feature".into());
    }

    1
}

/// Extracts a YouTube video ID from a URL or raw ID. Returns null if invalid.
/// Caller must free non-null pointers with [`bitstem_free_string`].
///
/// # Safety
/// `input` must be a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn bitstem_extract_youtube_id(input: *const c_char) -> *mut c_char {
    let Some(text) = read_c_str(input) else {
        return std::ptr::null_mut();
    };
    match innertube::extract_video_id(text) {
        Some(id) => CString::new(id)
            .map(CString::into_raw)
            .unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

/// Searches YouTube Music via InnerTube `WEB_REMIX` and returns a JSON array.
/// Caller must free with [`bitstem_free_string`].
///
/// # Safety
/// `query` must be a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn bitstem_search_youtube_json(query: *const c_char) -> *mut c_char {
    let Some(q) = read_c_str(query) else {
        return to_c_string("[]".to_string());
    };
    #[cfg(feature = "network")]
    {
        let res = engine().runtime.block_on(innertube::search_music(q, 12));
        let json = match res {
            Ok(items) => serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string()),
            Err(err) => {
                log::warn!("YouTube search failed: {err}");
                "[]".to_string()
            }
        };
        to_c_string(json)
    }
    #[cfg(not(feature = "network"))]
    {
        let _ = q;
        to_c_string("[]".to_string())
    }
}

/// Starts a background download/decode/separation job on the core runtime.
///
/// `source_kind` must be `"local_file"` or `"youtube"`.
/// Returns `1` on success, `0` on invalid arguments.
///
/// # Safety
/// All pointer arguments must be valid null-terminated UTF-8 C strings.
#[no_mangle]
pub unsafe extern "C" fn bitstem_start_job(
    job_id: *const c_char,
    title: *const c_char,
    source_kind: *const c_char,
    source_ref: *const c_char,
) -> i32 {
    let (Some(id), Some(title_s), Some(kind), Some(src)) = (
        read_c_str(job_id),
        read_c_str(title),
        read_c_str(source_kind),
        read_c_str(source_ref),
    ) else {
        return 0;
    };

    let id = id.to_string();
    let title_owned = title_s.to_string();
    let kind_owned = kind.to_string();
    let src_owned = src.to_string();
    let cancelled = Arc::new(AtomicBool::new(false));

    if let Ok(mut jobs) = engine().jobs.lock() {
        jobs.insert(
            id.clone(),
            JobRuntimeState {
                stage: "queued",
                progress: 0.0,
                error: None,
                title: title_owned,
                duration_secs: 0.0,
                waveform: Vec::new(),
                stems: None,
                cancelled: Arc::clone(&cancelled),
            },
        );
    }

    engine().runtime.spawn(async move {
        run_job_pipeline(id, kind_owned, src_owned, cancelled).await;
    });
    1
}

async fn run_job_pipeline(
    job_id: String,
    source_kind: String,
    source_ref: String,
    cancelled: Arc<AtomicBool>,
) {
    let update = |id: &str, stage: &'static str, progress: f32| {
        if let Ok(mut jobs) = engine().jobs.lock() {
            if let Some(j) = jobs.get_mut(id) {
                j.stage = stage;
                j.progress = progress.clamp(0.0, 1.0);
            }
        }
    };
    let fail = |id: &str, msg: String| {
        if let Ok(mut jobs) = engine().jobs.lock() {
            if let Some(j) = jobs.get_mut(id) {
                j.stage = "error";
                j.error = Some(msg);
            }
        }
    };

    // 1. Resolve local audio path (download if YouTube).
    let audio_path: PathBuf = if source_kind == "youtube" {
        update(&job_id, "downloading", 0.0);
        let Some(video_id) = innertube::extract_video_id(&source_ref) else {
            fail(&job_id, format!("Invalid YouTube URL/ID: {source_ref}"));
            return;
        };
        #[cfg(feature = "network")]
        {
            let dl_dir = dirs::data_local_dir()
                .or_else(dirs::data_dir)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("bitstem")
                .join("downloads");
            let id_for_cb = job_id.clone();
            match innertube::download_audio_windowed(&video_id, &dl_dir, |done, total| {
                if let Some(tot) = total {
                    if tot > 0 {
                        update(&id_for_cb, "downloading", done as f32 / tot as f32);
                    }
                }
            })
            .await
            {
                Ok(p) => p,
                Err(e) => {
                    fail(&job_id, e.to_string());
                    return;
                }
            }
        }
        #[cfg(not(feature = "network"))]
        {
            let _ = video_id;
            fail(&job_id, "Compiled without network feature".into());
            return;
        }
    } else {
        PathBuf::from(&source_ref)
    };

    if cancelled.load(Ordering::Relaxed) {
        update(&job_id, "cancelled", 0.0);
        return;
    }

    // 2. Decode & compute waveform.
    update(&job_id, "decoding", 0.1);
    let path_for_decode = audio_path.clone();
    let decoded = tokio::task::spawn_blocking(move || decode_to_stereo_44k(&path_for_decode)).await;
    let audio = match decoded {
        Ok(Ok(buf)) => buf,
        Ok(Err(e)) => {
            fail(&job_id, e.to_string());
            return;
        }
        Err(e) => {
            fail(&job_id, format!("Decode task panicked: {e}"));
            return;
        }
    };

    let duration_secs = audio.len() as f32 / separator::SAMPLE_RATE as f32;
    let peaks = waveform_peaks(&audio, 120);
    if let Ok(mut jobs) = engine().jobs.lock() {
        if let Some(j) = jobs.get_mut(&job_id) {
            j.duration_secs = duration_secs;
            j.waveform = peaks;
            j.stage = "separating";
            j.progress = 0.0;
        }
    }

    if cancelled.load(Ordering::Relaxed) {
        update(&job_id, "cancelled", 0.0);
        return;
    }

    // 3. Ensure model & run SCNet separation.
    let model_path = match model::require_model_path() {
        Ok(p) => p,
        Err(e) => {
            fail(&job_id, e.to_string());
            return;
        }
    };

    let id_for_sep = job_id.clone();
    let cancel_for_sep = Arc::clone(&cancelled);
    let sep_res = tokio::task::spawn_blocking(move || {
        let mut sep = StemSeparator::load(&model_path, 4)?;
        sep.separate_track(&audio, |p| {
            if cancel_for_sep.load(Ordering::Relaxed) {
                return;
            }
            if let Ok(mut jobs) = engine().jobs.lock() {
                if let Some(j) = jobs.get_mut(&id_for_sep) {
                    j.progress = p.clamp(0.0, 1.0);
                }
            }
        })
    })
    .await;

    if cancelled.load(Ordering::Relaxed) {
        update(&job_id, "cancelled", 0.0);
        return;
    }

    match sep_res {
        Ok(Ok(stems)) => {
            if let Ok(mut jobs) = engine().jobs.lock() {
                if let Some(j) = jobs.get_mut(&job_id) {
                    j.stems = Some(Arc::new(stems));
                    j.stage = "done";
                    j.progress = 1.0;
                }
            }
        }
        Ok(Err(e)) => fail(&job_id, e.to_string()),
        Err(e) => fail(&job_id, format!("Separation task panicked: {e}")),
    }
}

/// Returns JSON status `{stage, progress, error, duration_secs, waveform}` for a job.
/// Caller must free with [`bitstem_free_string`].
///
/// # Safety
/// `job_id` must be a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn bitstem_job_status_json(job_id: *const c_char) -> *mut c_char {
    let Some(id) = read_c_str(job_id) else {
        return to_c_string("{}".to_string());
    };
    let json = if let Ok(jobs) = engine().jobs.lock() {
        if let Some(j) = jobs.get(id) {
            serde_json::json!({
                "stage": j.stage,
                "progress": j.progress,
                "error": j.error,
                "duration_secs": j.duration_secs,
                "waveform": j.waveform,
            })
            .to_string()
        } else {
            "{}".to_string()
        }
    } else {
        "{}".to_string()
    };
    to_c_string(json)
}

/// Signals cancellation for a running job.
///
/// # Safety
/// `job_id` must be a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn bitstem_cancel_job(job_id: *const c_char) -> i32 {
    let Some(id) = read_c_str(job_id) else {
        return 0;
    };
    if let Ok(mut jobs) = engine().jobs.lock() {
        if let Some(j) = jobs.get_mut(id) {
            j.cancelled.store(true, Ordering::Relaxed);
            if !matches!(j.stage, "done" | "error") {
                j.stage = "cancelled";
            }
            return 1;
        }
    }
    0
}

/// Loads a completed job's separated stems into the real-time player.
///
/// # Safety
/// `job_id` must be a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn bitstem_player_load(job_id: *const c_char) -> i32 {
    let Some(id) = read_c_str(job_id) else {
        return 0;
    };
    let stems = engine()
        .jobs
        .lock()
        .ok()
        .and_then(|jobs| jobs.get(id).and_then(|j| j.stems.clone()));
    if let Some(s) = stems {
        engine().player.load(s);
        1
    } else {
        0
    }
}

/// Starts (`1`) or pauses (`0`) real-time stem playback.
#[no_mangle]
pub extern "C" fn bitstem_player_set_playing(playing: i32) -> i32 {
    engine().player.set_playing(playing != 0);
    1
}

/// Seeks the real-time player to a normalized fraction in `0.0..=1.0`.
#[no_mangle]
pub extern "C" fn bitstem_player_seek(fraction: f32) -> i32 {
    engine().player.seek(fraction);
    1
}

/// Updates live linear gains for `[drums, bass, other, vocals]`.
#[no_mangle]
pub extern "C" fn bitstem_player_set_gains(drums: f32, bass: f32, other: f32, vocals: f32) -> i32 {
    engine().player.set_gains([drums, bass, other, vocals]);
    1
}

/// Returns JSON `{playing, position}` describing real-time player state.
/// Caller must free with [`bitstem_free_string`].
#[no_mangle]
pub extern "C" fn bitstem_player_state_json() -> *mut c_char {
    let snap = engine().player.snapshot();
    let json = serde_json::json!({
        "playing": snap.playing,
        "position": snap.position,
    });
    to_c_string(json.to_string())
}

/// Exports stems or a custom mix for a completed job.
/// Returns JSON `{ok, files, error}`. Caller must free with [`bitstem_free_string`].
///
/// # Safety
/// All pointer arguments must be valid null-terminated UTF-8 C strings.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn bitstem_export_job(
    job_id: *const c_char,
    out_dir: *const c_char,
    format: *const c_char,
    mode: *const c_char,
    target: *const c_char,
    drums: f32,
    bass: f32,
    other: f32,
    vocals: f32,
) -> *mut c_char {
    let (Some(id), Some(dir_s), Some(fmt_s), Some(mode_s), Some(target_s)) = (
        read_c_str(job_id),
        read_c_str(out_dir),
        read_c_str(format),
        read_c_str(mode),
        read_c_str(target),
    ) else {
        return to_c_string(
            serde_json::json!({"ok": false, "files": [], "error": "Invalid arguments"}).to_string(),
        );
    };

    let (title, stems) = match engine().jobs.lock() {
        Ok(jobs) => match jobs.get(id) {
            Some(j) => (j.title.clone(), j.stems.clone()),
            None => (String::new(), None),
        },
        Err(_) => (String::new(), None),
    };
    let Some(stems) = stems else {
        return to_c_string(
            serde_json::json!({"ok": false, "files": [], "error": "Job has no separated stems"})
                .to_string(),
        );
    };

    let (export_fmt, ext) = match fmt_s {
        "wav24" => (ExportFormat::Wav24, "wav"),
        "flac" => (ExportFormat::Flac, "flac"),
        "mp3" => (ExportFormat::Mp3, "mp3"),
        _ => (ExportFormat::Wav16, "wav"),
    };

    let dir = PathBuf::from(dir_s);
    let prefix = sanitize_filename(&title);
    let mut saved: Vec<String> = Vec::new();

    let result: Result<()> = (|| {
        if target_s == "custom_mix" {
            let state = StemMixerState {
                mode: StemMode::FourStem,
                drums: ChannelStrip {
                    volume: drums,
                    muted: false,
                    solo: false,
                },
                bass: ChannelStrip {
                    volume: bass,
                    muted: false,
                    solo: false,
                },
                other: ChannelStrip {
                    volume: other,
                    muted: false,
                    solo: false,
                },
                vocals: ChannelStrip {
                    volume: vocals,
                    muted: false,
                    solo: false,
                },
                instrumental: ChannelStrip::default(),
            };
            let mix = mixer::render_mix(&stems, &state);
            let out_path = dir.join(format!("{prefix}_mix.{ext}"));
            export_stem(&mix, &out_path, export_fmt)?;
            saved.push(out_path.to_string_lossy().into_owned());
        } else if mode_s == "four_stem" {
            for (label, buf) in [
                ("vocals", &stems.vocals),
                ("drums", &stems.drums),
                ("bass", &stems.bass),
                ("other", &stems.other),
            ] {
                let out_path = dir.join(format!("{prefix}_{label}.{ext}"));
                export_stem(buf, &out_path, export_fmt)?;
                saved.push(out_path.to_string_lossy().into_owned());
            }
        } else {
            let inst = stems.instrumental();
            for (label, buf) in [("vocals", &stems.vocals), ("instrumental", &inst)] {
                let out_path = dir.join(format!("{prefix}_{label}.{ext}"));
                export_stem(buf, &out_path, export_fmt)?;
                saved.push(out_path.to_string_lossy().into_owned());
            }
        }
        Ok(())
    })();

    let json = match result {
        Ok(()) => serde_json::json!({"ok": true, "files": saved, "error": null}),
        Err(e) => serde_json::json!({"ok": false, "files": saved, "error": e.to_string()}),
    };
    to_c_string(json.to_string())
}

/// Frees a C string previously returned by `bitstem_*` FFI functions.
///
/// # Safety
/// `ptr` must be null or a pointer previously returned by `CString::into_raw` from this library.
#[no_mangle]
pub unsafe extern "C" fn bitstem_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}
