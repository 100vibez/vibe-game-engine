//! One-shot alignment of a picture and a directional light (REQ-EDITOR-287).
mod picture;

use glam::{Quat, Vec3};
use serde_json::json;
use uuid::Uuid;
use vibe_renderer::PictureSun;

use super::{Action, Fields};
use crate::session::{direction_from_angles, world_rotation, EditorSession};
use crate::shell::theme::tokens;

const SET: &str = "Set Sun from Sky";
const TURN: &str = "Turn Sky to Sun";
const TOLERANCE: f32 = 0.01;

#[derive(Clone, Copy)]
pub(super) enum Change {
    Set(Vec3),
    Turn(f32),
}

/// Both sections use the same targets, independent of selection.
#[derive(Clone, Copy)]
pub(super) struct Alignment {
    sky: Uuid,
    sun: Uuid,
    rotation: f32,
    parent: Quat,
    light: Vec3,
    picture: Vec3,
}

/// Bearing and elevation of the direction towards a sun. atan2 keeps precision near a pole.
fn angles(towards: Vec3) -> (f32, f32) {
    let bearing = towards.x.atan2(-towards.z).to_degrees();
    let elevation = towards.y.atan2(towards.x.hypot(towards.z)).to_degrees();
    (bearing, elevation)
}

fn wrap(angle: f32) -> f32 {
    (angle + 180.).rem_euclid(360.) - 180.
}

fn targets<'a>(
    doc: &'a vibe_scene::SceneDocument,
    kind: &str,
    id: Uuid,
    sky: Uuid,
    sun: Uuid,
) -> Result<(&'a vibe_scene::EntityData, &'a vibe_scene::EntityData), String> {
    let sky_entity = doc.get_entity(sky).ok_or("Missing sky")?;
    let light_entity = doc.get_entity(sun).ok_or("Missing sun")?;
    if kind == "Skybox" && sky != id {
        return Err(format!("Scene sky: {}", sky_entity.name));
    }
    if kind == "DirectionalLight" && sun != id {
        return Err(format!("Scene sun: {}", light_entity.name));
    }
    Ok((sky_entity, light_entity))
}

fn alignment(
    ctx: &egui::Context,
    s: &EditorSession,
    kind: &str,
    id: Uuid,
) -> Result<Alignment, String> {
    if !s.scene_editable() {
        return Err("Scene editing is locked".into());
    }
    let doc = s.active_document().ok_or("No scene open")?;
    let env = s.scene_environment().ok_or("No scene open")?;
    let sky = env.sky.ok_or("Add a sky to the scene")?;
    let sun = env.sun.ok_or("Add a sun to the scene")?;
    let (sky_entity, light_entity) = targets(doc, kind, id, sky, sun)?;
    let data = &sky_entity.components["Skybox"];
    let name = data
        .get("picture")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("Choose an HDR sky picture")?;
    let picture = match picture::find(ctx, s, name)? {
        PictureSun::Direction(v) => v,
        PictureSun::Missing => return Err("No sun found in the sky picture".into()),
        PictureSun::Ambiguous => return Err("More than one possible sun in the sky picture".into()),
    };
    let rotation = data
        .get("rotation")
        .and_then(|v| v.as_f64())
        .unwrap_or_default() as f32;
    let parent = world_rotation(doc, sun).normalize();
    let local = light_entity.components["DirectionalLight"]
        .get("direction")
        .and_then(|v| serde_json::from_value::<Vec3>(v.clone()).ok())
        .unwrap_or(Vec3::NEG_Y);
    let light = -(parent * local).normalize_or(Vec3::NEG_Y);
    Ok(Alignment {
        sky,
        sun,
        rotation,
        parent,
        light,
        picture,
    })
}

fn button(label: &'static str) -> egui::Button<'static> {
    egui::Button::new(label)
        .min_size(egui::vec2(0., tokens::ROW_HEIGHT))
        .fill(tokens::BG_RAISED)
}

pub(super) fn disabled(ui: &mut egui::Ui, why: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled(false, button(SET));
        ui.add_enabled(false, button(TURN));
    });
    ui.weak(why);
}

pub(super) fn buttons(fields: &mut Fields<'_>, ui: &mut egui::Ui, kind: &str, id: Uuid) {
    let pair = match alignment(ui.ctx(), fields.session, kind, id) {
        Ok(pair) => pair,
        Err(why) => return disabled(ui, &why),
    };
    let (a, e) = angles(pair.picture);
    let (phi, height) = angles(pair.light);
    let below = e < 0.;
    let pole = e.abs().max(height.abs()) >= 90. - TOLERANCE;
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!below, button(SET)).clicked() {
            let direction = direction_from_angles(e, a - pair.rotation);
            fields
                .actions
                .push(Action::Align(pair, Change::Set(direction)));
        }
        if ui.add_enabled(!pole, button(TURN)).clicked() {
            fields
                .actions
                .push(Action::Align(pair, Change::Turn(wrap(a - phi))));
        }
    });
    if below {
        ui.weak("Picture sun is below the horizon");
    }
    if pole {
        ui.weak("A vertical sun has no bearing");
    } else if wrap(a - phi - pair.rotation).abs() <= TOLERANCE {
        ui.weak(format!(
            "Sky elevation minus sun elevation: {:+.1}°",
            e - height
        ));
    }
}

impl Alignment {
    pub(super) fn apply(self, s: &mut EditorSession, change: Change) {
        if !s.scene_editable() {
            return;
        }
        let (id, kind, key, label, value) = match change {
            Change::Set(direction) => {
                let from = -self.light;
                let angle = from.cross(direction).length().atan2(from.dot(direction));
                if angle.to_degrees() <= TOLERANCE {
                    return;
                }
                let local = self.parent.inverse() * direction;
                (self.sun, "DirectionalLight", "direction", SET, json!(local))
            }
            Change::Turn(rotation) => {
                if wrap(rotation - self.rotation).abs() <= TOLERANCE {
                    return;
                }
                (self.sky, "Skybox", "rotation", TURN, json!(rotation))
            }
        };
        s.set_values_of_entities(&[id], None, label, |values| {
            if let Some(data) = values.components.get_mut(kind) {
                data.0[key] = value.clone();
            }
        });
    }
}
