//! REQ-EDITOR-286. Keep the chooser tied to the candidates it opened on.
use egui::{vec2, Button, Context, Id, Key, Modal, Modifiers, Response, ScrollArea, Ui};
use uuid::Uuid;

use super::{layout::Badge, Marker};
use crate::session::EditorSession;
use crate::shell::hierarchy::Kind;

#[derive(Default)]
pub(in crate::shell) struct Chooser {
    available: bool,
    requested: bool,
    shown: bool,
    restore: Option<Id>,
    list: Option<List>,
}

#[derive(PartialEq)]
struct Row {
    entity: Uuid,
    label: String,
    locked: bool,
    selected: bool,
    centre: egui::Pos2,
}

struct List {
    tab: u64,
    rows: Vec<Row>,
    badge: Option<Badge>,
    focus: Option<usize>,
    context: bool,
    opener: Id,
    scroll: bool,
}

enum Action {
    Cancel,
    Choose(usize, bool),
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Camera => "Camera",
        Kind::Sun => "Sun",
        Kind::Lamp => "Lamp",
        Kind::Spot => "Spot light",
        Kind::Ambient => "Ambient light",
        Kind::Sky => "Sky",
        Kind::Probe => "Probe",
        Kind::Sound => "Sound",
        Kind::Character => "Character",
        Kind::Trigger => "Trigger",
        Kind::Scene => "Scene",
        Kind::Mesh => "Mesh",
        Kind::Sprite => "Sprite",
        Kind::TileLayer => "Tile layer",
        Kind::Game { .. } => "Game component",
        Kind::Collider => "Collider",
        Kind::Empty => "Empty",
    }
}

fn ancestry(doc: &vibe_scene::SceneDocument, data: &vibe_scene::EntityData) -> String {
    let mut path = vec![data.name.as_str()];
    let mut parent = data.parent;
    while let Some(p) = parent.and_then(|id| doc.get_entity(id)) {
        if path.len() >= doc.entities.len() {
            break;
        }
        path.push(&p.name);
        parent = p.parent;
    }
    path.reverse();
    path.join(" / ")
}

fn rows(items: &[Marker], badge: Option<&Badge>, session: &EditorSession) -> Vec<Row> {
    let Some(doc) = session.active_document() else {
        return vec![];
    };
    let mut result = Vec::new();
    for (index, m) in items.iter().enumerate() {
        if badge.is_some_and(|b| b.members.binary_search(&index).is_err()) {
            continue;
        }
        let entity = m.drawn.entity;
        let Some(data) = doc.get_entity(entity) else {
            continue;
        };
        let kind = kind_name(m.kind);
        let locked = !session.is_selectable_in_viewport(entity);
        let state = if locked { "Locked" } else { "Unlocked" };
        let selection = if m.selected {
            "Selected"
        } else {
            "Not selected"
        };
        let label = format!(
            "{} · {kind} · #{} · {selection} · {state}",
            ancestry(doc, data),
            doc.entities
                .iter()
                .position(|e| e.id == entity)
                .expect("candidate is in the scene")
                + 1
        );
        result.push(Row {
            entity,
            label,
            locked,
            selected: m.selected,
            centre: m.drawn.centre,
        });
    }
    result
}

impl Chooser {
    pub(in crate::shell) fn active(&self) -> bool {
        self.list.is_some()
    }

    pub(in crate::shell) fn window_item(&mut self, ui: &mut Ui, editing: bool) {
        let button = Button::new("Viewport markers").shortcut_text("F8");
        if ui.add_enabled(editing && self.available, button).clicked() {
            self.requested = true;
            ui.close();
        }
    }

    pub(in crate::shell) fn begin(&mut self, ctx: &Context, editing: bool) {
        self.shown = false;
        if !editing {
            *self = Self::default();
        } else if !self.active()
            && !ctx.text_edit_focused()
            && !egui::Popup::is_any_open(ctx)
            && !ctx.input(|i| i.pointer.any_down())
        {
            self.requested = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F8));
        }
    }

    pub(in crate::shell) fn finish(&mut self) {
        if !self.shown {
            *self = Self::default();
        }
    }

    /// Return true when the list owns the gesture, including the frame that closes it.
    pub(super) fn interact(
        &mut self,
        pane: &Response,
        items: &[Marker],
        badges: &[Badge],
        session: &mut EditorSession,
        allow_click: bool,
        menu: &mut super::super::menu::MenuState,
    ) -> bool {
        // The modal owns focus until its closing pass has ended.
        if let Some(id) = self.restore.take() {
            let exists = badges.iter().any(|b| b.id(pane.id, items) == id);
            pane.ctx
                .memory_mut(|m| m.request_focus(if exists { id } else { pane.id }));
            pane.ctx.request_repaint();
        }
        self.shown = true;
        self.available = !items.is_empty() && pane.rect.is_positive();
        let request = std::mem::take(&mut self.requested);
        if let Some(mut list) = self.list.take() {
            let valid = self.available && list.valid(items, badges, session);
            let result = if valid {
                list.show(&pane.ctx)
            } else {
                Some(Action::Cancel)
            };
            if let Some(action) = result {
                self.restore = Some(list.opener);
                pane.ctx.request_repaint();
                list.finish(action, pane, session, menu);
            } else {
                self.list = Some(list);
            }
            return true;
        }
        if !self.available {
            return false;
        }
        let target = clicked_badge(pane, items, badges, session, allow_click && !request);
        if !request && target.is_none() {
            return false;
        }
        let Some(scene) = session.scenes.active_scene() else {
            return false;
        };
        let rows = rows(items, target, session);
        let focus = rows.iter().position(|row| !row.locked);
        let opener = target.map_or(pane.id, |b| b.id(pane.id, items));
        self.list = Some(List {
            tab: scene.tab_id(),
            rows,
            badge: target.cloned(),
            focus,
            context: !request && pane.secondary_clicked(),
            opener,
            scroll: true,
        });
        pane.ctx.request_repaint();
        true
    }
}

