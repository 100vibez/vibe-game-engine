//! The sections of the Environment pane, one per part of the environment, with the rows that
//! each shows (REQ-EDITOR-270).

use glam::{Quat, Vec3};
use serde_json::json;
use uuid::Uuid;
use vibe_renderer::SmoothingChoice;
use vibe_scene::{ComponentData, EntityData};

use super::super::components::{component_icon, Component};
use super::super::drag::Rate;
use super::super::fields::NumberSpec;
use super::super::section::{section, Choice, Header, Menu};
use super::super::several::View;
use super::super::values::with_unit;
use super::super::words::words;
use super::super::{Action, Fields, InspectorState};
use super::{entity_of, missing, Request};
use crate::session::{
    angles_of_direction, direction_from_angles, world_rotation, EditorSession, SceneEnvironment,
    SceneSetting,
};
use crate::shell::theme::tokens;

/// The decimals that a direction is written with in the scene.
const DIRECTION_STEP: f32 = 1e5;

/// A part of the environment: a section of the pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Sky,
    Sun,
    AmbientLight,
    BouncedLight,
    Fog,
    Exposure,
    Bloom,
    Grade,
    Film,
    Smoothing,
}

impl Part {
    /// Every part, in the order of the pane: what is seen first, then what lights it, then
    /// the air and the camera, and last how evenly light changes and what smoothing keeps.
    const ALL: [Self; 10] = [
        Self::Sky,
        Self::Sun,
        Self::AmbientLight,
        Self::Fog,
        Self::Exposure,
        Self::Bloom,
        Self::Grade,
        Self::Film,
        Self::BouncedLight,
        Self::Smoothing,
    ];

    /// The title of the section.
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Sky => "Sky",
            Self::Sun => "Sun",
            Self::AmbientLight => "Ambient Light",
            Self::BouncedLight => "Bounced Light",
            Self::Fog => "Fog",
            Self::Exposure => "Exposure",
            Self::Bloom => "Bloom",
            Self::Grade => "Color Grading",
            Self::Film => "Film",
            Self::Smoothing => "Smoothing",
        }
    }

    /// The component of the part in a scene file.
    pub(super) fn component(self) -> &'static str {
        match self {
            Self::Sky => "Skybox",
            Self::Sun => "DirectionalLight",
            Self::AmbientLight => SceneSetting::AmbientLight.name(),
            Self::BouncedLight => SceneSetting::BouncedLight.name(),
            Self::Fog => SceneSetting::Fog.name(),
            Self::Exposure => "CameraExposure",
            Self::Bloom => SceneSetting::Bloom.name(),
            Self::Grade => SceneSetting::Grade.name(),
            Self::Film => SceneSetting::Film.name(),
            Self::Smoothing => SceneSetting::Smoothing.name(),
        }
    }

    /// Whether the user can remove the part here: the settings of the scene and the
    /// exposure, which are not an entity of their own.
    fn removable(self) -> bool {
        !matches!(self, Self::Sky | Self::Sun)
    }
}

/// The pane while it is drawn: what it reads, and the changes made in it this frame.
pub(super) struct Pane<'a> {
    pub(super) state: &'a mut InspectorState,
    pub(super) actions: &'a mut Vec<Action>,
    pub(super) requests: &'a mut Vec<Request>,
    pub(super) session: &'a EditorSession,
    pub(super) environment: SceneEnvironment,
}

