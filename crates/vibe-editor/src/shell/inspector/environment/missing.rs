//! A part of the environment that the scene lacks (REQ-EDITOR-271): its section says what
//! the scene does without it and has a button that adds it in the right place.

use vibe_scene::EntityData;

use super::super::components::component_icon;
use super::super::section::{section, Choice, Header, Menu};
use super::parts::Part;
use super::Request;
use crate::session::SceneSetting;
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The section of `part`, which the scene lacks. `camera` is the active camera, for the
/// exposure, which belongs to it.
pub(super) fn show(
    requests: &mut Vec<Request>,
    ui: &mut egui::Ui,
    part: Part,
    camera: Option<&EntityData>,
    editable: bool,
    has_sky: bool,
) {
    let camera = camera.filter(|_| part == Part::Exposure);
    let (icon, colour) = component_icon(part.component());
    let header = Header {
        icon,
        colour,
        title: part.title(),
        menu: Menu::default(),
        link: camera.map(|camera| camera.name.as_str()),
    };
    let (hint, action) = what_is_missing(part, camera.is_some());
    let choice = section(ui, &header, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
        // In line with the names of the rows of the sections that have values.
        let indent = egui::Margin {
            left: super::super::row::MARK_ROOM as i8,
            ..egui::Margin::ZERO
        };
        egui::Frame::new().inner_margin(indent).show(ui, |ui| {
            body(ui, hint, action, requests);
            if matches!(part, Part::Sky | Part::Sun) {
                super::super::alignment::disabled(ui, missing_reason(editable, has_sky));
            }
        });
    });
    if let (Some(Choice::Select), Some(camera)) = (choice, camera) {
        requests.push(Request::Select(camera.id));
    }
}

fn missing_reason(editable: bool, has_sky: bool) -> &'static str {
    if !editable {
        "Scene editing is locked"
    } else if !has_sky {
        "Add a sky to the scene"
    } else {
        "Add a sun to the scene"
    }
}

/// What the scene does without a part, and the button that adds it.
fn body(
    ui: &mut egui::Ui,
    hint: &str,
    action: Option<(&str, Request)>,
    requests: &mut Vec<Request>,
) {
    let text = egui::RichText::new(hint).color(tokens::TEXT_SECONDARY);
    ui.add(egui::Label::new(text).wrap());
    let Some((label, request)) = action else {
        return;
    };
    if add_button(ui, label).clicked() {
        requests.push(request);
    }
}

/// The button that adds a setting of the scene.
fn add(label: &'static str, setting: SceneSetting) -> Option<(&'static str, Request)> {
    Some((label, Request::AddSetting(setting)))
}

/// What the scene does without `part`, and the button that adds it with what it does: none
/// for an exposure without a camera to carry it.
fn what_is_missing(
    part: Part,
    has_camera: bool,
) -> (&'static str, Option<(&'static str, Request)>) {
    match part {
        Part::Sky => (
            "No sky: no light comes from above, and a game shows nothing behind the scene.",
            Some(("Add Sky", Request::AddSky)),
        ),
        Part::Sun => (
            "Add a directional light to control the sun.",
            Some(("Add Sun", Request::AddSun)),
        ),
        Part::AmbientLight => (
            "The scene has the default: white light of 0.1 cd/m² from every direction.",
            add("Add Ambient Light", SceneSetting::AmbientLight),
        ),
        Part::Fog => (
            "No fog: the air is clear at every distance.",
            add("Add Fog", SceneSetting::Fog),
        ),
        Part::Exposure if has_camera => (
            "The camera shows light as it is, without exposure: a sunlit scene is white.",
            Some(("Add Exposure", Request::AddExposure)),
        ),
        Part::Exposure => (
            "Exposure belongs to the active camera, and the scene has none.",
            None,
        ),
        Part::Bloom => (
            "The default, if the project has bloom: 20 % of the light, 4.5 % of the height wide.",
            add("Add Bloom", SceneSetting::Bloom),
        ),
        Part::Grade => (
            "No grading: the colors are those of the light.",
            add("Add Color Grading", SceneSetting::Grade),
        ),
        Part::BouncedLight => (
            "The default, or in a game what its program has set: bounced light changes a part of the picture by at most 2 of 255 in a frame. It is measured 40 times before a game shows the scene; the Viewport does not wait.",
            add("Add Bounced Light", SceneSetting::BouncedLight),
        ),
        Part::Smoothing => (
            "As the project says: with temporal smoothing, things thinner than a pixel stay calm if \"Keep thin things\" is on.",
            add("Add Smoothing", SceneSetting::Smoothing),
        ),
        Part::Film => (
            "No film grain and no vignette.",
            add("Add Film Grain and Vignette", SceneSetting::Film),
        ),
    }
}

/// A button with the icon of adding and `label`, as wide as its text.
fn add_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let mut job = egui::text::LayoutJob::default();
    let icon = egui::TextFormat {
        font_id: theme::icon_font(tokens::ICON_SIZE_SMALL, false),
        color: tokens::TEXT_SECONDARY,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(&icons::ADD.to_string(), 0.0, icon);
    let text = egui::TextFormat {
        font_id: egui::FontId::proportional(theme::BODY_SIZE),
        color: tokens::TEXT_PRIMARY,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(label, tokens::SPACE_6, text);
    let button = egui::Button::new(job)
        .min_size(egui::vec2(0.0, tokens::ROW_HEIGHT))
        .fill(tokens::BG_RAISED);
    ui.add(button).accessible_name(label)
}
