//! The picture of the active scene, drawn by the engine's renderer (REQ-EDITOR-068).

use std::path::{Path, PathBuf};

use glam::{Quat, Vec3};
use vibe_engine::assets::AssetRoot;
use vibe_engine::render::{SceneRenderer, TextureSettings};
use vibe_engine::renderer::{
    Camera, LampShadows, QualityTier, RenderConfig, RenderContext, SunShadows,
};
use vibe_engine::scene::{EntityData, SceneDocument, SceneError};

use crate::session::{EditorSession, PictureReport, UnreadableFile};
use crate::viewport::OrbitCamera;
use crate::world_transform::places;

/// The instance, the adapter, the device and the queue that the editor draws with.
pub type GpuHandles = (wgpu::Instance, wgpu::Adapter, wgpu::Device, wgpu::Queue);

/// The time between two pictures. The scene of an editor stands still, so the effects of the
/// renderer that go on over time get the same step whenever a picture is drawn.
const STEP: f32 = 1.0 / 60.0;

/// Draws the active scene of a session from the camera of the editor.
pub(super) struct ScenePicture {
    gpu: GpuHandles,
    format: wgpu::TextureFormat,
    renderer: SceneRenderer,
    /// The folder that the renderer reads the files of a scene from.
    folder: PathBuf,
    /// What is drawn while no scene is open. It is kept, so that it is spawned once.
    no_scene: SceneDocument,
    room: Option<usize>,
    /// The configuration the renderer draws with: that of the viewport in the view mode of
    /// the session (REQ-EDITOR-145).
    config: RenderConfig,
}

impl ScenePicture {
    /// # Errors
    ///
    /// When the engine's renderer cannot be made on this GPU.
    pub fn new(gpu: GpuHandles, format: wgpu::TextureFormat) -> Result<Self, String> {
        let folder = PathBuf::new();
        let config = viewport_config();
        Ok(Self {
            renderer: create_renderer(&gpu, format, &folder, config.clone())?,
            gpu,
            format,
            folder,
            no_scene: SceneDocument::new("No scene"),
            room: None,
            config,
        })
    }

    /// Limits how much the picture can show, see [`SceneRenderer::set_room`].
    pub fn set_room(&mut self, room: Option<usize>) {
        self.room = room;
        self.renderer.set_room(room);
    }

    /// Draws the active scene into `target`, a texture of the size `size`, and returns what
    /// is not in the picture.
    ///
    /// # Errors
    ///
    /// When the renderer cannot draw at all.
    pub fn draw(
        &mut self,
        session: &EditorSession,
        target: &wgpu::TextureView,
        size: [u32; 2],
    ) -> Result<PictureReport, String> {
        let config = session.view_mode.applied_to(viewport_config());
        self.read_from(&session.asset_folder(), config)?;
        self.renderer.resize(size[0], size[1]);
        let (position, rotation, camera) = engine_camera(&session.camera);
        self.renderer.look_from(position, rotation, camera);
        let scene = session.active_document().unwrap_or(&self.no_scene);
        let problem = show(&mut self.renderer, scene);
        self.renderer.draw(target, STEP)?;
        Ok(PictureReport {
            unreadable: self.unreadable(),
            left_out: self.renderer.left_out(),
            problem,
        })
    }

    /// The renderer, to ask for the depth of the last picture.
    pub fn renderer(&mut self) -> &mut SceneRenderer {
        &mut self.renderer
    }

    /// Takes a new renderer when the files of the scenes are in another folder than before,
    /// which also frees what the one before has loaded, or when the configuration changed.
    fn read_from(&mut self, folder: &Path, config: RenderConfig) -> Result<(), String> {
        if self.folder != folder || self.config != config {
            self.renderer = create_renderer(&self.gpu, self.format, folder, config.clone())?;
            self.renderer.set_room(self.room);
            self.folder = folder.to_path_buf();
            self.config = config;
        }
        Ok(())
    }

