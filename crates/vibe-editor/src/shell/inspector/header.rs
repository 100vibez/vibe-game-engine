//! The header of the Inspector (REQ-EDITOR-125): for one entity its Enabled box, the icon of
//! its kind, its name over the width of the pane, its kind (its id in the tooltip), and its tags as
//! chips; for several, their count. Under it the search of properties, when there is more
//! than one section (REQ-EDITOR-123).

use std::collections::BTreeSet;
use std::sync::OnceLock;

use vibe_scene::EntityData;

use super::several::{View, ENABLED};
use super::words::words;
use super::{tags, Action, Fields, TextTarget};
use crate::shell::hierarchy::{CHARACTERS, COLLIDERS};
use crate::shell::icons;
use crate::shell::theme::check_box;
use crate::shell::theme::{self, tokens};

/// The size of the icon of the kind of the entity.
const KIND_ICON_SIZE: f32 = 16.0;
/// The size of the icon in the search field.
const SEARCH_ICON_SIZE: f32 = 13.0;

/// Draws the header of the selection.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, view: &View) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: tokens::PANE_MARGIN_X as i8,
            right: tokens::PANE_MARGIN_X as i8,
            top: tokens::SPACE_8 as i8,
            bottom: tokens::SPACE_8 as i8,
        })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = tokens::SPACE_4;
            title_row(fields, ui, view);
            if !view.is_several() {
                tags::show(fields, ui, &view.shown);
            }
            if view.shown.components.len() + 1 > 1 {
                search(fields, ui);
            }
        });
}

/// The Enabled box, the icon of the kind and the name, or the count of several; under it,
/// the kind and the short id.
fn title_row(fields: &mut Fields<'_>, ui: &mut egui::Ui, view: &View) {
    let entity = &view.shown;
    let (icon, colour, kind) = if view.is_several() {
        (icons::EMPTY, tokens::TEXT_SECONDARY, "Entities".to_owned())
    } else {
        kind_of(entity)
    };
    ui.horizontal(|ui| {
        ui.set_min_height(tokens::ROW_HEIGHT);
        ui.spacing_mut().item_spacing.x = tokens::SPACE_6;
        let mut enabled = entity.enabled;
        let mixed = view.is_several() && fields.mixed.within(&[ENABLED]);
        if check_box(ui, &mut enabled, "Enabled", mixed).changed() {
            fields
                .actions
                .push(Action::SetEnabled(fields.targets.clone(), enabled));
        }
        ui.label(
            egui::RichText::new(icon)
                .font(theme::icon_font(KIND_ICON_SIZE, false))
                .color(colour),
        );
        if view.is_several() {
            let count = format!("{} entities selected", view.entities.len());
            let count = egui::RichText::new(count).text_style(theme::section());
            ui.add(egui::Label::new(count).truncate());
        } else {
            name_field(fields, ui, entity);
        }
    });
    let detail = if view.is_several() {
        let shared = view.shown.components.len();
        format!("{shared} shared components")
    } else {
        kind.clone()
    };
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_24 + tokens::SPACE_16 - tokens::SPACE_2);
        let detail_line = small_line(ui, &detail);
        // The id is in the tooltip: in the row it would make every picture of the pane
        // differ from run to run. The kind may be the name of a component, which is also
        // the title of its section: it is named as a kind.
        if !view.is_several() {
            detail_line.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Kind {kind}"))
            });
            detail_line.on_hover_text(format!("Id {}", entity.id));
        } else {
            detail_line.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &detail));
        }
    });
}

/// A line of small text in `text.disabled` over the rest of the row, cut with an ellipsis.
fn small_line(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let font = egui::FontId::proportional(theme::SMALL_SIZE);
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), font, tokens::TEXT_DISABLED);
    job.wrap = egui::text::TextWrapping::truncate_at_width(ui.available_width());
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    ui.painter().galley(rect.min, galley, tokens::TEXT_DISABLED);
    response
}

/// The name of the one entity, as a field over the rest of the row.
fn name_field(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    // The name field keeps one id for every entity, so that a name being typed is still
    // applied to its entity when a click selects another one.
    let id = ui.make_persistent_id("inspector_name");
    fields
        .text_field(ui, id, &entity.name, TextTarget::Name(entity.id))
        .accessible_name("Name");
}

