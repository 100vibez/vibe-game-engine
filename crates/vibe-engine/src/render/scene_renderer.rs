//! Drawing a scene into a texture of the caller.
//!
//! The scene goes through the same spawning, extraction and render graph as in a
//! [`Game`](crate::Game). The caller gives the device, the texture and the camera, so a
//! program with a window of its own, such as the editor, can show the picture in it.

use std::collections::HashSet;

use glam::{Mat4, Quat, Vec3};
use vibe_assets::AssetRoot;
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::graph::PassTime;
use vibe_renderer::{Camera, ObjectDepth, RenderConfig, RenderContext};
use vibe_scene::{
    EntityData, EntityEdit, EntityIdMap, SceneDocument, SceneError, SceneHandle, SceneSources,
    SceneSpawner, SpawnWarning,
};

use super::camera_view::view_size;
use super::extraction::{
    camera_data, collect_camera_data, extract_from, load_tile_assets, ExtractedSceneData,
};
use super::state::RenderState;
use super::{ScreenSize, TextureSettings};
use crate::asset_loading::{self, Named, Stores};
use crate::asset_reload::{has_failed, put_reread, reread, rereading};
use crate::scene_settings::{insert_scene_settings, settle, SettingsOf};
use crate::sprite_animation::show_first_frames;

/// The scene that is shown, as it was given, and its spawn.
type Shown = (SceneDocument, SceneHandle);

/// Draws a scene into a texture of the caller, on the device of the caller.
///
/// ```no_run
/// use vibe_engine::advanced::RenderContext;
/// use vibe_engine::assets::AssetRoot;
/// use vibe_engine::math::{Quat, Vec3};
/// use vibe_engine::render::{SceneRenderer, TextureSettings};
/// use vibe_engine::renderer::{Camera, RenderConfig};
/// use vibe_engine::scene::SceneDocument;
///
/// # fn example(context: RenderContext, target: &wgpu::TextureView, scene: &SceneDocument)
/// #     -> Result<(), Box<dyn std::error::Error>> {
/// let mut renderer = SceneRenderer::new(
///     context,
///     RenderConfig::default(),
///     &TextureSettings::default(),
///     AssetRoot::default(),
/// )?;
/// renderer.show(scene)?;
/// renderer.look_from(Vec3::new(0.0, 2.0, 8.0), Quat::IDENTITY, Camera::default());
/// renderer.draw(target, 1.0 / 60.0)?;
/// # Ok(())
/// # }
/// ```
pub struct SceneRenderer {
    pub(super) world: World,
    pub(super) state: RenderState,
    shown: Option<Shown>,
    /// The camera of the caller, and its place in the world. Without one, the picture is
    /// that of the active camera of the scene.
    view: Option<(Mat4, Camera)>,
    /// The assets that the shown scene names.
    named: HashSet<Named>,
    /// Made when the depth of a picture is asked for.
    depth: Option<ObjectDepth>,
    /// The pictures since the last change, for [`SceneRenderer::is_settled`].
    still: Still,
}

impl SceneRenderer {
    /// Creates a renderer with an empty scene.
    ///
    /// The size and the format of the pictures are those of `context`
    /// ([`RenderContext::on_device`]). The files that a scene names, also those of the
    /// scenes of its instances, are read from `root`.
    ///
    /// # Errors
    ///
    /// When the render graph cannot be built for the configuration.
    pub fn new(
        context: RenderContext,
        config: RenderConfig,
        textures: &TextureSettings,
        root: AssetRoot,
    ) -> Result<Self, String> {
        let mut world = World::new();
        let folder = root.clone();
        let read = move |name: &str| crate::asset_identities::read_scene_of(&folder, name);
        world.insert_resource(SceneSources::new(read));
        world.insert_resource(root);
        Self::with_world(context, config, textures, world)
    }

    /// The same, with a world that has its entities and resources already.
    pub(super) fn with_world(
        context: RenderContext,
        config: RenderConfig,
        textures: &TextureSettings,
        mut world: World,
    ) -> Result<Self, String> {
        if !world.contains_resource::<vibe_scene::ComponentRegistry>() {
            world.insert_resource(crate::component_registry());
        }
        let mut state = RenderState::from_context(context, config, textures)?;
        // A picture never misses an asset: each frame waits for the copies that it asks for.
        state.wait_for_copies();
        Ok(Self {
            world,
            state,
            shown: None,
            view: None,
            named: HashSet::new(),
            depth: None,
            still: Still::default(),
        })
    }

