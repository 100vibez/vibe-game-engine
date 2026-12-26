//! The Environment pane: the sky, the sun, the ambient light, the fog and the exposure of the
//! active scene, for every scene and whatever is selected (REQ-EDITOR-270, ADR-0127).
//!
//! Each part is a section of the Inspector's kind, with the Inspector's rows, fields and
//! units. The sky, the sun and the exposure are components of entities of the scene, which
//! the pane changes where they are; the bar of the section names the entity, a link that
//! selects it. The ambient light and the fog are settings of the scene, carried by an entity.
//! A change goes through the Inspector's actions, so it is one undo step and reaches a game
//! that plays in the Viewport as a change in the Inspector does.
//!
//! A part that the scene lacks says what that means and offers to add it (REQ-EDITOR-271).

mod limited;
mod missing;
mod parts;
mod slider;

use uuid::Uuid;

use super::{apply, commit_left_text, InspectorState};
use crate::session::{EditorSession, SceneEnvironment, SceneSetting};
use crate::shell::icons;
use crate::shell::theme::tokens;

/// What the Environment pane remembers between frames: what the Inspector's fields keep while
/// the user works in them.
#[derive(Default)]
pub(in crate::shell) struct EnvironmentState {
    fields: InspectorState,
}

/// What the user asked for in the pane besides a change of a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    AddSun,
    AddSky,
    AddSetting(SceneSetting),
    AddExposure,
    /// Select the entity of a section.
    Select(Uuid),
}

/// Draws the Environment pane.
pub(in crate::shell) fn show(
    ui: &mut egui::Ui,
    session: &mut EditorSession,
    state: &mut EnvironmentState,
) {
    let state = &mut state.fields;
    state.text_drawn = false;
    let margin = egui::vec2(tokens::PANE_MARGIN_X, tokens::PANE_MARGIN_Y);
    let rect = ui.max_rect().expand2(margin);
    let clip = ui.clip_rect().expand2(margin).intersect(rect);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    ui.set_clip_rect(clip);
    let Some(environment) = session.scene_environment() else {
        super::empty::state(
            &mut ui,
            icons::ENVIRONMENT,
            "No scene open",
            "Open a scene to see and change its sky, sun, light and fog.",
        );
        return;
    };
    let mut actions = Vec::new();
    let mut requests = Vec::new();
    let editable = session.scene_editable();
    ui.add_enabled_ui(editable, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let mut pane = parts::Pane {
                    state,
                    actions: &mut actions,
                    requests: &mut requests,
                    session,
                    environment,
                };
                pane.show(ui);
                ui.add_space(tokens::SPACE_16);
            });
    });
    commit_left_text(&ui, state, &mut actions);
    for action in actions {
        apply(action, session);
    }
    for request in requests {
        perform(session, request);
    }
}

/// Does what the user asked for, each an operation of the session: an addition is one undo
/// step.
fn perform(session: &mut EditorSession, request: Request) {
    match request {
        Request::AddSun => {
            session.add_sun();
        }
        Request::AddSky => {
            session.add_sky();
        }
        Request::AddSetting(setting) => {
            session.add_scene_setting(setting);
        }
        Request::AddExposure => {
            session.add_exposure();
        }
        Request::Select(entity) => session.set_selection(vec![entity]),
    }
}

/// The entity of each part, for the parts that the pane shows.
fn entity_of(environment: &SceneEnvironment, part: parts::Part) -> Option<Uuid> {
    match part {
        parts::Part::Sun => environment.sun,
        parts::Part::Sky => environment.sky,
        parts::Part::AmbientLight => environment.ambient_light,
        parts::Part::Fog => environment.fog,
        parts::Part::Bloom => environment.bloom,
        parts::Part::Grade => environment.grade,
        parts::Part::Film => environment.film,
        parts::Part::BouncedLight => environment.bounced_light,
        parts::Part::Smoothing => environment.smoothing,
        parts::Part::Exposure => environment.camera,
    }
}
