use thiserror::Error;

/// Unified error type returned by `bitstem_core` operations.
#[derive(Debug, Error)]
pub enum BitStemError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Model not found or not verified: {0}")]
    ModelUnavailable(String),

    #[error("Model verification failed: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    #[error("Model size mismatch: expected {expected} bytes, got {actual} bytes")]
    SizeMismatch { expected: u64, actual: u64 },

    #[error("ONNX inference error: {0}")]
    Inference(String),

    #[error("Audio decode error: {0}")]
    Decode(String),

    #[error("Audio resample error: {0}")]
    Resample(String),

    #[error("Audio encode error: {0}")]
    Encode(String),

    #[error("Network error: {0}")]
    Network(String),

    #[error("YouTube resolution failed: {0}")]
    YouTube(String),

    #[error("Operation cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, BitStemError>;