impl List {
    fn valid(&self, items: &[Marker], badges: &[Badge], session: &EditorSession) -> bool {
        session
            .scenes
            .active_scene()
            .is_some_and(|scene| scene.tab_id() == self.tab)
            && self.badge.as_ref().is_none_or(|b| badges.contains(b))
            && rows(items, self.badge.as_ref(), session) == self.rows
    }

    fn finish(
        &self,
        action: Action,
        pane: &Response,
        session: &mut EditorSession,
        menu: &mut super::super::menu::MenuState,
    ) {
        let Action::Choose(index, secondary) = action else {
            return;
        };
        let row = &self.rows[index];
        if row.locked {
            return;
        }
        if secondary || self.context {
            menu.open_for(row.entity, pane, session);
        } else if pane.ctx.input(|i| i.modifiers.command) {
            session.toggle_selection(row.entity);
        } else {
            session.set_selection(vec![row.entity]);
        }
    }

    fn navigate(&mut self, ctx: &Context) {
        let Some(index) = self.focus else { return };
        let next = if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            (index + 1..self.rows.len()).find(|&i| !self.rows[i].locked)
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            (0..index).rev().find(|&i| !self.rows[i].locked)
        } else {
            None
        };
        if next.is_some() {
            self.focus = next;
            self.scroll = true;
        }
    }

    fn show(&mut self, ctx: &Context) -> Option<Action> {
        self.navigate(ctx);
        let response =
            Modal::new(Id::unique("viewport_marker_list")).show(ctx, |ui| self.contents(ui));
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !response.response.rect.contains(p))
        });
        if outside || response.should_close() {
            return Some(Action::Cancel);
        }
        response.inner
    }

    fn buttons(&self, ui: &mut Ui) -> Option<Action> {
        for (i, row) in self.rows.iter().enumerate() {
            let button = Button::selectable(row.selected, &row.label)
                .wrap()
                .min_size(vec2(ui.available_width(), 26.0));
            let r = ui.add_enabled(!row.locked, button);
            if self.focus == Some(i) {
                focus(ui, &r, self.scroll);
            }
            if !row.locked && (r.clicked() || r.secondary_clicked()) {
                return Some(Action::Choose(i, r.secondary_clicked()));
            }
        }
        None
    }

    fn contents(&mut self, ui: &mut Ui) -> Option<Action> {
        let size = ui.ctx().content_rect().size();
        ui.set_width((size.x - 48.0).clamp(1.0, 440.0));
        ui.heading(format!("Viewport markers ({})", self.rows.len()));
        let mut action = None;
        ScrollArea::vertical()
            .max_height((size.y - 120.0).clamp(24.0, 360.0))
            .show(ui, |ui| {
                action = self.buttons(ui);
            });
        self.scroll = false;
        let close = ui.button("Close");
        if self.focus.is_none() {
            focus(ui, &close, false);
        }
        if close.clicked() {
            return Some(Action::Cancel);
        }
        action
    }
}

fn focus(ui: &Ui, r: &Response, scroll: bool) {
    r.request_focus();
    if scroll {
        r.scroll_to_me(None);
    }
    let stroke = egui::Stroke::new(2.0, super::super::SELECTION_COLOUR);
    ui.painter()
        .rect_stroke(r.rect, 3.0, stroke, egui::StrokeKind::Inside);
}

fn clicked_badge<'a>(
    pane: &Response,
    items: &[Marker],
    badges: &'a [Badge],
    session: &EditorSession,
    allow: bool,
) -> Option<&'a Badge> {
    let ctx = &pane.ctx;
    if allow
        && !ctx.text_edit_focused()
        && ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space))
    {
        return badges.iter().find(|b| {
            ctx.memory(|m| m.has_focus(b.id(pane.id, items)))
                && b.members
                    .iter()
                    .any(|&i| session.is_selectable_in_viewport(items[i].drawn.entity))
        });
    }
    if !allow || !(pane.clicked() || pane.secondary_clicked()) {
        return None;
    }
    let p = pane.interact_pointer_pos()?;
    badges.iter().find(|b| {
        b.rect.contains(p)
            && b.members
                .iter()
                .any(|&i| session.is_selectable_in_viewport(items[i].drawn.entity))
    })
}