impl Pane<'_> {
    /// Draws a section for each part.
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        for part in Part::ALL {
            self.part(ui, part);
        }
        self.lamp_bodies(ui);
    }

    /// The glowing entities that the engine took for the bulb or the glass of a lamp. A click
    /// on one selects it, and its Inspector says why.
    fn lamp_bodies(&mut self, ui: &mut egui::Ui) {
        let found = super::super::glow::found(self.session);
        if found.is_empty() {
            return;
        }
        let (icon, colour) = component_icon("GlowOfLamp");
        let header = Header {
            icon,
            colour,
            title: "Bodies of Lamps",
            menu: Menu::default(),
            link: None,
        };
        let _ = section(ui, &header, |ui| {
            let hint = "Found by the engine. Each counts once in the light that bounces, as its \
                lamp. Add Glow Of Lamp to one to change it.";
            ui.add(egui::Label::new(hint).wrap());
            let clicked = found
                .into_iter()
                .filter(|(_, line)| ui.link(line).clicked());
            let selected = clicked.map(|(entity, _)| Request::Select(entity));
            self.requests.extend(selected);
        });
    }

    /// The section of `part`: its values, or what its absence means and the action that
    /// adds it.
    fn part(&mut self, ui: &mut egui::Ui, part: Part) {
        let Some(document) = self.session.active_document() else {
            return;
        };
        let entity = entity_of(&self.environment, part).and_then(|id| document.get_entity(id));
        match entity {
            Some(entity) if entity.has_component(part.component()) => {
                let rotation = world_rotation(document, entity.id);
                self.present(ui, part, entity.clone(), rotation);
            }
            other => missing::show(
                self.requests,
                ui,
                part,
                other,
                self.session.scene_editable(),
                self.environment.sky.is_some(),
            ),
        }
    }

    /// The section of a part that the scene has, on `entity`, whose rotation in the world is
    /// `rotation`.
    fn present(&mut self, ui: &mut egui::Ui, part: Part, entity: EntityData, rotation: Quat) {
        let session = self.session;
        let view = View::of(vec![entity], |name| session.component_type(name));
        let name = part.component();
        let Some(data) = view.shown.components.get(name) else {
            return;
        };
        let kind = session.component_type(name);
        let component = Component::new(&view, name, data, kind);
        let (icon, colour) = component_icon(name);
        let header = Header {
            icon,
            colour,
            title: part.title(),
            menu: Menu {
                reset: kind.is_some(),
                remove: part.removable(),
                ..Menu::default()
            },
            link: Some(&view.shown.name),
        };
        let mut fields = Fields::new(self.state, self.actions, session, &view);
        let choice = section(ui, &header, |ui| {
            rows(&component, &mut fields, ui, part, rotation);
            if matches!(part, Part::Sky | Part::Sun) {
                super::super::alignment::buttons(&mut fields, ui, name, view.shown.id);
            }
        });
        let entity = view.shown.id;
        match choice {
            Some(Choice::Select) => self.requests.push(Request::Select(entity)),
            Some(Choice::Reset) => {
                let Some(kind) = kind else { return };
                let data = ComponentData(kind.default.clone());
                let action = Action::ReplaceComponent(vec![entity], name.to_owned(), data);
                self.actions.push(action);
            }
            Some(Choice::Remove) => {
                let action = Action::RemoveComponent(vec![entity], name.to_owned());
                self.actions.push(action);
            }
            _ => {}
        }
    }
}

/// The rows of `part`, each as the Inspector draws the field: the sun's direction as the
/// elevation and the azimuth of where it stands, and only the distances of the fog that its
/// kind of falloff uses.
fn rows(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    part: Part,
    rotation: Quat,
) {
    let mut row = |key: &str, label: &str| component.row_named(fields, ui, key, label);
    match part {
        Part::Sky => {
            row("picture", "Picture");
            row("intensity", "Intensity");
            if component.data.get("picture").is_some_and(|v| v.is_string()) {
                row("illuminance", "Illuminance");
                row("rotation", "Rotation");
            } else {
                let indent = egui::Margin {
                    left: super::super::row::MARK_ROOM as i8,
                    ..egui::Margin::ZERO
                };
                egui::Frame::new().inner_margin(indent).show(ui, |ui| {
                    physical_sky(ui, fields.session);
                });
            }
        }
        Part::Sun => {
            sun_angles(component, fields, ui, rotation);
            let mut row = |key: &str, label: &str| component.row_named(fields, ui, key, label);
            row("intensity", "Illuminance");
            row("color", "Color");
            row("cast_shadows", "Shadows");
        }
        Part::AmbientLight => {
            row("color", "Color");
            row("intensity", "Intensity");
        }
        Part::BouncedLight => super::limited::bounced_light(component, fields, ui),
        Part::Fog => fog(component, &mut row),
        Part::Exposure => row("ev100", "EV100"),
        Part::Bloom => {
            row("strength", "Strength");
            row("width", "Width");
        }
        Part::Grade => super::slider::grade(component, fields, ui),
        Part::Film => super::slider::film(component, fields, ui),
        Part::Smoothing => {
            row("keep_thin_things", "Keep Thin Things");
            smoothing_note(ui, fields.session);
        }
    }
}

/// Says that the smoothing of the scene does nothing, if the project has no temporal smoothing.
fn smoothing_note(ui: &mut egui::Ui, session: &EditorSession) {
    if session.render_choices().smoothing == SmoothingChoice::Temporal {
        return;
    }
    let indent = egui::Margin {
        left: super::super::row::MARK_ROOM as i8,
        ..egui::Margin::ZERO
    };
    let note = "No effect: the smoothing of this project is not temporal.";
    egui::Frame::new().inner_margin(indent).show(ui, |ui| {
        let text = egui::RichText::new(note).color(tokens::TEXT_SECONDARY);
        ui.add(egui::Label::new(text).wrap());
    });
}

/// The rows of the fog, with the numbers that its kind of falloff reads.
fn fog(component: &Component<'_>, row: &mut impl FnMut(&str, &str)) {
    let mode = component.data.get("mode").and_then(|mode| mode.as_str());
    for (key, label) in fog_rows(mode) {
        row(key, &label);
    }
}

