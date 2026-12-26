//! The picture of the active scene, drawn by the engine's renderer (REQ-EDITOR-068).

use std::path::PathBuf;

use glam::{Quat, Vec3};
use vibe_engine::assets::{AssetIdentities, AssetRoot};
use vibe_engine::render::{SceneRenderer, TextureSettings};
use vibe_engine::renderer::{Camera, RenderContext};
use vibe_engine::scene::{EntityData, SceneDocument, SceneError};

pub use crate::session::viewport_config;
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
    /// The table of identities that the renderer follows ([`EditorSession::identity_changes`]).
    identities: u64,
    /// What is drawn while no scene is open. It is kept, so that it is spawned once.
    no_scene: SceneDocument,
    room: Option<usize>,
}

impl ScenePicture {
    /// # Errors
    ///
    /// When the engine's renderer cannot be made on this GPU.
    pub fn new(gpu: GpuHandles, format: wgpu::TextureFormat) -> Result<Self, String> {
        let folder = PathBuf::new();
        // Until a scene comes with the root of its project there is nothing to look through.
        let root = AssetRoot::default().with_identities(AssetIdentities::default());
        Ok(Self {
            renderer: create_renderer(&gpu, format, root)?,
            gpu,
            format,
            folder,
            identities: 0,
            no_scene: SceneDocument::new("No scene"),
            room: None,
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
        self.read_from(session)?;
        // The render settings of the project (REQ-EDITOR-095), in the view mode of the
        // viewport (REQ-EDITOR-145).
        let config = session.viewport_render().0;
        self.renderer
            .configure(session.view_mode.applied_to(config));
        self.renderer.resize(size[0], size[1]);
        let (position, rotation, camera) = engine_camera(&session.camera);
        self.renderer.look_from(position, rotation, camera);
        // What the user hid in the viewport is not drawn (REQ-EDITOR-113).
        let shown = session.viewport_document();
        let scene = shown.as_deref().unwrap_or(&self.no_scene);
        let problem = show(&mut self.renderer, scene);
        self.renderer.draw(target, STEP)?;
        Ok(PictureReport {
            unreadable: self.unreadable(),
            left_out: self.renderer.left_out(),
            glowing: self.renderer.glowing_entities(),
            problem,
        })
    }

    /// Whether the last picture is the one that the renderer keeps drawing while nothing
    /// changes (REQ-RND-053).
    pub fn is_settled(&self) -> bool {
        self.renderer.is_settled()
    }

    /// The renderer, to ask for the depth of the last picture.
    pub fn renderer(&mut self) -> &mut SceneRenderer {
        &mut self.renderer
    }

    /// Takes a new renderer when the files of the scenes are in another folder than before,
    /// which also frees what the one before has loaded.
    /// When only an asset has moved, the renderer finds it where it is now.
    fn read_from(&mut self, session: &EditorSession) -> Result<(), String> {
        let root = session.asset_root();
        if self.folder != root.folder() {
            self.renderer = create_renderer(&self.gpu, self.format, root.clone())?;
            self.renderer.set_room(self.room);
            self.folder = root.folder().to_path_buf();
        } else if self.identities != session.identity_changes() {
            self.renderer.follow_identities();
        }
        self.identities = session.identity_changes();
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

/// The renderer of a game with the configuration of the viewport without a project. The
/// picture takes that of the project before it draws.
fn create_renderer(
    (instance, adapter, device, queue): &GpuHandles,
    format: wgpu::TextureFormat,
    root: AssetRoot,
) -> Result<SceneRenderer, String> {
    let gpu = (
        instance.clone(),
        adapter.clone(),
        device.clone(),
        queue.clone(),
    );
    let context = RenderContext::on_device(gpu, format, (1, 1));
    let textures = TextureSettings::default();
    let mut renderer = SceneRenderer::new(context, viewport_config(), &textures, root)?;
    renderer.set_edited(true);
    Ok(renderer)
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

    use super::*;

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
