//! The page of a new project: a template, a name and a location (REQ-EDITOR-032,
//! REQ-EDITOR-203).

use std::path::{Path, PathBuf};

use egui::{pos2, vec2, Align2, FontId, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo};

use super::fit;
use crate::session::ProjectTemplate;
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The name the page suggests.
const DEFAULT_NAME: &str = "My Project";
/// The height of a template's card, in points.
const CARD_HEIGHT: f32 = 72.0;
/// The size of a template's icon, in points.
const CARD_ICON_SIZE: f32 = 28.0;
/// The width of the column of the fields' names, in points.
const LABEL_WIDTH: f32 = 72.0;
/// The width of the Browse button, in points.
const BROWSE_WIDTH: f32 = 92.0;

/// The templates, each with its icon, the colour of the icon, its name and what it gives.
const TEMPLATES: [(ProjectTemplate, char, egui::Color32, &str, &str); 2] = [
    (
        ProjectTemplate::Empty,
        icons::SCENE,
        tokens::KIND_SCENE,
        "Empty",
        "A scene with nothing in it",
    ),
    (
        ProjectTemplate::SunAndSky,
        icons::SKY,
        tokens::KIND_SKY,
        "Sun and Sky",
        "A sun, a sky, a camera and a floor",
    ),
];

/// What the page holds while the browser is open.
pub(crate) struct CreateForm {
    /// The name of the project, as typed.
    pub name: String,
    /// The folder in which the project folder is created, as typed.
    pub location: String,
    /// What the project starts with.
    pub template: ProjectTemplate,
    /// Why the project cannot be created, after the user pressed Create.
    pub error: Option<String>,
    /// The name field takes the keyboard's focus when the page is shown.
    pub focus_requested: bool,
}

impl CreateForm {
    /// A form with the suggested name, `location` and the template with a sun and a sky.
    pub fn new(location: &Path) -> Self {
        Self {
            name: DEFAULT_NAME.to_string(),
            location: location.display().to_string(),
            template: ProjectTemplate::SunAndSky,
            error: None,
            focus_requested: false,
        }
    }

    /// The location as a path.
    pub fn location_path(&self) -> PathBuf {
        PathBuf::from(self.location.trim())
    }
}

/// What the user did on the page.
pub(crate) enum CreateAction {
    /// Create the project.
    Create,
    /// Choose the location in a file dialog.
    Browse,
}

/// Draws the page in `rect`.
pub(super) fn show(ui: &mut Ui, rect: Rect, form: &mut CreateForm) -> Option<CreateAction> {
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(egui::Layout::top_down(egui::Align::Min));
    ui.scope_builder(builder, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_8;
        ui.label(egui::RichText::new("Template").color(tokens::TEXT_SECONDARY));
        templates(ui, form);
        ui.add_space(tokens::SPACE_16);
        let action = fields(ui, form);
        folder_line(ui, form);
        action
    })
    .inner
}

/// The cards of the templates, side by side; a click chooses one.
fn templates(ui: &mut Ui, form: &mut CreateForm) {
    let width = (ui.available_width() - tokens::SPACE_12) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_12;
        for (template, glyph, colour, name, about) in TEMPLATES {
            let (rect, _) = ui.allocate_exact_size(vec2(width, CARD_HEIGHT), Sense::hover());
            let chosen = form.template == template;
            if card(ui, rect, (glyph, colour, name, about), chosen) {
                form.template = template;
            }
        }
    });
}

/// A template's card. Returns whether it was clicked.
fn card(
    ui: &Ui,
    rect: Rect,
    (glyph, colour, name, about): (char, egui::Color32, &str, &str),
    chosen: bool,
) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("template", name)), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, name));
    let fill = if response.hovered() {
        tokens::BG_HOVER
    } else {
        tokens::BG_RAISED
    };
    let outline = if chosen || response.has_focus() {
        Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT)
    } else {
        Stroke::new(1.0, tokens::LINE_SUBTLE)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::RADIUS_MENU, fill);
    painter.rect_stroke(rect, tokens::RADIUS_MENU, outline, egui::StrokeKind::Inside);
    card_contents(painter, rect, (glyph, colour, name, about), chosen);
    response.clicked()
}

