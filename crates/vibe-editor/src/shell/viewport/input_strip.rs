//! The Play input strip (REQ-EDITOR-253, REQ-EDITOR-278). Measure both states before
//! choosing rows so a change of input never changes the game's resolution.

use std::sync::Arc;

use egui::{pos2, vec2, Align2, FontId, Galley, Rect, Role, Sense, Ui, WidgetInfo};

use crate::session::EditorSession;
use crate::shell::play_frame::FRAME_WIDTH;
use crate::shell::theme::tokens::{
    ACCENT, BG_ACTIVE, BG_HOVER, BG_PANEL, RADIUS_FIELD, RADIUS_MENU, ROW_HEIGHT, SCRIM, SPACE_4,
    SPACE_6, STATE_PLAY, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::shell::{icons, theme};

const ICON_SIZE: f32 = 14.0;
const PADDING: f32 = 5.0;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Icon,
    Owner,
    Short,
    Cap,
    Hint,
    Dots,
}

use Part::{Cap, Dots, Hint, Icon, Owner, Short};

type Rows = &'static [&'static [Part]];

/// In preference order. The cap and hint are each a single indivisible galley.
const CHOICES: &[Rows] = &[
    &[&[Icon, Owner, Cap, Hint]],
    &[&[Icon, Owner, Cap], &[Hint]],
    &[&[Icon, Owner], &[Cap], &[Hint]],
    &[&[Icon, Owner, Cap]],
    &[&[Icon, Owner], &[Cap]],
    &[&[Icon, Short, Cap]],
    &[&[Icon, Short], &[Cap]],
    &[&[Icon, Cap]],
    &[&[Icon], &[Cap]],
    &[&[Icon, Dots]],
    &[&[Icon]],
];

struct Words {
    owner: Arc<Galley>,
    short: Arc<Galley>,
    cap: Arc<Galley>,
    hint: Arc<Galley>,
    dots: Arc<Galley>,
}

impl Words {
    fn new(ui: &Ui, game: bool, keys: &str) -> Self {
        let title = FontId::new(theme::BODY_SIZE, theme::medium());
        let small = FontId::proportional(theme::SMALL_SIZE);
        let (owner, short, hint) = if game {
            ("The game has the input", "Game", "gives it back")
        } else {
            (
                "The editor has the input",
                "Editor",
                "or a click here gives it to the game",
            )
        };
        let p = ui.painter();
        Self {
            owner: p.layout_no_wrap(owner.into(), title.clone(), TEXT_PRIMARY),
            short: p.layout_no_wrap(short.into(), title, TEXT_PRIMARY),
            cap: p.layout_no_wrap(keys.into(), small.clone(), TEXT_PRIMARY),
            hint: p.layout_no_wrap(hint.into(), small.clone(), TEXT_SECONDARY),
            dots: p.layout_no_wrap("…".into(), small, TEXT_PRIMARY),
        }
    }

    fn text(&self, part: Part) -> Option<&Arc<Galley>> {
        match part {
            Icon => None,
            Owner => Some(&self.owner),
            Short => Some(&self.short),
            Cap => Some(&self.cap),
            Hint => Some(&self.hint),
            Dots => Some(&self.dots),
        }
    }

    fn width(&self, part: Part) -> f32 {
        let extra = if part == Cap { 2.0 * SPACE_4 } else { 0.0 };
        self.text(part).map_or(ICON_SIZE, |g| g.size().x + extra)
    }

    fn row_width(&self, row: &[Part]) -> f32 {
        let content: f32 = row.iter().map(|part| self.width(*part)).sum();
        content + (row.len() - 1) as f32 * SPACE_6
    }

