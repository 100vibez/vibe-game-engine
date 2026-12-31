//! The sky of the scene: its picture, and the maps that are drawn from it.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use glam::Vec3;
use vibe_assets::AssetId;
use vibe_renderer::fog::FogSettings;
use vibe_renderer::pass::{PassResources, SceneLight};
use vibe_renderer::{
    AerialPerspective, Lighting, LightingUniform, RenderConfig, SkyMaps, SkyPicture, SkySource,
    SkySun, Skybox,
};
use wgpu::{Device, Queue};

use crate::asset_loading::{Found, Named, Outdated, Stores};
use crate::render::extraction::ExtractedSceneData;

mod two_airs;

/// The light that the sky is drawn with: the sun of the scene, which lights the sky without a
/// picture, and the factor of the exposure of the camera, which every sky is multiplied by.
#[derive(Clone, Copy, PartialEq)]
struct SkyLight {
    /// The direction towards the sun, and the illuminance that it gives.
    pub sun: Option<(Vec3, f32)>,
    pub exposure: f32,
}

/// What the sky shows now.
#[derive(Clone, PartialEq)]
enum Shown {
    Scene(Skybox, SkyLight),
    /// See `DebugSettings::uniform_sky`.
    Uniform(f32, f32),
}

/// Keeps the maps of the sky as the scene describes it.
pub(super) struct SceneSky {
    /// `None` while nothing in the frame shows the sky or is lit by it.
    maps: Option<SkyMaps>,
    shown: Shown,
    /// The last picture by its handle. `None` if it could not be loaded.
    picture: Option<(AssetId, Option<SkyPicture>)>,
    /// Whether the picture that the sky names is not loaded yet.
    waiting: bool,
    /// What the stores answered when the picture was last looked at (`Stores::outdated`).
    seen: Outdated,
    /// Changes with the sky.
    pub version: u64,
    /// Whether the message about the fog of a curve under the air of the sky was given.
    two_airs: two_airs::TwoAirs,
}

impl SceneSky {
    /// Has no maps yet. The first frame that reads the sky draws them, with the sky of its
    /// scene: maps drawn here with another sky would be drawn again in that frame, which
    /// on a software driver takes as long as several frames.
    pub fn new() -> Self {
        let light = SkyLight {
            sun: None,
            exposure: 1.0,
        };
        Self {
            maps: None,
            shown: Shown::Scene(Skybox::procedural(), light),
            picture: None,
            waiting: false,
            seen: Outdated::default(),
            version: 0,
            two_airs: two_airs::TwoAirs::default(),
        }
    }

    /// Lets the maps and the picture go, for a frame that does not read them.
    pub fn forget(&mut self) {
        self.maps = None;
        self.picture = None;
    }

    /// Lets the maps and the picture go when the picture is one of `assets`, which were read
    /// again (REQ-ASSET-029): the next frame draws them from the picture in the store.
    pub fn forget_picture_of(&mut self, assets: &[AssetId]) {
        let shown = self.picture.as_ref().map(|(id, _)| *id);
        if shown.is_some_and(|id| assets.contains(&id)) {
            self.forget();
        }
    }

    /// Lets the maps and the picture go when the picture is no longer what its asset has in
    /// the store: a game took it out, or put other data in its place (REQ-ASSET-030). It
    /// looks only after the store noted such a change.
    fn forget_old_picture(&mut self, stores: Stores<'_>) {
        let seen = std::mem::replace(&mut self.seen, stores.outdated());
        let is_old = |id| stores.is_outdated(Named::Sky(id), seen);
        if self.seen.skies != seen.skies && self.picture.as_ref().is_some_and(|(id, _)| is_old(*id))
        {
            self.forget();
        }
    }

