//! The New Project dialog: a name and a location.

use std::path::{Path, PathBuf};

/// The width of the dialog's content, in points.
const WIDTH: f32 = 480.0;
/// The name the dialog suggests, as in the old interface.
const DEFAULT_NAME: &str = "My Project";

/// What the New Project dialog holds while it is open.
pub(super) struct CreateForm {
    /// The name of the project, as typed.
    pub name: String,
    /// The folder in which the project folder is created, as typed.
    pub location: String,
    /// Why the project cannot be created, after the user pressed Create.
    pub error: Option<String>,
    /// The name field takes the keyboard focus on the first frame.
    focus_requested: bool,
}

impl CreateForm {
    /// A form with the suggested name and `location`.
    pub fn new(location: &Path) -> Self {
        Self {
            name: DEFAULT_NAME.to_string(),
            location: location.display().to_string(),
            error: None,
            focus_requested: false,
        }
    }

    /// The location as a path.
    pub fn location_path(&self) -> PathBuf {
        PathBuf::from(self.location.trim())
    }
}

/// What the user did in the New Project dialog.
pub(super) enum CreateAction {
    /// Create the project.
    Create,
    /// Choose the location in a file dialog.
    Browse,
    /// Close the dialog.
    Cancel,
}

/// Draws the New Project dialog over the editor.
pub(super) fn show(ctx: &egui::Context, form: &mut CreateForm) -> Option<CreateAction> {
    let mut action = None;
    let modal = egui::Modal::new(egui::Id::unique("create_project")).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.heading("New Project");
        ui.add_space(4.0);
        egui::Grid::new("create_project_fields")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| fields(ui, form, &mut action));
        let folder = Path::new(form.location.trim()).join(form.name.trim());
        ui.weak(format!("The project folder: {}", folder.display()));
        if let Some(error) = &form.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Create").clicked() {
                action = Some(CreateAction::Create);
            }
            if ui.button("Cancel").clicked() {
                action = Some(CreateAction::Cancel);
            }
        });
    });
    if action.is_none() && modal.should_close() {
        action = Some(CreateAction::Cancel);
    }
    action
}

/// The name and location fields. Enter in either field creates the project.
fn fields(ui: &mut egui::Ui, form: &mut CreateForm, action: &mut Option<CreateAction>) {
    ui.label("Name");
    let name = egui::TextEdit::singleline(&mut form.name).desired_width(WIDTH - 140.0);
    let name = ui.add(name).accessible_name("Project name");
    if !form.focus_requested {
        name.request_focus();
        form.focus_requested = true;
    }
    ui.end_row();

    ui.label("Location");
    let location = ui.horizontal(|ui| {
        let field = egui::TextEdit::singleline(&mut form.location).desired_width(WIDTH - 220.0);
        let field = ui.add(field).accessible_name("Project location");
        if ui.button("Browse...").clicked() {
            *action = Some(CreateAction::Browse);
        }
        field
    });
    ui.end_row();

    let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
    if entered && (name.lost_focus() || location.inner.lost_focus()) {
        *action = Some(CreateAction::Create);
    }
}
