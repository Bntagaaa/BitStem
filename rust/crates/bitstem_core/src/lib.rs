//! `bitstem_core`: Native Rust engine for BitStem.
//!
//! Components:
//! - [`model`]: SCNet ONNX model manager with BitChord cache auto-detection & SHA-256 verification.
//! - [`fft`]: Radix-2 4096-point FFT/IFFT ported from BitChord `KaraokeFft.kt`.
//! - [`separator`]: SCNet 4-stem separator & Hann overlap-add resynthesis (`StemCut.kt`).
//! - [`mixer`]: 2-stem / 4-stem real-time mixer state and custom mix renderer.
//! - [`audio_io`]: Pure-Rust decoding (`symphonia`), resampling (`rubato`), waveforms, and WAV/FLAC export.
//! - [`innertube`]: YouTube / YT Music URL parser, InnerTube search, and windowed downloader.
//! - [`queue`]: Sequential multi-track processing queue.

pub mod audio_io;
pub mod error;
pub mod fft;
pub mod innertube;
pub mod mixer;
pub mod model;
pub mod queue;
pub mod separator;

pub use error::{BitStemError, Result};
pub use mixer::{ChannelStrip, StemMixerState, StemMode};
pub use model::{ModelOrigin, ModelStatus};
pub use queue::{JobSource, JobStage, QueueJob, SeparationQueue};
pub use separator::{SeparatedStems, StemBuffer, StemSeparator};

use std::ffi::{CStr, CString};
use std::os::raw::c_char;

/// Returns the core library version string (C-ABI safe for Dart FFI).
#[no_mangle]
pub extern "C" fn bitstem_version() -> *const c_char {
    c"0.1.0".as_ptr()
}

/// Returns JSON describing current SCNet model status. Caller must free with [`bitstem_free_string`].
#[no_mangle]
pub extern "C" fn bitstem_model_status_json() -> *mut c_char {
    let status = model::inspect_model();
    let json = serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string());
    CString::new(json)
        .unwrap_or_else(|_| CString::new("{}").unwrap())
        .into_raw()
}

/// Extracts a YouTube video ID from a URL or raw ID. Returns null if invalid.
/// Caller must free non-null pointers with [`bitstem_free_string`].
///
/// # Safety
/// `input` must be a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn bitstem_extract_youtube_id(input: *const c_char) -> *mut c_char {
    if input.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(text) = CStr::from_ptr(input).to_str() else {
        return std::ptr::null_mut();
    };
    match innertube::extract_video_id(text) {
        Some(id) => CString::new(id)
            .map(CString::into_raw)
            .unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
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
