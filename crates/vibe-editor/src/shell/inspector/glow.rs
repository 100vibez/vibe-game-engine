//! Whose light a glowing entity is, and why (REQ-RND-102).

use uuid::Uuid;
use vibe_engine::render::Why;
use vibe_scene::SceneDocument;

use crate::session::EditorSession;
use crate::shell::theme::tokens;

/// The name of a lamp, or what stands for it when it is in the scene of an instance.
fn name_of(scene: &SceneDocument, lamp: Uuid) -> &str {
    let lamp = scene.get_entity(lamp);
    lamp.map_or("a lamp of an instance", |lamp| lamp.name.as_str())
}

/// What to say of a glow that counts by itself: the mark of the author may ask for it, or name
/// something that is no lamp.
fn own_light(scene: &SceneDocument, entity: Uuid) -> &'static str {
    let mark = scene.get_entity(entity);
    let mark = mark.and_then(|entity| entity.components.get("GlowOfLamp"));
    match mark.map(|mark| {
        mark.as_json()
            .get("lamp")
            .is_some_and(|lamp| !lamp.is_null())
    }) {
        Some(true) => {
            "Its glow is a light of its own: Glow Of Lamp names an entity that is no lamp."
        }
        Some(false) => "Its glow is a light of its own, as Glow Of Lamp says.",
        None => {
            "Its glow is a light of its own. If it is part of a lamp, say so with Glow Of Lamp, \
             or both light the room."
        }
    }
}

/// Says under the material of a glowing entity whose light its glow is.
pub(super) fn note(ui: &mut egui::Ui, session: &EditorSession, entity: Uuid) {
    let glowing = session
        .glowing()
        .iter()
        .find(|glowing| glowing.entity == entity);
    let (Some(glowing), Some(scene)) = (glowing, session.active_document()) else {
        return;
    };
    let text = match glowing.lamp {
        None => own_light(scene, entity).to_owned(),
        Some((lamp, why)) => {
            let lamp = name_of(scene, lamp);
            let why = match why {
                Why::Author => ", as Glow Of Lamp says.",
                Why::Tree => ": they are together in the scene tree.",
                Why::Nearness => ": this is small and next to the lamp.",
            };
            format!("While {lamp} is lit, the light of both counts once{why}")
        }
    };
    ui.add_space(tokens::SPACE_4);
    let text = egui::RichText::new(text).color(tokens::TEXT_SECONDARY);
    ui.add(egui::Label::new(text).wrap());
}

/// The entities that the engine took for the body of a lamp by itself, each with a line that
/// says so, in the order of the lines.
pub(super) fn found(session: &EditorSession) -> Vec<(Uuid, String)> {
    let Some(scene) = session.active_document() else {
        return Vec::new();
    };
    let found = session.glowing().iter().filter_map(|glowing| {
        let (lamp, why) = glowing.lamp?;
        let body = &scene.get_entity(glowing.entity)?.name;
        let line = format!("{body} is part of {}", name_of(scene, lamp));
        (why != Why::Author).then_some((glowing.entity, line))
    });
    let mut found: Vec<_> = found.collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}