    /// Shows `scene` from the next picture on, in place of the scene before.
    ///
    /// Call it whenever the scene may have changed. A scene that is as it was costs a
    /// comparison. When only transforms changed, the entities are moved, so that effects
    /// that follow motion see it; any other change spawns the scene again. Models and
    /// pictures that were loaded stay loaded: one that changed on the disk is not read again.
    ///
    /// Returns what the spawner could not use. The list is empty when nothing was spawned.
    ///
    /// # Errors
    ///
    /// When the scene cannot be spawned, as [`SceneSpawner::spawn`] says. The scene before
    /// is still shown then.
    pub fn show(&mut self, scene: &SceneDocument) -> Result<Vec<SpawnWarning>, SceneError> {
        let spawn = |shown: &Option<Shown>| shown.as_ref().map(|(_, handle)| *handle);
        let before = spawn(&self.shown);
        let (warnings, changed) = show(&mut self.world, &mut self.shown, scene)?;
        if spawn(&self.shown) != before {
            self.named.clear();
        }
        if changed {
            self.still.reset();
        }
        Ok(warnings)
    }

    /// Finds the assets of names with an identity where they are now, after the identities of
    /// the root of this renderer, or of a copy of it, were renewed
    /// ([`AssetRoot::renew_identities`]). An asset that failed before is read again, and the
    /// scene is spawned again with the next [`Self::show`], as an instance can have another
    /// file. The data of what was loaded stays; an asset whose identity is gone is not drawn.
    pub fn follow_identities(&mut self) {
        for path in crate::asset_identities::follow(&mut self.world) {
            let work = has_failed(&self.world, &path).then(|| rereading(&self.world, &path));
            if let Some(work) = work.flatten() {
                put_reread(&mut self.world, reread(work));
            }
        }
        if let Some((_, handle)) = self.shown.take() {
            if let Err(error) = SceneSpawner::despawn(&mut self.world, handle) {
                log::warn!("The scene before is not removed: {error}");
            }
        }
        self.named.clear();
        self.still.reset();
    }

    /// Draws the next pictures from a camera of the caller, at `position` and turned by
    /// `rotation`. It looks along its local -Z axis, as a camera of a scene does.
    ///
    /// The camera is not part of the scene. Without this call the pictures are those that a
    /// game draws: from the active camera of the scene.
    pub fn look_from(&mut self, position: Vec3, rotation: Quat, camera: Camera) {
        let place = Mat4::from_rotation_translation(rotation, position);
        let view = Some((place, camera));
        if self.view != view {
            self.view = view;
            self.still.reset();
        }
    }