    fn name(&self, rows: Rows, game: bool) -> String {
        let full = format!(
            "{} {} {}",
            self.owner.text(),
            self.cap.text(),
            self.hint.text()
        );
        let visible = rows
            .iter()
            .flat_map(|row| row.iter())
            .filter_map(|part| self.text(*part).map(|g| g.text()))
            .collect::<Vec<_>>()
            .join(" ");
        let mut name = if full.starts_with(&visible) {
            full
        } else {
            format!("{visible}. {full}")
        };
        if !game {
            name.push_str(". Give the input to the game");
        }
        name
    }
}

pub(super) struct Strip {
    panel: Rect,
    target: Rect,
    rows: Rows,
    words: Words,
}

impl Strip {
    pub(super) fn layout(ui: &Ui, pane: Rect, session: &EditorSession) -> Option<Self> {
        if !session.game_in_viewport() {
            return None;
        }
        let bounds = pane.shrink(FRAME_WIDTH);
        let shortcut = session.preferences.play.release_shortcut();
        let keys = shortcut.format(&egui::ModifierNames::NAMES, false);
        let game = Words::new(ui, true, &keys);
        let editor = Words::new(ui, false, &keys);
        let (rows, size) = fit(pane, [&game, &editor])?;
        let panel = Rect::from_min_size(bounds.min, vec2(bounds.width(), size.y));
        let target = Rect::from_center_size(panel.center(), size);
        let words = if session.game_has_input() {
            game
        } else {
            editor
        };
        Some(Self {
            panel,
            target,
            rows,
            words,
        })
    }

    pub(super) fn bottom(&self) -> f32 {
        self.panel.bottom()
    }

