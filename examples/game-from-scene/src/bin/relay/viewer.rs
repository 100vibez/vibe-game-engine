//! Transient controls for the running game. Editor files stay unchanged.
use vibe_engine::prelude::*;
use vibe_engine::renderer::{Bloom, Occlusion, Reflections, SunShadows};
use vibe_engine::DebugOverlay;

/// Remembers the opening camera and displays the current render settings.
pub(super) struct Relay;

impl Plugin for Relay {
    fn build(&self, app: &mut App) {
        app.insert_resource(View::default());
        app.insert_resource(DebugOverlay {
            font_size: 15.0,
            ..DebugOverlay::new()
        });
        app.add_system(controls);
    }
}

#[derive(Default)]
struct View {
    home: Option<Transform>,
    hidden: bool,
}
resource!(View);

fn controls(
    keys: Res<Keyboard>,
    mut cameras: Query<&mut Transform, With<Camera>>,
    mut state: ResMut<View>,
    mut config: ResMut<RenderConfigResource>,
    mut overlay: ResMut<DebugOverlay>,
) {
    if let Some(mut camera) = cameras.iter_mut().next() {
        let home = state.home.get_or_insert_with(|| camera.clone());
        if keys.just_pressed(KeyCode::R) {
            *camera = home.clone();
        }
    }
    if keys.just_pressed(KeyCode::H) {
        state.hidden = !state.hidden;
    }
    let effects = &mut config.0;
    let on = super::settings().config();
    if keys.just_pressed(KeyCode::B) {
        effects.bloom = switch(&effects.bloom, Bloom::None, on.bloom);
    }
    if keys.just_pressed(KeyCode::F) {
        effects.reflections = switch(&effects.reflections, Reflections::SkyOnly, on.reflections);
    }
    if keys.just_pressed(KeyCode::O) {
        effects.occlusion = switch(&effects.occlusion, Occlusion::None, on.occlusion);
    }
    if keys.just_pressed(KeyCode::L) {
        effects.sun_shadows = switch(&effects.sun_shadows, SunShadows::None, on.sun_shadows);
    }
    overlay.clear();
    if !state.hidden {
        show(&mut overlay, effects);
    }
}

fn switch<T: PartialEq>(current: &T, off: T, on: T) -> T {
    if *current == off {
        on
    } else {
        off
    }
}

fn show(overlay: &mut DebugOverlay, config: &RenderConfig) {
    let label = |active| if active { "on" } else { "off" };
    overlay.add_line("RELAY    /    VIBE");
    overlay.add_line("WASD move   Q/E descend/rise   Shift boost   Right drag look");
    overlay.add_line(format!(
        "B Bloom {}   F Reflections {}   O Occlusion {}   L Sun shadows {}",
        label(config.bloom != Bloom::None),
        label(config.reflections != Reflections::SkyOnly),
        label(config.occlusion != Occlusion::None),
        label(config.sun_shadows != SunShadows::None)
    ));
    overlay.add_line("R Return to camera   H Hide controls");
}
