//! Keeps the view of the last picture for the systems of a game (REQ-RND-042).

use glam::Vec2;
use vibe_core::ecs::{world_system, SystemOrder, World};
use vibe_core::{App, Phase, Plugin, StartOfFrame, WindowInput};
use vibe_renderer::{Camera, CameraView};

use super::extraction::{active_camera, world_transform};
use super::ScreenSize;

/// Writes the resource [`CameraView`] at the start of every frame: how the active camera
/// showed the world in the last picture, which is what the player sees while the frame runs.
/// So the place of the mouse or of a touch is found in what was clicked.
///
/// There is no such resource before the first picture, while no camera is active, and in a
/// world without [`ScreenSize`]. A system takes it as `OptionalRes<CameraView>`. One of the
/// phase `Input` states that it runs `.after(WindowInput)`.
///
/// [`DefaultPlugins`](crate::DefaultPlugins) adds it.
///
/// ```
/// use vibe_engine::prelude::*;
///
/// /// Tells where the ground is clicked.
/// fn walk_to(mouse: Res<Mouse>, view: OptionalRes<CameraView>) {
///     let Some(view) = view.get().filter(|_| mouse.just_pressed(MouseButton::Left)) else {
///         return;
///     };
///     if let Some(goal) = view.ray(mouse.position()).meets_plane(Vec3::ZERO, Vec3::Y) {
///         println!("walk to {goal}");
///     }
/// }
/// ```
pub struct CameraViewPlugin;

impl Plugin for CameraViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_system_in(
            Phase::Input,
            world_system(note_camera_view)
                .after(StartOfFrame)
                .before(WindowInput),
        );
    }

    fn name(&self) -> &'static str {
        "CameraViewPlugin"
    }
}

/// Nothing has changed since the last picture was drawn: this runs before every system that
/// moves a camera, and the size is that of the picture.
fn note_camera_view(world: &mut World) {
    let view = last_view(world);
    if world.get_resource::<CameraView>() == view.as_ref() {
        return;
    }
    match view {
        Some(view) => world.insert_resource(view),
        None => drop(world.remove_resource::<CameraView>()),
    }
}

fn last_view(world: &mut World) -> Option<CameraView> {
    let size = *world.get_resource::<ScreenSize>()?;
    let entity = active_camera(world)?;
    let place = world_transform(world, entity);
    let camera = world.get::<Camera>(entity)?;
    let size = Vec2::new(size.width as f32, size.height as f32);
    Some(CameraView::new(camera, place, size))
}
