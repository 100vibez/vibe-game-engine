//! Tells whether a file is still the one that a picture was made from.

use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The time and the length of a file. Another time means another version, also an older one:
/// a copy can bring its old time along.
///
/// Read it before the file. If the file changes while it is read, its picture then belongs to
/// a version that is gone, and is made again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SourceVersion {
    pub(super) modified: SystemTime,
    length: u64,
}

impl SourceVersion {
    /// Bytes of [`Self::to_bytes`].
    pub(super) const BYTES: usize = 24;

    /// The version of the file at `path` now.
    pub(super) fn of(path: &Path) -> io::Result<Self> {
        let metadata = fs::metadata(path)?;
        Ok(Self {
            modified: metadata.modified()?,
            length: metadata.len(),
        })
    }

    /// The version as it is written in front of a kept picture: the nanoseconds since 1970
    /// and the length.
    pub(super) fn to_bytes(self) -> [u8; Self::BYTES] {
        let nanoseconds = match self.modified.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_nanos() as i128,
            Err(before) => -(before.duration().as_nanos() as i128),
        };
        let mut bytes = [0; Self::BYTES];
        bytes[..16].copy_from_slice(&nanoseconds.to_le_bytes());
        bytes[16..].copy_from_slice(&self.length.to_le_bytes());
        bytes
    }
}
