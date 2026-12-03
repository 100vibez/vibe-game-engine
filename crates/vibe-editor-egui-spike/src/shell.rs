//! The editor shell: menu bar, docked panes, hierarchy, inspector, viewport.
//!
//! Nothing here touches a window or the GPU. The shell draws into an
//! `egui::Ui` and reads and changes an [`OpenScene`], so tests drive it
//! headless.

use egui_tiles::{Behavior, TileId, Tiles, Tree, UiResponse};
use uuid::Uuid;

use crate::commands::{CreateEntityCommand, DeleteEntityCommand};
use crate::scene::OpenScene;
use crate::viewport::OrbitCamera;

/// A docked pane of the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Hierarchy,
    Viewport,
    Inspector,
    Console,
}

/// What the viewport pane needs from, and reports to, the GPU side.
#[derive(Default)]
pub struct ViewportLink {
    /// Texture holding the rendered scene, if a renderer is attached.
    pub texture: Option<egui::TextureId>,
    /// Size of the pane in physical pixels, as of the last frame.
    pub size_px: [u32; 2],
}

/// Editor state plus the layout of its panes.
pub struct EditorShell {
    pub scene: OpenScene,
    pub camera: OrbitCamera,
    pub viewport: ViewportLink,
    pub log: Vec<String>,
    tree: Tree<Pane>,
}

impl EditorShell {
    /// A shell around `scene`, with the default layout.
    pub fn new(scene: OpenScene) -> Self {
        let mut tiles = Tiles::default();
        let hierarchy = tiles.insert_pane(Pane::Hierarchy);
        let viewport = tiles.insert_pane(Pane::Viewport);
        let console = tiles.insert_pane(Pane::Console);
        let inspector = tiles.insert_pane(Pane::Inspector);
        let centre = tiles.insert_vertical_tile(vec![viewport, console]);
        let root = tiles.insert_horizontal_tile(vec![hierarchy, centre, inspector]);
        Self {
            scene,
            camera: OrbitCamera::new(),
            viewport: ViewportLink::default(),
            log: vec!["Editor started".to_owned()],
            tree: Tree::new(egui::Id::unique("editor_tree"), root, tiles),
        }
    }

    /// A shell with a small scene: a cube, a sphere and a child of the cube.
    pub fn with_demo_scene() -> Self {
        let mut scene = OpenScene::new_untitled("Demo");
        let doc = scene.document_mut();
        let cube = doc.create_entity("Cube");
        doc.create_entity("Sphere");
        doc.create_child_entity(cube, "Cube Child");
        Self::new(scene)
    }

    /// Draws the whole editor into `ui`.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menu_bar").show(ui, |ui| self.menu_bar(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            let mut behavior = PaneBehavior {
                scene: &mut self.scene,
                camera: &mut self.camera,
                viewport: &mut self.viewport,
                log: &mut self.log,
            };
            self.tree.ui(&mut behavior, ui);
        });
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Edit", |ui| {
                let undo = egui::Button::new("Undo");
                if ui.add_enabled(self.scene.can_undo(), undo).clicked() {
                    self.scene.undo();
                    self.log.push("Undo".to_owned());
                }
                let redo = egui::Button::new("Redo");
                if ui.add_enabled(self.scene.can_redo(), redo).clicked() {
                    self.scene.redo();
                    self.log.push("Redo".to_owned());
                }
            });
            ui.menu_button("Entity", |ui| {
                if ui.button("Create Empty").clicked() {
                    let command = CreateEntityCommand::new("Empty".to_owned());
                    self.scene.execute_command(Box::new(command));
                    self.log.push("Created entity".to_owned());
                }
            });
        });
    }
}

struct PaneBehavior<'a> {
    scene: &'a mut OpenScene,
    camera: &'a mut OrbitCamera,
    viewport: &'a mut ViewportLink,
    log: &'a mut Vec<String>,
}

impl Behavior<Pane> for PaneBehavior<'_> {
    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        format!("{pane:?}").into()
    }

    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        match pane {
            Pane::Hierarchy => self.hierarchy(ui),
            Pane::Viewport => self.viewport(ui),
            Pane::Inspector => self.inspector(ui),
            Pane::Console => self.console(ui),
        }
        UiResponse::None
    }
}

impl PaneBehavior<'_> {
    fn hierarchy(&mut self, ui: &mut egui::Ui) {
        ui.heading("Hierarchy");
        let roots: Vec<Uuid> = self
            .scene
            .document()
            .root_entities()
            .map(|e| e.id)
            .collect();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for id in roots {
                self.hierarchy_row(ui, id, 0);
            }
        });
    }

    fn hierarchy_row(&mut self, ui: &mut egui::Ui, id: Uuid, depth: usize) {
        let Some(entity) = self.scene.document().get_entity(id) else {
            return;
        };
        let name = entity.name.clone();
        let children: Vec<Uuid> = self
            .scene
            .document()
            .children_of(id)
            .map(|e| e.id)
            .collect();
        ui.horizontal(|ui| {
            ui.add_space(16.0 * depth as f32);
            if ui
                .selectable_label(self.scene.is_selected(id), name)
                .clicked()
            {
                self.scene.set_selection(vec![id]);
            }
        });
        for child in children {
            self.hierarchy_row(ui, child, depth + 1);
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Inspector");
        let Some(&id) = self.scene.selection().first() else {
            ui.label("Nothing selected");
            return;
        };
        let Some(entity) = self.scene.document().get_entity(id) else {
            return;
        };
        let name = entity.name.clone();
        let position = entity.transform.position;
        ui.label(format!("Selected: {name}"));
        ui.label(format!(
            "Position: {:.2}, {:.2}, {:.2}",
            position.x, position.y, position.z
        ));
        if ui.button("Delete Entity").clicked() {
            let command = DeleteEntityCommand::new(id, &name);
            self.scene.execute_command(Box::new(command));
            self.scene.clear_selection();
            self.log.push(format!("Deleted {name}"));
        }
    }

    fn console(&mut self, ui: &mut egui::Ui) {
        ui.heading("Console");
        egui::ScrollArea::vertical().show(ui, |ui| {
            for line in self.log.iter() {
                ui.label(line);
            }
        });
    }

    fn viewport(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let scale = ui.ctx().pixels_per_point();
        self.viewport.size_px = [
            (rect.width() * scale).round().max(1.0) as u32,
            (rect.height() * scale).round().max(1.0) as u32,
        ];
        let response = ui.allocate_rect(rect, egui::Sense::drag());
        match self.viewport.texture {
            Some(texture) => {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
            }
            None => {
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_gray(24));
            }
        }
        if response.dragged() {
            let delta = response.drag_delta();
            self.camera.orbit(delta.x, delta.y, 0.01);
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.camera.zoom(scroll, 0.01);
            }
        }
    }
}
