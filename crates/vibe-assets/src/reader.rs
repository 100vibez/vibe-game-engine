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
    /// Whether the reader reads a pack, whose models are in the form of the engine.
    pack: bool,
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
            pack: false,
        }
    }

    /// A reader of a pack, which gives every model in the form of the engine (REQ-ASSET-018).
    pub(crate) fn of_pack(
        read: impl Fn(&Path) -> io::Result<Vec<u8>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            read: Arc::new(read),
            pack: true,
        }
    }

    /// Whether the reader reads a pack ([`AssetReader::of_pack_files`],
    /// [`AssetReader::of_pack_bytes`]). Its models are in the form of the engine, which the build
    /// step wrote, and are read without the reader of their source format (REQ-ASSET-018).
    #[must_use]
    pub fn reads_a_pack(&self) -> bool {
        self.pack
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
    /// A reader that reads files from the disk. The error for a file that is not there names it:
    /// a name with an identity does not show which file was looked for.
    fn default() -> Self {
        Self::new(|file| std::fs::read(file).map_err(|error| naming(file, error)))
    }
}

/// The error for a file that is missing, with its name.
fn naming(file: &Path, error: io::Error) -> io::Error {
    if error.kind() != io::ErrorKind::NotFound {
        return error;
    }
    let reason = format!("the file '{}' is missing", file.display());
    io::Error::new(io::ErrorKind::NotFound, reason)
}

impl fmt::Debug for AssetReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssetReader")
            .field("pack", &self.pack)
            .finish_non_exhaustive()
    }
}
