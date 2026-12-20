//! The play controls of the top bar (REQ-EDITOR-101): Play, Pause, Stop and Restart Scene
//! (REQ-EDITOR-268) as one group of icon buttons in the middle of the bar.
//!
//! Play is green while the scene is edited, and filled with the play colour while a game
//! runs, when it cannot be pressed; Pause is filled the same while paused. Without a project
//! or a program, the tooltip of Play says why no game will run and how to set one up
//! (REQ-EDITOR-277). While the game is built and started, Play shows a spinner and a bar of
//! the progress (REQ-EDITOR-086). Step is left out: the game runs in a program of its own,
//! which the editor cannot pause, so there is no frame to advance yet.

use egui::{vec2, Align2, Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, Ui};

use crate::session::{EditorSession, Progress, Task};

use super::super::actions::Action;
use super::super::icons;
use super::super::task_paint::{progress_bar, spinner, units_text};
use super::super::theme::{self, tokens};

/// The size of a button of the group, in points (`docs/editor/design.md`, "Top bar and play
/// controls").
pub(super) const BUTTON: egui::Vec2 = vec2(30.0, tokens::ROW_HEIGHT);

/// The buttons of the group, from the left.
const BUTTONS: usize = 4;

/// The width of the group, in points.
pub(super) const GROUP_WIDTH: f32 = BUTTON.x * BUTTONS as f32;

/// The size of the spinner that takes the place of Play's icon, in points.
const SPINNER: f32 = tokens::ICON_SIZE_SMALL;

/// The height of the bar of the progress under Play, in points.
const PROGRESS_HEIGHT: f32 = tokens::SPACE_2;

/// The space between Play and the bar of its progress, in points.
const PROGRESS_GAP: f32 = tokens::SPACE_2;

/// What one button of the group shows and does.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PlayButton {
    /// Its accessible name: "Play", "Pause", "Stop" or "Restart Scene".
    pub name: &'static str,
    /// The action of a click.
    pub action: Action,
    /// Whether a click acts.
    pub enabled: bool,
    /// Filled with the play colour: Play in play mode, Pause while paused.
    pub on: bool,
    /// The tooltip: the name and the shortcut, and why the button cannot act when it cannot.
    pub tooltip: String,
    /// The accessible description, when it is not the tooltip: the lines of Play's tooltip
    /// after the first, when no game will run (REQ-EDITOR-277).
    pub description: Option<String>,
}

/// Why Stop cannot act.
const STOP_WHY: &str = "Ends play mode, or a program of the game";

/// Why Restart Scene cannot act.
const RESTART_WHY: &str = "Starts the scene of the game in the Viewport again, in place of \
                           a new Play";

/// The buttons of the group for the state of `session`, with the shortcuts as `shortcut`
/// writes them.
pub(super) fn buttons(
    session: &EditorSession,
    shortcut: impl Fn(Action) -> String,
) -> [PlayButton; BUTTONS] {
    let state = session.play_state();
    let running = session.game_running();
    let play_mode = state.is_play_mode();
    let can_play = state.is_editing() && !running && session.active_document().is_some();
    let pause_label = if state.is_paused() { "Resume" } else { "Pause" };
    let make = |action, enabled, on, label: &str, why: &str| PlayButton {
        name: name(action),
        action,
        enabled,
        on,
        tooltip: tooltip(label, &shortcut(action), enabled, why),
        description: None,
    };
    let mut play = make(Action::Play, can_play, play_mode, "Play", play_why(session));
    if let Some(lines) = no_game_lines(session, can_play, &shortcut(Action::Stop)) {
        play.tooltip = format!(
            "{}\n{lines}",
            tooltip("Play", &shortcut(Action::Play), true, "")
        );
        play.description = Some(lines);
    }
    [
        play,
        make(
            Action::PauseOrResume,
            play_mode && !running,
            state.is_paused(),
            pause_label,
            pause_why(play_mode),
        ),
        make(Action::Stop, play_mode || running, false, "Stop", STOP_WHY),
        make(
            Action::RestartScene,
            session.can_restart_scene(),
            false,
            "Restart Scene",
            RESTART_WHY,
        ),
    ]
}