    /// Changes the size of the pictures. A size of zero is ignored.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == self.state.dimensions() {
            return;
        }
        self.state.context.resize(width, height);
        self.state.resize(width, height);
        self.still.reset();
    }

    /// Draws one picture into `target`, a view of a texture with the size and the format of
    /// this renderer. `seconds` is the time since the picture before, which the effects that
    /// go on over time use.
    ///
    /// Files that the scene names for the first time are read before the picture is drawn.
    /// Temporal effects, such as temporal anti-aliasing, need several pictures to settle;
    /// [`SceneRenderer::is_settled`] says when they have.
    ///
    /// # Errors
    ///
    /// When a pass of the frame cannot run, and when the GPU queue refuses the frame
    /// (REQ-RND-107). A refused frame is not counted, and the picture is not drawn.
    pub fn draw(&mut self, target: &wgpu::TextureView, seconds: f32) -> Result<(), String> {
        self.run(target, seconds, false).map(|_| ())
    }

    /// How much work the last picture gave the GPU: its draw calls, triangles and uploads.
    #[must_use]
    pub fn frame_counts(&self) -> vibe_renderer::work::FrameCounts {
        self.state.frame_counts()
    }

    /// Draws one picture, and measures each pass if that is asked for.
    pub(super) fn run(
        &mut self,
        target: &wgpu::TextureView,
        seconds: f32,
        measure: bool,
    ) -> Result<Vec<PassTime>, String> {
        let scene_data = self.read_world();
        let stores = Stores::of(&self.world);
        let times = self
            .state
            .run_graph(target, (&scene_data, stores), seconds, measure)
            .map_err(|err| err.to_string())?;
        asset_loading::fail_pictures(&mut self.world, self.state.take_undecoded());
        let (width, height) = self.state.dimensions();
        ScreenSize { width, height }.put_into(&mut self.world);
        self.state.next_frame();
        if self.state.changes_levels() {
            self.still.reset();
        }
        self.still.add(seconds);
        Ok(times)
    }

    /// Reads the world for a frame. The world has no systems, so what the systems of a game
    /// do before a frame is drawn happens here: the transforms, the first frame of what sprites
    /// play, the tiles and sheets of the layers of tile maps, and loading the assets that are
    /// new.
    fn read_world(&mut self) -> ExtractedSceneData {
        // Standalone worlds have no App to apply requests before the next picture.
        self.world.apply_activation();
        compute_global_transforms(&mut self.world);
        self.named.extend(show_first_frames(&mut self.world));
        self.named.extend(load_tile_assets(&mut self.world));
        crate::terrain::follow(&mut self.world);
        let aspect = self.state.aspect_ratio();
        let size = view_size(&self.state.pipeline_config, self.state.dimensions());
        let camera = match &self.view {
            Some((place, camera)) => camera_data(&mut self.world, *place, camera, aspect),
            None => collect_camera_data(&mut self.world, size),
        };
        let scene_data = extract_from(&mut self.world, camera);
        asset_loading::load(&mut self.world, &scene_data.named);
        self.named.extend(&scene_data.named);
        scene_data
    }
}

/// Puts `scene` into the world in place of the one that is shown, with as little change to
/// the world as [`SceneRenderer::show`] says. Says whether the world changed.
fn show(
    world: &mut World,
    shown: &mut Option<Shown>,
    scene: &SceneDocument,
) -> Result<(Vec<SpawnWarning>, bool), SceneError> {
    if let Some((before, _)) = shown {
        if let Some(moved) = moved_entities(before, scene) {
            let changed = !moved.is_empty();
            for index in moved {
                let entity = &scene.entities[index];
                before.entities[index].transform = entity.transform;
                move_entity(world, entity);
            }
            return Ok((Vec::new(), changed));
        }
    }
    SceneSpawner::check(world, scene)?;
    if let Some((_, handle)) = shown.take() {
        SceneSpawner::despawn(world, handle)?;
    }
    let (handle, mut warnings) = SceneSpawner::spawn_reporting(world, scene)?;
    warnings.extend(insert_scene_settings(
        world,
        scene,
        SettingsOf::Scene(handle),
    ));
    settle(world);
    *shown = Some((scene.clone(), handle));
    Ok((warnings, true))
}

/// The places in the scene of the entities whose transform is another than before. `None`
/// when something else changed too, so that the scene has to be spawned again. The entities
/// are compared as an edit of a running game compares them (`EntityEdit::between`).
fn moved_entities(before: &SceneDocument, after: &SceneDocument) -> Option<Vec<usize>> {
    if before.id != after.id || before.entities.len() != after.entities.len() {
        return None;
    }
    let mut moved = Vec::new();
    for (index, (before, after)) in before.entities.iter().zip(&after.entities).enumerate() {
        let same_entity = before.id == after.id
            && before.enabled == after.enabled
            && before.instance == after.instance;
        if !same_entity {
            return None;
        }
        match EntityEdit::between(before, after) {
            None => {}
            Some(edit) if edit.moves_only() => moved.push(index),
            Some(_) => return None,
        }
    }
    Some(moved)
}

/// Gives the spawned entity the transform of the scene. An entity that is not enabled has
/// none in the world.
fn move_entity(world: &mut World, data: &EntityData) {
    let ids = world.get_resource::<EntityIdMap>();
    let Some(entity) = ids.and_then(|ids| ids.get_entity(data.id)) else {
        return;
    };
    if let Some(mut transform) = world.get_mut::<Transform>(entity) {
        *transform = data.transform;
    }
}

mod depth;
mod glowing;
pub use glowing::GlowingEntity;
mod missing;
mod settle;
use settle::Still;
#[cfg(test)]
mod tests;