    /// Gives the maps to the passes that read them, and the tables of the air with its sun.
    /// Says once in the log when the fog of a curve lies under the air of that sky.
    pub fn give_to(
        &mut self,
        passes: &mut PassResources,
        fog: &FogSettings,
        config: &RenderConfig,
    ) {
        let sun = self.lit_sun();
        let air = !matches!(config.aerial_perspective, AerialPerspective::None);
        if self
            .two_airs
            .note(fog, air && sun.is_some() && self.maps.is_some())
        {
            log::warn!(
                "The fog follows a curve by distance and the air of the built-in sky is on: \
                 the two lie over each other. Switch `aerial_perspective` off or fit the \
                 curve with that air (REQ-RND-159)."
            );
        }
        let Some(maps) = &self.maps else {
            return;
        };
        passes.air = Some(maps.air(sun));
        passes.set_ibl_bind_group(Arc::clone(maps.light()));
        passes.sky_view = Some(Arc::clone(maps.sky()));
        passes.sky_table = Some(Arc::clone(maps.sky_table()));
        passes.sky_matt = Some(Arc::clone(maps.matt()));
        passes.ibl_prefilter_view = Some(Arc::clone(maps.mirrored()));
        passes.ibl_prefilter_sampler = Some(Arc::clone(maps.sampler()));
    }

    /// Draws the maps again if the sky of `scene` or its light has changed, or if there are
    /// none, and returns the disc of the sun that the background shows. `stores` has the data
    /// of the picture that the sky names; a picture that is not loaded yet is shown from the
    /// frame in which it is.
    pub fn update(
        &mut self,
        gpu: (&Device, &Queue),
        scene: &ExtractedSceneData,
        stores: Stores<'_>,
        uniform: Option<f32>,
    ) -> Option<(Vec3, f32)> {
        let light = SkyLight {
            sun: scene.lighting.sun(),
            exposure: scene.exposure,
        };
        let sky = (scene.skybox.as_ref(), scene.sky_picture);
        self.forget_old_picture(stores);
        self.show(gpu, sky, light, stores, uniform);
        self.lit_sun()
    }

    /// Draws the maps again if the sky or its light has changed. `picture` is the handle of
    /// the picture that `sky` names.
    fn show(
        &mut self,
        (device, queue): (&Device, &Queue),
        (sky, picture): (Option<&Skybox>, Option<AssetId>),
        light: SkyLight,
        stores: Stores<'_>,
        uniform: Option<f32>,
    ) {
        let wanted = match uniform {
            Some(brightness) => Shown::Uniform(brightness, light.exposure),
            None => Shown::Scene(sky.cloned().unwrap_or_default(), light),
        };
        let is_here = |id| !matches!(stores.sky(id), Found::Waiting);
        let arrived = self.waiting && picture.is_some_and(is_here);
        // A changed shader file, when the game reads them from the sources (REQ-RND-074).
        let remade = self
            .maps
            .as_mut()
            .is_some_and(|m| m.follow_shaders(device, queue));
        if wanted == self.shown && !arrived && self.maps.is_some() && !remade {
            return;
        }
        let source = match &wanted {
            Shown::Uniform(brightness, exposure) => SkySource::Uniform {
                brightness: brightness * exposure,
            },
            Shown::Scene(sky, light) => {
                let file = picture.zip(sky.picture.as_deref());
                self.load(device, queue, file, stores);
                let intensity = sky.intensity * light.exposure;
                match &self.picture {
                    Some((_, Some(picture))) => picture_source(picture, sky, intensity),
                    _ => SkySource::BuiltIn {
                        intensity,
                        sun: light.sun.map(|(towards, illuminance)| SkySun {
                            towards,
                            illuminance,
                        }),
                    },
                }
            }
        };
        match &mut self.maps {
            Some(maps) => maps.update(device, queue, &source),
            None => self.maps = Some(SkyMaps::new(device, queue, &source)),
        }
        self.shown = wanted;
        self.version += 1;
    }

    /// The sun of the sky without a picture, with the exposure of the camera and the
    /// intensity of the sky: the disc of the sun that the background shows, and the light of
    /// its air. `None` for a picture, which shows its own sun, for the same light everywhere,
    /// and without a sun.
    fn lit_sun(&self) -> Option<(Vec3, f32)> {
        let Shown::Scene(sky, light) = &self.shown else {
            return None;
        };
        let has_picture = matches!(self.picture, Some((_, Some(_)))) && sky.picture.is_some();
        if has_picture {
            return None;
        }
        let (towards, illuminance) = light.sun?;
        Some((towards, illuminance * light.exposure * sky.intensity))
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

/// The sky of a picture. With an illuminance, the picture is scaled to give it on a horizontal
/// surface and its sun is cut off (REQ-RND-049); without, its values are cd/m².
fn picture_source<'a>(picture: &'a SkyPicture, sky: &Skybox, intensity: f32) -> SkySource<'a> {
    let measured = picture.light();
    let calibrated = sky.illuminance > 0.0 && measured.horizontal > 0.0;
    let (scale, sun_limit) = if calibrated {
        (sky.illuminance / measured.horizontal, measured.sun_limit)
    } else {
        (1.0, 0.0)
    };
    SkySource::Picture {
        picture,
        rotation: sky.rotation.to_radians(),
        intensity: intensity * scale,
        sun_limit,
    }
}

