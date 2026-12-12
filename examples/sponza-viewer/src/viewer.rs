//! What the keys do, and the text over the picture.

use std::time::Instant;

use sponza_viewer::{CAMERAS, CREDITS};
use vibe_engine::ecs::OptionalResMut;
use vibe_engine::prelude::*;
use vibe_engine::{DebugOverlay, RenderState};

use crate::average::FrameAverage;
use crate::effects::EFFECTS;

/// How fast the arrow keys turn the camera, in radians per second.
const TURN_SPEED: f32 = 1.0;
/// The camera never looks straight up or down, where left and right have no meaning.
const STEEPEST: f32 = 1.55;
/// Size of the text. The times of all passes fit into the window with it.
const FONT_SIZE: f32 = 13.0;

const CAMERA_KEYS: [KeyCode; 6] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
];
const KEYS: &str = "1-6 cameras of the file, W A S D Q E move (Shift: faster), \
                    arrows or the right mouse button turn, V wait for the display, T times of the passes, H hide the text";

/// Moves the camera with keys, switches effects and writes the text. Moving is the job of
/// the engine's `FlyCameraPlugin`.
pub struct ViewerPlugin;

impl Plugin for ViewerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Viewer::default());
        app.insert_resource(DebugOverlay {
            font_size: FONT_SIZE,
            ..DebugOverlay::new()
        });
        app.add_system((jump_to_camera, turn_camera).chain());
        app.add_system((switch_effects, switch_display, write_text).chain());
    }
}

/// What the viewer remembers between frames.
struct Viewer {
    average: FrameAverage,
    last_frame: Option<Instant>,
    /// Whether frames wait for the display.
    waits: bool,
    hides_text: bool,
    /// Whether a key changed what the text says.
    text_is_old: bool,
}
resource!(Viewer);

impl Default for Viewer {
    fn default() -> Self {
        Self {
            average: FrameAverage::default(),
            last_frame: None,
            waits: true,
            hides_text: false,
            text_is_old: true,
        }
    }
}

/// The keys 1 to 6 show the views of the cameras of the file.
fn jump_to_camera(keyboard: Res<Keyboard>, mut cameras: Query<(&mut Transform, &mut Camera)>) {
    let pressed = CAMERA_KEYS
        .iter()
        .position(|&key| keyboard.just_pressed(key));
    let Some(index) = pressed else { return };
    for (mut transform, mut camera) in &mut cameras {
        CAMERAS[index].apply(&mut transform, &mut camera);
    }
}

/// The arrow keys turn the camera.
fn turn_camera(
    keyboard: Res<Keyboard>,
    time: Res<Time>,
    mut cameras: Query<&mut Transform, With<Camera>>,
) {
    let axis = |more, less| f32::from(keyboard.pressed(more)) - f32::from(keyboard.pressed(less));
    let left = axis(KeyCode::ArrowLeft, KeyCode::ArrowRight);
    let up = axis(KeyCode::ArrowUp, KeyCode::ArrowDown);
    if left == 0.0 && up == 0.0 {
        return;
    }
    let step = TURN_SPEED * time.delta_secs();
    for mut transform in &mut cameras {
        transform.rotation = turned(transform.rotation, left * step, up * step);
    }
}

/// Turns a camera to the left and up by angles, and keeps its horizon level.
fn turned(rotation: Quat, left: f32, up: f32) -> Quat {
    let forward = rotation * Vec3::NEG_Z;
    let yaw = f32::atan2(-forward.x, -forward.z) + left;
    let pitch = forward.y.clamp(-1.0, 1.0).asin() + up;
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch.clamp(-STEEPEST, STEEPEST))
}

/// F1 to F8 switch an effect off and on.
fn switch_effects(
    keyboard: Res<Keyboard>,
    mut config: ResMut<RenderConfigResource>,
    mut viewer: ResMut<Viewer>,
) {
    for (key, _, effect) in EFFECTS {
        if keyboard.just_pressed(key) {
            effect.toggle(&mut config.0);
            viewer.text_is_old = true;
        }
    }
}

/// V switches between waiting for the display and drawing as fast as possible, T the times
/// of the passes, and H the text.
fn switch_display(
    keyboard: Res<Keyboard>,
    mut viewer: ResMut<Viewer>,
    mut renderer: OptionalResMut<RenderState>,
) {
    if keyboard.just_pressed(KeyCode::H) {
        viewer.hides_text = !viewer.hides_text;
        viewer.text_is_old = true;
    }
    // The renderer starts with the first frame.
    let Some(renderer) = renderer.get_mut() else {
        return;
    };
    if keyboard.just_pressed(KeyCode::V) {
        viewer.waits = !viewer.waits;
        viewer.text_is_old = true;
        renderer.context.set_vsync(viewer.waits);
    }
    if keyboard.just_pressed(KeyCode::T) {
        let measuring = renderer.is_measuring();
        renderer.set_measuring(!measuring);
        viewer.text_is_old = true;
    }
}

/// Writes the text when the average of the frame time is new, or when a key changed
/// something. Numbers that change in every frame cannot be read.
fn write_text(
    mut viewer: ResMut<Viewer>,
    mut overlay: ResMut<DebugOverlay>,
    config: Res<RenderConfigResource>,
    renderer: OptionalRes<RenderState>,
    waiting: Query<Entity, With<WaitingForAssets>>,
    queue: Res<AssetQueue>,
) {
    // The clock of the machine, because `Time` cuts very long frames off.
    let now = Instant::now();
    let last = viewer.last_frame.replace(now);
    let is_new = last.is_some_and(|last| viewer.average.add(now - last));
    if !is_new && !viewer.text_is_old {
        return;
    }
    viewer.text_is_old = false;

    overlay.clear();
    if !viewer.hides_text {
        let loads = waiting.iter().next().is_some() || queue.copying() > 0;
        add_state(
            &mut overlay,
            &viewer,
            config.config(),
            renderer.get(),
            loads,
        );
    }
    for line in CREDITS {
        overlay.add_line(line);
    }
    let times = renderer.get().and_then(RenderState::frame_times);
    if let Some(times) = times.filter(|_| !viewer.hides_text) {
        overlay.add_line("");
        overlay.add_frame_times(times);
    }
}

/// Adds the frame time, the keys and which effects are on.
fn add_state(
    overlay: &mut DebugOverlay,
    viewer: &Viewer,
    config: &RenderConfig,
    renderer: Option<&RenderState>,
    loads: bool,
) {
    let mode = renderer.map_or_else(String::new, |renderer| {
        let mode = renderer.context.surface_config.present_mode;
        let what = if viewer.waits {
            "waits for the display"
        } else {
            "as fast as possible"
        };
        format!(", {what} ({mode:?})")
    });
    let loading = if loads { ", loading the scene" } else { "" };
    overlay.add_line(format!("{}{mode}{loading}", viewer.average.line()));
    overlay.add_line(KEYS);
    let effects = EFFECTS.map(|(_, name, effect)| {
        let state = if effect.is_on(config) { "on" } else { "OFF" };
        format!("{name} {state}")
    });
    overlay.add_line(effects.join(", "));
}

#[cfg(test)]
mod tests;
