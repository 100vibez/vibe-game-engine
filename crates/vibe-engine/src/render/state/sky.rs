//! The sky of the scene: its picture, and the maps that are drawn from it.

use std::hash::{DefaultHasher, Hash, Hasher};

use vibe_assets::AssetId;
use vibe_renderer::{Lighting, SkyMaps, SkyPicture, SkySource, Skybox};
use wgpu::{Device, Queue};

use crate::asset_loading::{Found, Stores};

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
    /// Whether the picture that the sky names is not loaded yet.
    waiting: bool,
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
            waiting: false,
            version: 0,
        }
    }

    /// Draws the maps again if the sky has changed. `picture` is the handle of the picture
    /// that `sky` names, and `stores` has its data. A picture that is not loaded yet is
    /// shown from the frame in which it is.
    pub fn update(
        &mut self,
        (device, queue): (&Device, &Queue),
        sky: Option<&Skybox>,
        picture: Option<AssetId>,
        stores: Stores<'_>,
        uniform: Option<f32>,
    ) {
        let wanted = match uniform {
            Some(brightness) => Shown::Uniform(brightness),
            None => Shown::Scene(sky.cloned().unwrap_or_default()),
        };
        let is_here = |id| !matches!(stores.sky(id), Found::Waiting);
        let arrived = self.waiting && picture.is_some_and(is_here);
        if wanted == self.shown && !arrived {
            return;
        }
        let source = match &wanted {
            Shown::Uniform(brightness) => SkySource::Uniform {
                brightness: *brightness,
            },
            Shown::Scene(sky) => {
                let file = picture.zip(sky.picture.as_deref());
                self.load(device, queue, file, stores);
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

    /// Makes the picture of the sky, if it is another one than before.
    fn load(
        &mut self,
        device: &Device,
        queue: &Queue,
        file: Option<(AssetId, &str)>,
        stores: Stores<'_>,
    ) {
        self.waiting = false;
        if self.picture.as_ref().map(|(known, _)| *known) == file.map(|(id, _)| id) {
            return;
        }
        self.picture = file.and_then(|(id, path)| {
            let image = match stores.sky(id) {
                Found::Loaded(image) => image,
                // The store has reported why.
                Found::Failed => return Some((id, None)),
                Found::Waiting => {
                    self.waiting = true;
                    return None;
                }
            };
            let picture = SkyPicture::new(device, queue, image.width, &image.data);
            if picture.is_none() {
                log::error!(
                    "Cannot use the sky picture '{path}': its size is not supported. The \
                     built-in sky is used"
                );
            }
            Some((id, picture))
        });
    }
}

/// A number that is another one when a light or the sky changes.
pub(super) fn light_version(lighting: &Lighting, sky: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    sky.hash(&mut hasher);
    bytemuck::bytes_of(&lighting.uniform).hash(&mut hasher);
    bytemuck::cast_slice::<_, u8>(&lighting.lamps).hash(&mut hasher);
    hasher.finish()
}