/// Tells the passes the lights, and whether the light is another one than in the frame before.
pub(super) fn tell_light_versions(lighting: &Lighting, sky: u64, passes: &mut PassResources) {
    passes.scene_light = SceneLight {
        lights: Arc::new(lighting.clone()),
        sky,
        version: light_version(lighting, sky),
    };
    passes.lamp_maps_version = lamp_maps_version(lighting);
}

/// A number that is another one when a light or the sky changes. The shadow maps of the lamps
/// do not count: which ones they get follows the distance to the camera. Nor do the boxes of
/// bodies: they move with things that no kept picture shows, and each step of a car would draw
/// all reflection probes again.
fn light_version(lighting: &Lighting, sky: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    sky.hash(&mut hasher);
    let without_bodies = LightingUniform {
        num_bodies: 0,
        ..lighting.uniform
    };
    without_bodies.in_use().hash(&mut hasher);
    for lamp in &lighting.lamps {
        let mut light = *lamp;
        light.color[3] = 0.0;
        bytemuck::bytes_of(&light).hash(&mut hasher);
    }
    hasher.finish()
}

/// A number that is another one when other lamps have a shadow map. Which map a lamp has does
/// not count: it follows the distance to the camera.
fn lamp_maps_version(lighting: &Lighting) -> u64 {
    let mut hasher = DefaultHasher::new();
    for lamp in &lighting.lamps {
        (lamp.color[3] > 0.0).hash(&mut hasher);
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use glam::Mat4;
    use vibe_renderer::{BodyShade, BodyUniform, LampUniform, PointLight};

    use super::*;

    /// Two lamps with the numbers of their shadow maps.
    fn lit(maps: [f32; 2]) -> Lighting {
        let mut lighting = Lighting::new();
        for (i, map) in maps.into_iter().enumerate() {
            let light = PointLight::new(Vec3::ONE, 5.0);
            let mut lamp = LampUniform::from_point(&light, Vec3::X * i as f32);
            lamp.color[3] = map;
            lighting.add_lamp(lamp);
        }
        lighting
    }

    // #1356
    #[test]
    fn the_shadow_maps_of_lamps_are_no_light() {
        let before = light_version(&lit([1.0, 7.0]), 0);
        assert_eq!(before, light_version(&lit([7.0, 1.0]), 0));
        assert_eq!(before, light_version(&lit([1.0, 0.0]), 0));
        let mut brighter = lit([1.0, 7.0]);
        brighter.lamps[1].color[0] = 2.0;
        assert_ne!(before, light_version(&brighter, 0));
        assert_ne!(before, light_version(&lit([1.0, 7.0]), 1));
    }

    #[test]
    fn req_rnd_171_a_body_that_moves_is_no_new_light() {
        let mut lighting = lit([1.0, 7.0]);
        let before = light_version(&lighting, 0);
        for x in [0.0, 1.0] {
            let place = Mat4::from_translation(Vec3::X * x);
            let body = BodyUniform::of(&BodyShade::default(), &place).expect("a box");
            lighting.set_bodies(&[body]);
            assert_eq!(before, light_version(&lighting, 0), "a box at {x}");
        }
    }

    #[test]
    fn a_lamp_that_loses_its_shadow_map_is_told_from_one_that_gets_another() {
        let before = lamp_maps_version(&lit([1.0, 7.0]));
        assert_eq!(before, lamp_maps_version(&lit([7.0, 1.0])));
        assert_ne!(before, lamp_maps_version(&lit([1.0, 0.0])));
        assert_ne!(before, lamp_maps_version(&lit([0.0, 1.0])));
    }
}