    fn show(self, ui: &mut Ui, session: &mut EditorSession) {
        let game = session.game_has_input();
        let (id, sense, role) = if game {
            (
                egui::Id::unique("game_input_status"),
                Sense::hover(),
                Role::Label,
            )
        } else {
            (button_id(), Sense::click(), Role::Button)
        };
        let owner = self.words.name(self.rows, game);
        let keys = session
            .preferences
            .play
            .camera_shortcut()
            .format(&egui::ModifierNames::NAMES, false);
        let camera = if session.shows_editor_camera() {
            "Editor camera"
        } else {
            "Game camera"
        };
        let name = format!("{owner}. {camera} {keys}");
        let response = ui.interact(self.target, id, sense);
        response.widget_info(|| WidgetInfo::labeled(role, true, &name));
        let hot = !game && response.hovered();
        let p = ui.painter_at(self.panel);
        p.rect_filled(self.panel, 0, BG_PANEL);
        p.rect_filled(self.target, RADIUS_MENU, if hot { BG_HOVER } else { SCRIM });
        for (i, row) in self.rows.iter().enumerate() {
            let y = self.panel.top() + ROW_HEIGHT * (i as f32 + 0.5);
            self.draw_row(&p, row, y, game);
        }
        if response.has_focus() && !game {
            p.rect_stroke(
                self.target,
                RADIUS_MENU,
                (2.0, ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        self.camera_button(ui, session, &format!("{camera} {keys}"), &keys);
        if game {
            response.on_hover_text(name);
        } else {
            activate(response, session, name);
        }
    }

    // Keep the input target centred. Budget for either name before showing the switch.
    fn camera_button(&self, ui: &mut Ui, session: &mut EditorSession, label: &str, keys: &str) {
        let font = FontId::proportional(theme::SMALL_SIZE);
        let text = |s: &str| {
            ui.painter()
                .layout_no_wrap(s.into(), font.clone(), TEXT_PRIMARY)
        };
        let width = ["Game", "Editor"]
            .map(|who| text(&format!("{who} camera {keys}")).size().x)
            .into_iter()
            .fold(0., f32::max)
            + 2. * PADDING;
        let left = self.target.right() + SPACE_6;
        let id = button_id().with("camera");
        if left + width > self.panel.right() || self.rows != CHOICES[0] {
            if ui.memory(|m| m.has_focus(id)) {
                ui.memory_mut(|m| m.request_focus(button_id()));
            }
            return;
        }
        let rect = Rect::from_min_size(pos2(left, self.panel.top()), vec2(width, ROW_HEIGHT));
        let enabled = !session.game_has_input();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, id, sense);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        let p = ui.painter_at(rect);
        let hot = enabled && response.hovered();
        p.rect_filled(rect, RADIUS_MENU, if hot { BG_HOVER } else { SCRIM });
        let galley = text(label);
        p.galley(rect.center() - galley.size() / 2., galley, TEXT_PRIMARY);
        if response.has_focus() {
            p.rect_stroke(rect, RADIUS_MENU, (2., ACCENT), egui::StrokeKind::Inside);
        }
        if enabled && activated(&response) {
            session.switch_play_camera();
        }
    }

    fn draw_row(&self, p: &egui::Painter, row: &[Part], y: f32, game: bool) {
        let mut left = self.target.center().x - self.words.row_width(row) / 2.0;
        for &part in row {
            let width = self.words.width(part);
            let centre = pos2(left + width / 2.0, y);
            self.draw_part(p, part, centre, game);
            left += width + SPACE_6;
        }
    }

    fn draw_part(&self, p: &egui::Painter, part: Part, centre: egui::Pos2, game: bool) {
        if let Some(text) = self.words.text(part) {
            let rect = Rect::from_center_size(centre, text.size());
            if part == Cap {
                p.rect_filled(rect.expand2(vec2(SPACE_4, 1.0)), RADIUS_FIELD, BG_ACTIVE);
            }
            p.galley(rect.min, text.clone(), TEXT_PRIMARY);
        } else {
            let (glyph, colour) = if game {
                (icons::CONTROLLER, STATE_PLAY)
            } else {
                (icons::SELECT_TOOL, TEXT_SECONDARY)
            };
            p.text(
                centre,
                Align2::CENTER_CENTER,
                glyph,
                theme::icon_font(ICON_SIZE, game),
                colour,
            );
        }
    }
}

fn fit(pane: Rect, owners: [&Words; 2]) -> Option<(Rows, egui::Vec2)> {
    let width = pane.shrink(FRAME_WIDTH).width();
    let room = pane.height() - FRAME_WIDTH - ROW_HEIGHT;
    for &rows in CHOICES {
        let height = rows.len() as f32 * ROW_HEIGHT;
        if height > room {
            continue;
        }
        let widest = rows
            .iter()
            .flat_map(|row| owners.map(|w| w.row_width(row)))
            .fold(0.0, f32::max);
        let needed = widest + 2.0 * PADDING;
        if needed <= width {
            return Some((rows, vec2(needed, height)));
        }
    }
    None
}

fn button_id() -> egui::Id {
    egui::Id::unique("viewport_give_input_to_game")
}

// egui turns a repeated Space or Enter into a click too. A key held through
// handoff must not activate this button when Tab reaches it.
fn repeated(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::Key {
            key: egui::Key::Space | egui::Key::Enter,
            repeat: true,
            ..
        }
    )
}

fn activated(response: &egui::Response) -> bool {
    let click = super::primary_click(response);
    let command = response.clicked()
        && !response.clicked_by(egui::PointerButton::Primary)
        && !response
            .ctx
            .input(|input| input.events.iter().any(repeated));
    click || command
}

fn activate(response: egui::Response, session: &mut EditorSession, name: String) {
    if activated(&response) {
        response.surrender_focus();
        session.set_game_input(true);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name);
}

/// Register the picture first so the next Tab from it reaches the button.
pub(super) fn show(
    ui: &mut Ui,
    picture: &egui::Response,
    session: &mut EditorSession,
    strip: Option<Strip>,
    shortcut: bool,
) {
    let removed =
        (strip.is_none() || session.game_has_input()) && ui.memory(|m| m.has_focus(button_id()));
    if shortcut || removed {
        picture.request_focus();
    }
    if let Some(strip) = strip {
        strip.show(ui, session);
    }
}

#[cfg(test)]
mod tests;
