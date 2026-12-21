//! Keeps the view of the last picture for the systems of a game (REQ-RND-042).

use glam::Vec2;
use vibe_core::ecs::{world_system, SystemOrder, World};
use vibe_core::{App, Phase, Plugin, StartOfFrame, WindowInput};
use vibe_renderer::{CameraView, RenderConfig, Smoothing};

use super::extraction::{active_camera, drawn_view};
use super::{RenderConfigResource, ScreenSize};

/// Writes the resource [`CameraView`] at the start of every frame: how the active camera
/// showed the world in the last picture, which is what the player sees while the frame runs.
/// So the place of the mouse or of a touch is found in what was clicked.
///
/// There is no such resource before the first picture, while no camera is active, and in a
/// world without [`ScreenSize`]. A system takes it as `OptionalRes<CameraView>`. One of the
/// phase `Input` states that it runs `.after(WindowInput)`.
///
/// Its points are those of the window. With a [`FixedView`](vibe_renderer::FixedView) in the
/// [`RenderConfigResource`], the view is that of the fixed size, shown in the window by its
/// factor.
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
                .after(crate::frame_trace::enter_frame)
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

/// The view of the last picture. Its size is that of the window, or of a fixed view in the
/// configuration of the game, which is shown in the window by a factor.
pub(crate) fn last_view(world: &mut World) -> Option<CameraView> {
    picture_view(world, None)
}

/// Use the same display mapping for either lens. Only the game view becomes a resource.
pub(crate) fn picture_view(
    world: &mut World,
    editor: Option<(glam::Mat4, vibe_renderer::Projection)>,
) -> Option<CameraView> {
    let size = *world.get_resource::<ScreenSize>()?;
    let window = (size.width, size.height);
    let config = world.get_resource::<RenderConfigResource>();
    let fixed = config.and_then(|config| match config.0.smoothing {
        Smoothing::FixedView(view) => Some(view),
        _ => None,
    });
    let picture = fixed.map_or(window, |view| (view.width.max(1), view.height.max(1)));
    let size = Vec2::new(picture.0 as f32, picture.1 as f32);
    let shown = if let Some((place, projection)) = editor {
        let camera = vibe_renderer::Camera {
            projection,
            is_active: true,
        };
        CameraView::new(&camera, place, size)
    } else {
        let entity = active_camera(world)?;
        let view = drawn_view(world, entity, picture)?;
        CameraView::new(&view.camera, view.place, size)
    };
    Some(match fixed {
        Some(fixed) => shown.shown_at(fixed.corner(window), fixed.factor(window)),
        None => shown,
    })
}

/// The size of the view that the camera draws in a window of `window` pixels: that of a fixed
/// view, or the window's. The view of a scaled output is fitted to the window (ADR-0043).
pub(super) fn view_size(config: &RenderConfig, window: (u32, u32)) -> (u32, u32) {
    match config.smoothing {
        Smoothing::FixedView(_) => config.render_size(window),
        _ => window,
    }
}