/// The icon, the name and what the template gives, and a tick when it is chosen.
fn card_contents(
    painter: &egui::Painter,
    rect: Rect,
    (glyph, colour, name, about): (char, egui::Color32, &str, &str),
    chosen: bool,
) {
    let icon_centre = pos2(
        rect.left() + tokens::SPACE_16 + CARD_ICON_SIZE / 2.0,
        rect.center().y,
    );
    painter.text(
        icon_centre,
        Align2::CENTER_CENTER,
        glyph,
        theme::icon_font(CARD_ICON_SIZE, false),
        colour,
    );
    let text_left = icon_centre.x + CARD_ICON_SIZE / 2.0 + tokens::SPACE_12;
    painter.text(
        pos2(text_left, rect.center().y - 1.0),
        Align2::LEFT_BOTTOM,
        name,
        FontId::new(theme::BODY_SIZE, theme::semibold()),
        tokens::TEXT_PRIMARY,
    );
    painter.text(
        pos2(text_left, rect.center().y + 3.0),
        Align2::LEFT_TOP,
        about,
        FontId::proportional(theme::SMALL_SIZE),
        tokens::TEXT_SECONDARY,
    );
    if chosen {
        let tick = pos2(
            rect.right() - tokens::SPACE_12 - 7.0,
            rect.top() + tokens::SPACE_12 + 7.0,
        );
        painter.text(
            tick,
            Align2::CENTER_CENTER,
            icons::SUCCESS,
            theme::icon_font(tokens::ICON_SIZE, true),
            tokens::ACCENT,
        );
    }
}

/// The name and the location, in a column of names. Enter in either creates the project.
fn fields(ui: &mut Ui, form: &mut CreateForm) -> Option<CreateAction> {
    let mut action = None;
    let field_width = ui.available_width() - LABEL_WIDTH;
    let name = labelled(ui, "Name", |ui| {
        let field = theme::TextField::new(&mut form.name).width(field_width);
        field.show(ui).accessible_name("Project name")
    });
    if !form.focus_requested {
        name.request_focus();
        form.focus_requested = true;
    }
    let location = labelled(ui, "Location", |ui| {
        let width = field_width - BROWSE_WIDTH - tokens::SPACE_8;
        let field = theme::TextField::new(&mut form.location)
            .width(width)
            .cut(theme::Cut::Middle);
        let field = field.show(ui).accessible_name("Project location");
        let least = vec2(BROWSE_WIDTH, tokens::FIELD_HEIGHT);
        if theme::field_button(ui, "Browse...", least).clicked() {
            action = Some(CreateAction::Browse);
        }
        field
    });
    let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
    if entered && (name.lost_focus() || location.lost_focus()) {
        action = Some(CreateAction::Create);
    }
    action
}

/// A row of the form: `name` in the column of names, then what `add` adds.
fn labelled<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            vec2(
                LABEL_WIDTH - ui.spacing().item_spacing.x,
                tokens::FIELD_HEIGHT,
            ),
            Sense::hover(),
        );
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(theme::BODY_SIZE),
            tokens::TEXT_SECONDARY,
        );
        add(ui)
    })
    .inner
}

/// The folder that Create makes, under the fields, cut in its middle to fit.
fn folder_line(ui: &mut Ui, form: &CreateForm) {
    let folder = Path::new(form.location.trim()).join(form.name.trim());
    let font = FontId::proportional(theme::SMALL_SIZE);
    let width = ui.available_width() - LABEL_WIDTH;
    let text = format!("Creates {}", folder.display());
    let shown = fit::middle_ellipsis(ui.painter(), &text, &font, width);
    ui.horizontal(|ui| {
        // Under the text of the fields, which sits inside their margin.
        ui.add_space(LABEL_WIDTH + tokens::SPACE_4);
        let label = egui::RichText::new(shown)
            .font(font)
            .color(tokens::TEXT_SECONDARY);
        ui.add(egui::Label::new(label).selectable(false))
            .on_hover_text(folder.display().to_string());
    });
}
