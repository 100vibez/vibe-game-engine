//! What reads the bytes of an asset.

use std::fmt;
use std::io;
use std::path::Path;
use std::sync::Arc;

type Read = dyn Fn(&Path) -> io::Result<Vec<u8>> + Send + Sync;

/// Reads the bytes of the file of an asset (REQ-ASSET-004).
///
/// The default reads a file from the disk. A game or a test can give another one, for
/// example one that reads from memory or that counts what is read. Copies share one reader.
///
/// ```
/// use std::io;
/// use std::path::Path;
/// use vibe_assets::AssetReader;
///
/// let reader = AssetReader::new(|file: &Path| match file.to_str() {
///     Some("words/hello.txt") => Ok(b"hello".to_vec()),
///     _ => Err(io::ErrorKind::NotFound.into()),
/// });
/// assert_eq!(reader.read("words/hello.txt").expect("a known file"), b"hello");
/// assert!(reader.read("words/other.txt").is_err());
/// ```
#[derive(Clone)]
pub struct AssetReader {
    read: Arc<Read>,
}
vibe_core::resource!(AssetReader);

impl AssetReader {
    /// A reader that gets the bytes of a file from `read`.
    ///
    /// For a file that does not exist, `read` returns an error of the kind
    /// [`io::ErrorKind::NotFound`]. The engine asks for files that may not be there, such as
    /// the import settings beside an asset, and takes every other kind as a failure.
    pub fn new(read: impl Fn(&Path) -> io::Result<Vec<u8>> + Send + Sync + 'static) -> Self {
        Self {
            read: Arc::new(read),
        }
    }

    /// Reads all bytes of a file.
    ///
    /// # Errors
    ///
    /// Returns the error of the reader, for example that the file does not exist.
    pub fn read(&self, file: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        (self.read)(file.as_ref())
    }
}

impl Default for AssetReader {
    /// A reader that reads files from the disk.
    fn default() -> Self {
        Self::new(|file| std::fs::read(file))
    }
}

impl fmt::Debug for AssetReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssetReader").finish_non_exhaustive()
    }
}
