//! SCNet local ONNX model manager.
//!
//! Matches BitChord's `DesktopKaraokeModels.kt`:
//! - Filename: `stems_scnet_q8.onnx`
//! - Size: `26_844_182` bytes
//! - SHA-256: `2b7ea1b451dc18a4c51d25ffbd4e4b3d4570bd9a1798425ba421f05b29abede5`
//! - Auto-detects BitChord's local desktop cache before downloading on demand.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{BitStemError, Result};

pub const MODEL_FILENAME: &str = "stems_scnet_q8.onnx";
pub const MODEL_URL: &str =
    "https://github.com/kushagrasinghx/BitChord/releases/download/v1.11/model_stems_scnet_q8.onnx";
pub const MODEL_EXPECTED_SIZE: u64 = 26_844_182;
pub const MODEL_EXPECTED_SHA256: &str =
    "2b7ea1b451dc18a4c51d25ffbd4e4b3d4570bd9a1798425ba421f05b29abede5";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelOrigin {
    BitStemCache,
    BitChordCache,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ModelStatus {
    Ready { path: String, origin: ModelOrigin },
    Missing { target_path: String },
}

/// BitStem's own local model directory.
pub fn bitstem_model_dir() -> PathBuf {
    let base = dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("bitstem").join("models").join("scnet-v1")
}

/// BitChord's known desktop cache directory for `stems_scnet_q8.onnx`.
pub fn bitchord_model_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir)
            .map(|p| p.join("bitchord").join("karaoke-models").join("scnet-v1"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| dirs::home_dir().map(|h| h.join(".local").join("share")))
            .map(|p| p.join("bitchord").join("karaoke-models").join("scnet-v1"))
    }
}

/// Checks BitStem's own cache first, then BitChord's existing desktop cache.
pub fn inspect_model() -> ModelStatus {
    let own_file = bitstem_model_dir().join(MODEL_FILENAME);
    if is_valid_model_file(&own_file) {
        return ModelStatus::Ready {
            path: own_file.to_string_lossy().into_owned(),
            origin: ModelOrigin::BitStemCache,
        };
    }

    if let Some(bc_dir) = bitchord_model_dir() {
        let bc_file = bc_dir.join(MODEL_FILENAME);
        if is_valid_model_file(&bc_file) {
            return ModelStatus::Ready {
                path: bc_file.to_string_lossy().into_owned(),
                origin: ModelOrigin::BitChordCache,
            };
        }
    }

    ModelStatus::Missing {
        target_path: own_file.to_string_lossy().into_owned(),
    }
}

/// Quick validation matching expected file size and SHA-256 digest.
pub fn is_valid_model_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() != MODEL_EXPECTED_SIZE {
        return false;
    }
    sha256_file(path)
        .map(|digest| digest.eq_ignore_ascii_case(MODEL_EXPECTED_SHA256))
        .unwrap_or(false)
}

/// Verifies a model file strictly, returning detailed error messages on mismatch.
pub fn verify_model_file(path: &Path) -> Result<()> {
    let meta = std::fs::metadata(path)?;
    if meta.len() != MODEL_EXPECTED_SIZE {
        return Err(BitStemError::SizeMismatch {
            expected: MODEL_EXPECTED_SIZE,
            actual: meta.len(),
        });
    }
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(MODEL_EXPECTED_SHA256) {
        return Err(BitStemError::ChecksumMismatch {
            expected: MODEL_EXPECTED_SHA256.to_string(),
            actual,
        });
    }
    Ok(())
}

/// Computes the lowercase hex SHA-256 digest of a file.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Downloads `stems_scnet_q8.onnx` into BitStem's cache directory with progress reporting.
#[cfg(feature = "network")]
pub async fn download_model<F>(mut on_progress: F) -> Result<PathBuf>
where
    F: FnMut(u64, u64),
{
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    if let ModelStatus::Ready { path, .. } = inspect_model() {
        return Ok(PathBuf::from(path));
    }

    let dir = bitstem_model_dir();
    tokio::fs::create_dir_all(&dir).await?;
    let target = dir.join(MODEL_FILENAME);
    let part = dir.join(format!("{MODEL_FILENAME}.part"));

    let client = reqwest::Client::builder()
        .user_agent("BitStem/0.1.0")
        .build()
        .map_err(|e| BitStemError::Network(e.to_string()))?;

    let resp = client
        .get(MODEL_URL)
        .send()
        .await
        .map_err(|e| BitStemError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(BitStemError::Network(format!(
            "Model download failed with HTTP {}",
            resp.status()
        )));
    }

    let total = resp.content_length().unwrap_or(MODEL_EXPECTED_SIZE);
    let mut file = tokio::fs::File::create(&part).await?;
    let mut downloaded = 0u64;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| BitStemError::Network(e.to_string()))?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;
        on_progress(downloaded, total);
    }
    file.flush().await?;
    drop(file);

    verify_model_file(&part)?;
    tokio::fs::rename(&part, &target).await?;
    Ok(target)
}

/// Ensures the model file is ready and returns its path, or an error if missing.
pub fn require_model_path() -> Result<PathBuf> {
    match inspect_model() {
        ModelStatus::Ready { path, .. } => Ok(PathBuf::from(path)),
        ModelStatus::Missing { target_path } => Err(BitStemError::ModelUnavailable(format!(
            "SCNet model not found at {target_path}. Download it first."
        ))),
    }
}

/// Utility helper for computing SHA-256 of an in-memory buffer.
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    let _ = io::copy(&mut io::Cursor::new(bytes), &mut hasher);
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_constants_match_bitchord() {
        assert_eq!(MODEL_FILENAME, "stems_scnet_q8.onnx");
        assert_eq!(MODEL_EXPECTED_SIZE, 26_844_182);
        assert_eq!(MODEL_EXPECTED_SHA256.len(), 64);
    }

    #[test]
    fn sha256_bytes_works() {
        assert_eq!(
            sha256_bytes(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}
