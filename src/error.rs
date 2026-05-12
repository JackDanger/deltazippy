use thiserror::Error;

/// All errors produced by deltazippy.
///
/// Currently deltazippy is infallible (encode/decode always succeed),
/// but this type is reserved for future validation errors.
#[derive(Error, Debug)]
pub enum DeltazippyError {
    /// The distance parameter was out of the valid range (1–256).
    #[error("invalid distance {0}: must be in 1..=256")]
    InvalidDistance(usize),
}

/// Convenience alias used throughout deltazippy.
pub type DeltazippyResult<T> = Result<T, DeltazippyError>;