/// The accessible name of the button of `action`.
fn name(action: Action) -> &'static str {
    match action {
        Action::Play => "Play",
        Action::PauseOrResume => "Pause",
        Action::RestartScene => "Restart Scene",
        _ => "Stop",
    }
}

/// Why Play cannot act.
fn play_why(session: &EditorSession) -> &'static str {
    if session.play_state().is_play_mode() {
        "The game runs. Stop it to edit the scene again"
    } else if session.game_running() {
        "A program of the game runs. Stop it first"
    } else {
        "Open a scene to play it"
    }
}

/// The lines of Play's tooltip after its name when no game will run: why and how to set one
/// up, after how to Stop, with `stop` its shortcut, in play mode. `None` while the project
/// names a program, and while Play cannot start for another reason, such as no scene.
fn no_game_lines(session: &EditorSession, can_play: bool, stop: &str) -> Option<String> {
    let reason = session.no_game()?;
    if session.play_state().is_play_mode() {
        let explanation = reason.explanation();
        return Some(format!("Stop ({stop}) to edit the scene.\n{explanation}"));
    }
    can_play.then(|| reason.explanation().to_owned())
}

/// Why Pause cannot act: only in play mode, and not while the game runs in its own program.
fn pause_why(play_mode: bool) -> &'static str {
    if play_mode {
        "The game runs in a program of its own, which the editor cannot pause"
    } else {
        "Pauses the game in play mode"
    }
}

/// "Play (F5)", and on a second line why the button cannot act when it cannot.
fn tooltip(label: &str, shortcut: &str, enabled: bool, why: &str) -> String {
    let first = if shortcut.is_empty() {
        label.to_owned()
    } else {
        format!("{label} ({shortcut})")
    };
    if enabled {
        first
    } else {
        format!("{first}\n{why}")
    }
}

/// Draws the group with its left edge at `left`, centred on the height of `bar`, and gives
/// the action of the button that was clicked.
pub(super) fn show(ui: &mut Ui, bar: Rect, left: f32, session: &EditorSession) -> Option<Action> {
    let ctx = ui.ctx().clone();
    let shortcut = |action: Action| {
        action
            .shortcut()
            .map(|shortcut| ctx.format_shortcut(&shortcut))
            .unwrap_or_default()
    };
    let buttons = buttons(session, shortcut);
    let group = Rect::from_min_size(
        egui::pos2(left, bar.center().y - BUTTON.y / 2.0),
        vec2(GROUP_WIDTH, BUTTON.y),
    );
    let radius = CornerRadius::same(tokens::RADIUS_FIELD);
    ui.painter().rect_filled(group, radius, tokens::BG_RAISED);
    let progress = session
        .task_progress()
        .filter(|progress| progress.task == Task::Play);
    let mut clicked = None;
    for (index, button) in buttons.iter().enumerate() {
        let rect = Rect::from_min_size(group.min + vec2(BUTTON.x * index as f32, 0.0), BUTTON);
        let busy = (index == 0).then_some(progress.as_ref()).flatten();
        let response = segment(ui, rect, corners(index), button, busy);
        if response.clicked() && button.enabled {
            clicked = Some(button.action);
        }
    }
    paint_dividers(ui, group, &buttons);
    clicked
}

/// The corners of the button at `index`: the outer corners of the group are round.
fn corners(index: usize) -> CornerRadius {
    let round = tokens::RADIUS_FIELD;
    let first = index == 0;
    let last = index + 1 == BUTTONS;
    CornerRadius {
        nw: if first { round } else { 0 },
        sw: if first { round } else { 0 },
        ne: if last { round } else { 0 },
        se: if last { round } else { 0 },
    }
}