/// The fields of the fog that the inspector shows for a kind of falloff, with their labels.
/// The knots of a curve by distance (REQ-RND-159) have no rows: a scene file gives them.
fn fog_rows(mode: Option<&str>) -> Vec<(&'static str, String)> {
    let mut rows = vec![
        ("enabled", "Enabled".to_owned()),
        ("mode", "Falloff".to_owned()),
    ];
    let mut add = |key: &'static str| rows.push((key, words(key)));
    match mode {
        Some("Linear") => {
            add("start");
            add("end");
        }
        Some("Curve") => {}
        _ => {
            add("density");
            // The distance from the camera that these modes leave clear (REQ-RND-151).
            rows.push(("clear_distance", "Clear Up To".to_owned()));
        }
    }
    rows.push(("color", "Color".to_owned()));
    if mode != Some("Curve") {
        // A curve says all of the fog by distance; the height plays no part in it.
        rows.push(("height_falloff", "Height Falloff".to_owned()));
        rows.push(("base_height", "Base Height".to_owned()));
    }
    rows.push(("over_sky", "Over The Sky".to_owned()));
    rows
}

/// The elevation and the azimuth of the sun, in degrees, in the world: from the direction of
/// the light, turned by the rotation of its entity. A change writes the direction back in
/// the entity's own space.
fn sun_angles(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    rotation: Quat,
) {
    let own = component
        .data
        .get("direction")
        .and_then(|value| serde_json::from_value::<Vec3>(value.clone()).ok())
        .unwrap_or(Vec3::NEG_Y);
    let (elevation, azimuth) = angles_of_direction(rotation * own);
    let elevation_change = angle_row(fields, ui, "Elevation", elevation, -90.0..=90.0);
    let azimuth_change = angle_row(fields, ui, "Azimuth", azimuth, 0.0..=360.0);
    let (elevation, azimuth, drag) = match (elevation_change, azimuth_change) {
        (Some((elevation, drag)), _) => (elevation, azimuth, drag),
        (None, Some((azimuth, drag))) => (elevation, azimuth, drag),
        (None, None) => return,
    };
    let world = direction_from_angles(elevation, azimuth);
    let local = rotation.inverse() * world;
    let round = |x: f32| f64::from((x * DIRECTION_STEP).round() / DIRECTION_STEP);
    let value = json!([round(local.x), round(local.y), round(local.z)]);
    component.set(fields, "direction", value, drag);
}

/// A row of an angle in degrees named `label`, which takes values in `range`. Returns the new
/// angle and the drag it belongs to, if changed.
fn angle_row(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    label: &str,
    angle: f32,
    range: std::ops::RangeInclusive<f64>,
) -> Option<(f32, Option<Uuid>)> {
    let mut number = f64::from(angle);
    let spec = NumberSpec::new(Rate::DEGREES).range(range);
    let name = format!("Sun {label}");
    let (change, row) = fields.row(ui, label, false, |fields, ui| {
        with_unit(ui, "°", |ui| {
            fields.number_with(ui, &mut number, &spec, &name)
        })
    })?;
    let change = change.or_else(|| fields.drag_by(ui, &row.label, &mut number, &spec))?;
    #[allow(clippy::cast_possible_truncation)]
    Some((number as f32, change.drag))
}

/// Explain the same light selection as the game, before exposure (REQ-EDITOR-288).
fn physical_sky(ui: &mut egui::Ui, session: &EditorSession) {
    let Some(scene) = session.active_document() else {
        return;
    };
    let env = SceneEnvironment::of(scene);
    let label = |ui: &mut egui::Ui, text: &str| {
        ui.add(egui::Label::new(text).wrap());
    };
    label(ui, "Physical sky");
    label(ui, "Intensity scales the sky and its light.");
    if env.sun.is_some() {
        label(ui, "Lit by the Sun.");
        return;
    }
    label(ui, "No scene sun");
    if scene
        .spawned_entities()
        .iter()
        .any(|e| e.has_component("PointLight") || e.has_component("SpotLight"))
    {
        label(ui, "With lamps but no sun, the physical sky is dark.");
        return;
    }
    label(
        ui,
        "A fallback sun of π lux lights the sky. Brightness depends on exposure.",
    );
    let exposure = env
        .camera
        .and_then(|id| scene.get_entity(id))
        .and_then(|e| e.components.get("CameraExposure"))
        .and_then(|c| c.get("ev100"))
        .and_then(|v| v.as_f64());
    if exposure == Some(15.) {
        label(ui, "At EV100 15 the sky can look nearly black.");
    }
}

#[cfg(test)]
mod tests {
    use super::fog_rows;

    fn keys(mode: &str) -> Vec<&'static str> {
        let rows = fog_rows(Some(mode));
        rows.into_iter().map(|(key, _)| key).collect()
    }

    // REQ-RND-159, criterion 11
    #[test]
    fn req_rnd_159_the_fog_shows_the_rows_that_its_falloff_reads() {
        let heights = ["height_falloff", "base_height", "over_sky"];
        let exponential = ["enabled", "mode", "density", "clear_distance", "color"];
        assert_eq!(
            keys("Exponential"),
            [&exponential[..], &heights[..]].concat()
        );
        assert_eq!(keys("ExponentialSquared"), keys("Exponential"));
        let linear = ["enabled", "mode", "start", "end", "color"];
        assert_eq!(keys("Linear"), [&linear[..], &heights[..]].concat());
        assert_eq!(keys("Curve"), ["enabled", "mode", "color", "over_sky"]);
    }
}
