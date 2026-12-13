//! Reading and decoding the files of sounds, and keeping them for the next play.
//!
//! A file is read through the [`AssetReader`] of the world, against its [`AssetRoot`], as
//! every other asset. A sound that is played at once is decoded whole when its source
//! appears, so that playing it later costs nothing; a streamed sound keeps the bytes of its
//! file and is decoded while it plays.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::sync::Arc;

use rodio::{Decoder, Source};
use vibe_assets::{AssetReader, AssetRoot};

use crate::components::AudioSource;
use crate::voice::{Decoded, Samples};

/// Where the files of sounds come from: the reader and the root of the world, or the disk
/// and the working directory when the world has none.
#[derive(Clone, Copy, Default)]
pub(crate) struct Files<'a> {
    pub reader: Option<&'a AssetReader>,
    pub root: Option<&'a AssetRoot>,
}

impl Files<'_> {
    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let file = match self.root {
            Some(root) => root.file_of(name),
            None => AssetRoot::default().file_of(name),
        };
        let bytes = match self.reader {
            Some(reader) => reader.read(&file),
            None => std::fs::read(&file),
        };
        bytes.map_err(|err| format!("the file {file} cannot be read: {err}"))
    }
}

/// The bytes of a file, which a decoder reads as a file.
type Bytes = Cursor<Arc<[u8]>>;

/// The sounds that were read, by the name of their file, and the names that failed.
#[derive(Default)]
pub(crate) struct Sounds {
    decoded: HashMap<String, Arc<Decoded>>,
    files: HashMap<String, Arc<[u8]>>,
    failed: HashSet<String>,
}

impl Sounds {
    /// Reads, and for a sound that is not streamed decodes, the file of a source. A file that
    /// fails is reported once and not read again.
    pub(crate) fn load(&mut self, source: &AudioSource, files: Files) {
        let name = source.sound.as_str();
        if self.failed.contains(name) {
            return;
        }
        let loaded = if source.streamed {
            self.bytes(name, files).map(drop)
        } else {
            self.decoded(name, files).map(drop)
        };
        if let Err(problem) = loaded {
            log::warn!("The sound \"{name}\" cannot be played: {problem}");
            self.failed.insert(name.to_owned());
        }
    }

    /// The samples of a source, from its beginning, or `None` when its file fails.
    pub(crate) fn samples(
        &mut self,
        source: &AudioSource,
        files: Files,
    ) -> Option<Box<dyn Source + Send>> {
        self.load(source, files);
        let name = source.sound.as_str();
        if self.failed.contains(name) {
            return None;
        }
        if !source.streamed {
            let decoded = self.decoded.get(name)?.clone();
            return Some(Box::new(Samples::new(decoded, source.looped)));
        }
        let bytes = Cursor::new(self.files.get(name)?.clone());
        match stream(bytes, source.looped) {
            Ok(samples) => Some(samples),
            Err(problem) => {
                log::warn!("The sound \"{name}\" cannot be played: {problem}");
                self.failed.insert(name.to_owned());
                None
            }
        }
    }

    fn bytes(&mut self, name: &str, files: Files) -> Result<&Arc<[u8]>, String> {
        match self.files.entry(name.to_owned()) {
            Entry::Occupied(known) => Ok(known.into_mut()),
            Entry::Vacant(new) => {
                let bytes: Arc<[u8]> = files.read(name)?.into();
                // A file that no decoder knows fails now, and not when it is played.
                stream(Cursor::new(bytes.clone()), false)?;
                Ok(new.insert(bytes))
            }
        }
    }

    fn decoded(&mut self, name: &str, files: Files) -> Result<&Arc<Decoded>, String> {
        match self.decoded.entry(name.to_owned()) {
            Entry::Occupied(known) => Ok(known.into_mut()),
            Entry::Vacant(new) => Ok(new.insert(Arc::new(decode(files.read(name)?)?))),
        }
    }
}

/// A decoder of the bytes of a file, played once or in a loop.
fn stream(bytes: Bytes, looped: bool) -> Result<Box<dyn Source + Send>, String> {
    if looped {
        let decoder = Decoder::new_looped(bytes).map_err(|err| not_a_sound(&err))?;
        return Ok(Box::new(decoder));
    }
    let decoder = Decoder::new(bytes).map_err(|err| not_a_sound(&err))?;
    Ok(Box::new(decoder))
}

/// Decodes the whole of a WAV or Ogg Vorbis file. The format is told by the content.
pub(crate) fn decode(bytes: Vec<u8>) -> Result<Decoded, String> {
    let decoder = Decoder::new(Cursor::new(bytes)).map_err(|err| not_a_sound(&err))?;
    let channels = decoder.channels();
    let rate = decoder.sample_rate();
    let samples: Vec<f32> = decoder.collect();
    if samples.is_empty() {
        return Err("the file has no samples".to_owned());
    }
    Ok(Decoded {
        samples,
        channels,
        rate,
    })
}

fn not_a_sound(err: &dyn std::fmt::Display) -> String {
    format!("it is not a WAV or Ogg Vorbis file that can be read ({err})")
}