    fn unreadable(&self) -> Vec<UnreadableFile> {
        let failures = self.renderer.failures().into_iter();
        let file = failures.map(|failed| UnreadableFile {
            name: failed
                .name
                .map_or_else(|| "a file".to_string(), |name| name.as_str().to_string()),
            reason: failed.reason,
        });
        file.collect()
    }
}

/// The renderer of a game with the configuration `config`.
fn create_renderer(
    (instance, adapter, device, queue): &GpuHandles,
    format: wgpu::TextureFormat,
    folder: &Path,
    config: RenderConfig,
) -> Result<SceneRenderer, String> {
    let gpu = (
        instance.clone(),
        adapter.clone(),
        device.clone(),
        queue.clone(),
    );
    let context = RenderContext::on_device(gpu, format, (1, 1));
    let textures = TextureSettings::default();
    let root = AssetRoot::new(folder);
    SceneRenderer::new(context, config, &textures, root)
}

/// The configuration that the viewport draws with: the default one of a game, with the
/// shadows of the sun and of lamps, so that a light that casts shadows casts them in the
/// viewport too (REQ-EDITOR-068, issue #658).
#[must_use]
pub fn viewport_config() -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..RenderConfig::default()
    }
}

/// The place and the lens of the editor's camera, as a camera of a scene has them: in
/// perspective or orthographic projection (REQ-EDITOR-144).
fn engine_camera(camera: &OrbitCamera) -> (Vec3, Quat, Camera) {
    (camera.position(), camera.rotation(), camera.lens())
}

/// Shows `scene`. Returns what is wrong with it when a game would refuse it.
///
/// The editor opens such a scene so that the user can mend it, so it shows as much of it as
/// it can: an entity with a parent that is missing, or that is its own ancestor, is placed
/// as the rest of the editor places it, and an instance whose scene cannot be read is empty.
fn show(renderer: &mut SceneRenderer, scene: &SceneDocument) -> Option<String> {
    let problem = try_to_show(renderer, scene).err()?;
    let mut mended = scene.clone();
    for id in places(scene).cut {
        if let Some(entity) = mended.get_entity_mut(id) {
            entity.parent = None;
        }
    }
    if try_to_show(renderer, &mended).is_err() {
        let without_instance = |entity: &mut EntityData| entity.instance = None;
        mended.entities.iter_mut().for_each(without_instance);
        if try_to_show(renderer, &mended).is_err() {
            mended.entities.clear();
            if let Err(error) = try_to_show(renderer, &mended) {
                log::error!("An empty scene cannot be shown: {error}");
            }
        }
    }
    Some(problem.to_string())
}

fn try_to_show(renderer: &mut SceneRenderer, scene: &SceneDocument) -> Result<(), SceneError> {
    // The components that the engine does not know are those of the game.
    for warning in renderer.show(scene)? {
        log::debug!("Not in the picture: {warning}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use glam::Mat4;
    use vibe_engine::renderer::{Exposure, IndirectLight, Smoothing};

    use super::*;

    /// The viewport draws one picture for a change and then stops (REQ-EDITOR-005). An effect
    /// that mixes several pictures would leave the first of them on the screen.
    #[test]
    fn req_editor_068_the_default_configuration_is_settled_after_one_picture() {
        let config = viewport_config();
        assert_eq!(config.smoothing, Smoothing::None);
        assert_eq!(config.exposure, Exposure::Fixed);
        assert_eq!(config.indirect_light, IndirectLight::SkyOnly);
    }

    #[test]
    fn req_editor_068_the_camera_of_the_engine_sees_what_the_camera_of_the_editor_sees() {
        let mut camera = OrbitCamera {
            target: Vec3::new(1.0, 2.0, 3.0),
            ..Default::default()
        };
        camera.orbit(70.0, -25.0, 0.01);
        let (position, rotation, _) = engine_camera(&camera);
        let view = Mat4::from_rotation_translation(rotation, position).inverse();
        assert!(view.abs_diff_eq(camera.view_matrix(), 1e-4));
    }
}