/// A line between two buttons, where neither is filled.
fn paint_dividers(ui: &Ui, group: Rect, buttons: &[PlayButton]) {
    for index in 1..buttons.len() {
        if buttons[index - 1].on || buttons[index].on {
            continue;
        }
        let x = group.left() + BUTTON.x * index as f32;
        let line = egui::Rangef::new(group.top() + 5.0, group.bottom() - 5.0);
        ui.painter()
            .vline(x, line, Stroke::new(1.0, tokens::LINE_SUBTLE));
    }
}

/// One button of the group, with a spinner and the bar of `busy` in place of the icon while
/// the game is built and started.
fn segment(
    ui: &mut Ui,
    rect: Rect,
    corners: CornerRadius,
    button: &PlayButton,
    busy: Option<&Progress>,
) -> Response {
    let id = ui.make_persistent_id(("play_button", button.name));
    let sense = if button.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(Role::Button, button.enabled, button.on, button.name)
    });
    paint_fill(ui, rect, corners, button, &response);
    let colour = icon_colour(button);
    match busy {
        Some(progress) => paint_busy(ui, rect, progress),
        None => paint_icon(ui, rect, glyph(button.action), colour),
    }
    if response.has_focus() {
        let ring = Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        let kind = egui::StrokeKind::Inside;
        ui.painter().rect_stroke(rect, corners, ring, kind);
    }
    if let Some(description) = &button.description {
        let set = |node: &mut egui::accesskit::Node| node.set_description(description.as_str());
        ui.ctx().accesskit_node_builder(id, set);
    }
    let tooltip = match busy {
        Some(progress) => busy_tooltip(progress),
        None => button.tooltip.clone(),
    };
    response.on_hover_text(tooltip)
}

/// The play colour when the button is on; the colours of hover and press when it can act.
fn paint_fill(
    ui: &Ui,
    rect: Rect,
    corners: CornerRadius,
    button: &PlayButton,
    response: &Response,
) {
    let fill = if button.on {
        tokens::STATE_PLAY
    } else if !button.enabled {
        return;
    } else if response.is_pointer_button_down_on() {
        tokens::BG_ACTIVE
    } else if response.hovered() {
        tokens::BG_HOVER
    } else {
        return;
    };
    ui.painter().rect_filled(rect, corners, fill);
}

/// Dark on the play colour, faint when the button cannot act, and otherwise green for Play.
fn icon_colour(button: &PlayButton) -> Color32 {
    if button.on {
        tokens::TEXT_ON_KIND
    } else if !button.enabled {
        tokens::TEXT_DISABLED
    } else if button.action == Action::Play {
        tokens::STATE_SUCCESS
    } else {
        tokens::TEXT_PRIMARY
    }
}

/// The icon of the button of `action`.
fn glyph(action: Action) -> char {
    match action {
        Action::Play => icons::PLAY,
        Action::PauseOrResume => icons::PAUSE,
        Action::RestartScene => icons::RESTART,
        _ => icons::STOP,
    }
}

fn paint_icon(ui: &Ui, rect: Rect, glyph: char, colour: Color32) {
    let font = theme::icon_font(tokens::ICON_SIZE_PLAY, true);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, glyph, font, colour);
}

/// A spinner in the middle of the button, and the bar of the progress just under it, on the
/// top bar.
fn paint_busy(ui: &Ui, rect: Rect, progress: &Progress) {
    let square = Rect::from_center_size(rect.center(), vec2(SPINNER, SPINNER));
    spinner(ui, square, tokens::TEXT_ON_KIND);
    let top = rect.bottom() + PROGRESS_GAP;
    let bar = Rect::from_min_max(
        egui::pos2(rect.left(), top),
        egui::pos2(rect.right(), top + PROGRESS_HEIGHT),
    );
    progress_bar(ui, bar, progress.units.map(|units| units.fraction()));
}

/// What the game does while it is built and started: the stage, and the units of Cargo.
fn busy_tooltip(progress: &Progress) -> String {
    let stage = progress.stage_text();
    match progress.units {
        Some(units) => format!("{stage}  ·  {}\nStop cancels it", units_text(units)),
        None => format!("{stage}\nStop cancels it"),
    }
}
