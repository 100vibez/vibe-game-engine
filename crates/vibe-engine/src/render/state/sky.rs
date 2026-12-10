//! The sky of the scene: its picture, and the maps that are drawn from it.

use vibe_assets::hdr::HdrLoader;
use vibe_assets::{AssetId, AssetReader};
use vibe_renderer::{SkyMaps, SkyPicture, SkySource, Skybox};
use wgpu::{Device, Queue};

/// What the sky shows now.
#[derive(Clone, PartialEq)]
enum Shown {
    Scene(Skybox),
    /// See `DebugSettings::uniform_sky`.
    Uniform(f32),
}

/// Keeps the maps of the sky as the scene describes it.
pub(super) struct SceneSky {
    pub maps: SkyMaps,
    shown: Shown,
    /// The last picture by its handle. `None` if it could not be loaded.
    picture: Option<(AssetId, Option<SkyPicture>)>,
    /// Changes with the sky.
    pub version: u64,
}

impl SceneSky {
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let sky = Skybox::procedural();
        let source = SkySource::BuiltIn {
            intensity: sky.intensity,
        };
        Self {
            maps: SkyMaps::new(device, queue, &source),
            shown: Shown::Scene(sky),
            picture: None,
            version: 0,
        }
    }

    /// Draws the maps again if the sky has changed. `picture` is the handle of the picture
    /// that `sky` names, and `reader` reads its file.
    pub fn update(
        &mut self,
        (device, queue): (&Device, &Queue),
        sky: Option<&Skybox>,
        picture: Option<AssetId>,
        reader: &AssetReader,
        uniform: Option<f32>,
    ) {
        let wanted = match uniform {
            Some(brightness) => Shown::Uniform(brightness),
            None => Shown::Scene(sky.cloned().unwrap_or_default()),
        };
        if wanted == self.shown {
            return;
        }
        let source = match &wanted {
            Shown::Uniform(brightness) => SkySource::Uniform {
                brightness: *brightness,
            },
            Shown::Scene(sky) => {
                let file = picture.zip(sky.picture.as_deref());
                self.load(device, queue, file, reader);
                match &self.picture {
                    Some((_, Some(picture))) => SkySource::Picture {
                        picture,
                        rotation: sky.rotation.to_radians(),
                        intensity: sky.intensity,
                    },
                    _ => SkySource::BuiltIn {
                        intensity: sky.intensity,
                    },
                }
            }
        };
        self.maps.update(device, queue, &source);
        self.shown = wanted;
        self.version += 1;
    }

    /// Loads a picture, if it is another one than before.
    fn load(
        &mut self,
        device: &Device,
        queue: &Queue,
        file: Option<(AssetId, &str)>,
        reader: &AssetReader,
    ) {
        if self.picture.as_ref().map(|(known, _)| *known) == file.map(|(id, _)| id) {
            return;
        }
        self.picture = file.map(|(id, path)| {
            let image = reader.read(path).map_err(|err| err.to_string());
            let image = image.and_then(|bytes| {
                HdrLoader::load_from_bytes(&bytes).map_err(|err| err.to_string())
            });
            let picture = image.and_then(|image| {
                SkyPicture::new(device, queue, image.width, &image.data)
                    .ok_or_else(|| "its size is not supported".to_string())
            });
            if let Err(err) = &picture {
                log::error!("Cannot use the sky picture '{path}': {err}. The built-in sky is used");
            }
            (id, picture.ok())
        });
    }
}
