//! The Project Settings window: the render settings of the open project (REQ-EDITOR-096,
//! ADR-0045).
//!
//! Each change is in the next picture of the viewport and written to the project's file at
//! once. The window has the look of the other windows of the editor; it is themed with them.

use vibe_engine::renderer::{
    ExposureChoice, IndirectLight, Quality, RenderChoices, SmoothingChoice, Surface, Tonemapping,
    Transparent,
};

use crate::session::{EditorSession, RenderSource};

use super::EditorShell;

const QUALITIES: [(Quality, &str); 5] = [
    (Quality::Off, "Off"),
    (Quality::Low, "Low"),
    (Quality::Medium, "Medium"),
    (Quality::High, "High"),
    (Quality::Ultra, "Ultra"),
];

const SURFACES: [(Surface, &str); 3] = [
    (Surface::Deferred, "Deferred"),
    (Surface::Forward, "Forward"),
    (Surface::None, "None (2D)"),
];

const INDIRECT: [(IndirectLight, &str); 2] = [
    (IndirectLight::SkyOnly, "Sky only"),
    (IndirectLight::Probes, "Probes (bounced light)"),
];

const SMOOTHING: [(SmoothingChoice, &str); 3] = [
    (SmoothingChoice::Off, "Off"),
    (SmoothingChoice::Fast, "Fast (FXAA)"),
    (SmoothingChoice::Temporal, "Temporal (TAA)"),
];

const EXPOSURE: [(ExposureChoice, &str); 2] = [
    (ExposureChoice::Fixed, "Fixed (camera)"),
    (ExposureChoice::Adapting, "Adapting"),
];

const CURVES: [(Tonemapping, &str); 5] = [
    (Tonemapping::None, "None"),
    (Tonemapping::Reinhard, "Reinhard"),
    (Tonemapping::ACES, "ACES"),
    (Tonemapping::Filmic, "Filmic"),
    (Tonemapping::AgX, "AgX"),
];

impl EditorShell {
    /// Shows the Project Settings window, while a project is open.
    pub fn show_project_settings(&mut self) {
        self.project_settings_open = self.session.project.is_some();
    }

    /// Draws the Project Settings window when it is open, and writes a change of the
    /// settings to the project.
    pub(super) fn project_settings_ui(&mut self, ctx: &egui::Context) {
        if self.session.project.is_none() {
            self.project_settings_open = false;
        }
        if !self.project_settings_open {
            return;
        }
        let mut open = true;
        let mut choices = self.session.render_choices().clone();
        // Beside the Viewport's picture, under the menu bar, so that a change can be seen.
        let place = ctx.content_rect().left_top() + egui::vec2(24.0, 72.0);
        egui::Window::new("Project Settings")
            .default_pos(place)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| rendering_section(ui, &self.session, &mut choices));
        self.project_settings_open = open;
        if &choices != self.session.render_choices() {
            self.session.set_render_choices(choices);
        }
    }
}

/// The render settings: where they are kept, a row for each choice, and what the viewport
/// cannot draw.
fn rendering_section(ui: &mut egui::Ui, session: &EditorSession, choices: &mut RenderChoices) {
    ui.heading("Rendering");
    ui.label(file_text(session));
    ui.add_space(4.0);
    egui::Grid::new("render_choices")
        .num_columns(2)
        .spacing([16.0, 6.0])
        .show(ui, |ui| choice_rows(ui, choices));
    if let Err(error) = choices.config().validate() {
        let colour = ui.visuals().warn_fg_color;
        ui.colored_label(colour, format!("The renderer refuses this frame: {error}"));
    }
    ui.add_space(4.0);
    let note = "The game and the viewport draw with these settings. Features that a game \
                adds in code are not drawn in the viewport.";
    ui.add(egui::Label::new(egui::RichText::new(note).weak()).wrap());
}

fn choice_rows(ui: &mut egui::Ui, choices: &mut RenderChoices) {
    pick(ui, "Surface", &mut choices.surface, &SURFACES);
    if choices.surface == Surface::None {
        ui.label("Background");
        ui.color_edit_button_srgb(&mut choices.background);
        ui.end_row();
    }
    pick(ui, "Sun shadows", &mut choices.sun_shadows, &QUALITIES);
    pick(ui, "Lamp shadows", &mut choices.lamp_shadows, &QUALITIES);
    pick(ui, "Indirect light", &mut choices.indirect_light, &INDIRECT);
    pick(
        ui,
        "Ambient occlusion",
        &mut choices.ambient_occlusion,
        &QUALITIES,
    );
    switch(ui, "Contact shadows", &mut choices.contact_shadows);
    pick(ui, "Reflections", &mut choices.reflections, &QUALITIES);
    let mut transparent = choices.transparent == Transparent::SortedBlended;
    switch(ui, "Transparent objects", &mut transparent);
    choices.transparent = if transparent {
        Transparent::SortedBlended
    } else {
        Transparent::None
    };
    switch(ui, "Aerial perspective", &mut choices.aerial_perspective);
    pick(ui, "Smoothing", &mut choices.smoothing, &SMOOTHING);
    pick(ui, "Exposure", &mut choices.exposure, &EXPOSURE);
    switch(ui, "Bloom", &mut choices.bloom);
    pick(ui, "Tone mapping", &mut choices.tonemapping, &CURVES);
}

/// Where the settings are kept, against the folder of the project.
fn file_text(session: &EditorSession) -> String {
    let file = session.rendering_file().unwrap_or_default();
    let root = session.asset_folder();
    let shown = file
        .strip_prefix(&root)
        .unwrap_or(&file)
        .display()
        .to_string();
    match session.render_source() {
        RenderSource::Missing => {
            format!("{shown} is not there yet: a change makes it. Until then the engine's defaults apply.")
        }
        RenderSource::Unreadable(reason) => {
            format!("{shown} cannot be read ({reason}). A change writes it again.")
        }
        RenderSource::File | RenderSource::NoProject => format!("Saved in {shown}"),
    }
}

/// A row with a list of choices, named `name` for the screen reader too.
fn pick<T: Copy + PartialEq>(ui: &mut egui::Ui, name: &str, value: &mut T, options: &[(T, &str)]) {
    ui.label(name);
    let current = options.iter().find(|(option, _)| option == value);
    let shown = current.map_or("?", |(_, text)| *text);
    let list = egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (option, text) in options {
                ui.selectable_value(value, *option, *text);
            }
        });
    list.response.accessible_name(name);
    ui.end_row();
}

/// A row with a box that is ticked when the effect is on.
fn switch(ui: &mut egui::Ui, name: &str, on: &mut bool) {
    ui.label(name);
    ui.checkbox(on, "").accessible_name(name);
    ui.end_row();
}
