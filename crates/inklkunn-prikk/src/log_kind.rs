//! What kind of failure a storage error is, as one of the program's own words for a log line (RFC 012 D-7).
//!
//! **The words are `&'static str` and come from the variant, never from the error's text**: prikk's messages can name paths and
//! a repository's file names, so a log line says what happened and never what prikk said.

use crate::storage::{StorageError, Unavailable};

impl Unavailable {
    /// The reason as a log word (`spawn-failed`, `timed-out`, `memory-ceiling`, `busy`, `prerequisite`, `output-exceeded`).
    pub const fn log_kind(&self) -> &'static str {
        match self {
            Unavailable::Spawn(_) => "prikk.spawn-failed",
            Unavailable::TimedOut { .. } => "prikk.timed-out",
            Unavailable::CeilingExceeded { .. } => "prikk.memory-ceiling",
            Unavailable::Busy => "prikk.not-admitted",
            Unavailable::Prerequisite(_) => "prikk.prerequisite-missing",
            Unavailable::OutputExceeded => "prikk.output-exceeded",
        }
    }
}

impl StorageError {
    /// The failure as a log word of the program's own (`prikk.refused`, `prikk.timed-out`, `prikk.format-marker`, ...), chosen by the
    /// variant. Never prikk's message, a verb's argument or a path.
    pub const fn log_kind(&self) -> &'static str {
        match self {
            StorageError::Refused { .. } => "prikk.refused",
            StorageError::InvalidArgument { .. } => "prikk.not-called",
            StorageError::Unavailable { reason, .. } => reason.log_kind(),
            StorageError::TooLarge { .. } => "prikk.too-large",
            StorageError::Damaged { .. } => "prikk.output-damaged",
            StorageError::UnsupportedSchema { .. } => "prikk.unsupported-schema",
            StorageError::UnsupportedVersion { .. } => "prikk.unsupported-version",
            StorageError::UnsupportedFormat { .. } => "prikk.unsupported-format",
            StorageError::FormatMarker { .. } => "prikk.format-marker",
            StorageError::Driver { .. } => "prikk.driver-misuse",
        }
    }
}

#[cfg(test)]
mod tests;