/// The icon of the kind of an entity, its colour and its name, from its components. A
/// component of the game names an entity that the engine's components give no kind of its
/// own (REQ-EDITOR-214).
pub(super) fn kind_of(entity: &EntityData) -> (char, egui::Color32, String) {
    let (icon, colour, kind) = engine_kind(entity);
    if !matches!(
        kind,
        "Mesh" | "Sprite" | "Tile Layer" | "Collider" | "Empty" | "Entity"
    ) {
        return (icon, colour, kind.to_owned());
    }
    let mut game = entity
        .components
        .keys()
        .filter(|name| is_game_component(name));
    match game.next() {
        Some(name) => (icon, colour, words(name)),
        None => (icon, colour, kind.to_owned()),
    }
}

/// The kind of an entity by the components of the engine, in the order of the Hierarchy's
/// kinds. A character and a collider of 2D have the kinds of 3D.
fn engine_kind(entity: &EntityData) -> (char, egui::Color32, &'static str) {
    let has = |name: &str| entity.components.contains_key(name);
    let any = |names: &[&str]| names.iter().any(|name| has(name));
    if has("Camera") {
        (icons::CAMERA, tokens::KIND_CAMERA, "Camera")
    } else if has("DirectionalLight") {
        (icons::DIRECTIONAL_LIGHT, tokens::KIND_LIGHT, "Light")
    } else if has("PointLight") {
        (icons::POINT_LIGHT, tokens::KIND_LIGHT, "Light")
    } else if has("SpotLight") {
        (icons::SPOT_LIGHT, tokens::KIND_LIGHT, "Light")
    } else if has("Skybox") {
        (icons::SKY, tokens::KIND_SKY, "Sky")
    } else if any(&CHARACTERS) {
        (icons::CHARACTER, tokens::KIND_CHARACTER, "Character")
    } else if has("Mesh") {
        (icons::MESH, tokens::KIND_MESH, "Mesh")
    } else if has("Sprite") {
        (icons::TEXTURE, tokens::KIND_TEXTURE, "Sprite")
    } else if has("TileLayer") {
        (icons::TILE_LAYER, tokens::KIND_TEXTURE, "Tile Layer")
    } else if any(&COLLIDERS) {
        (icons::COLLIDER, tokens::STATE_SUCCESS, "Collider")
    } else if entity.components.is_empty() {
        (icons::EMPTY, tokens::KIND_OTHER, "Empty")
    } else {
        (icons::SCRIPT, tokens::TEXT_SECONDARY, "Entity")
    }
}

/// Whether the component `name` is not one that the engine registers: one of the game.
fn is_game_component(name: &str) -> bool {
    static ENGINE: OnceLock<BTreeSet<String>> = OnceLock::new();
    let engine = ENGINE.get_or_init(|| {
        let registry = crate::session::engine_registry();
        registry.registered_names().map(str::to_owned).collect()
    });
    !engine.contains(name)
}

/// The search of properties: a field with the icon of search, over the width of the pane.
fn search(fields: &mut Fields<'_>, ui: &mut egui::Ui) {
    let field = egui::TextEdit::singleline(&mut fields.state.search)
        .hint_text("Search properties")
        .desired_width(f32::INFINITY)
        .min_size(egui::vec2(0.0, tokens::FIELD_HEIGHT))
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin {
            left: (tokens::SPACE_24) as i8,
            right: tokens::SPACE_6 as i8,
            top: tokens::SPACE_2 as i8,
            bottom: tokens::SPACE_2 as i8,
        });
    let response = ui.add(field).accessible_name("Search properties");
    ui.painter().text(
        egui::pos2(
            response.rect.left() + tokens::SPACE_8,
            response.rect.center().y,
        ),
        egui::Align2::LEFT_CENTER,
        icons::SEARCH,
        theme::icon_font(SEARCH_ICON_SIZE, false),
        tokens::TEXT_SECONDARY,
    );
    if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        fields.state.search.clear();
    }
}
