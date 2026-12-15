//! The page of the recent projects: a search, the list, and the keys that choose, open and
//! remove a project (REQ-EDITOR-201, REQ-EDITOR-202).

use std::collections::HashSet;
use std::path::PathBuf;

use egui::{pos2, vec2, Key, Modifiers, Rect, Ui, UiBuilder};
use vibe_assets::project::has_project_file;

use super::row::{self, Look, RowEvent};
use super::{fit, search};
use crate::recent_projects::RecentProject;
use crate::shell::theme::tokens;

/// The space between two rows, in points.
const ROW_GAP: f32 = tokens::SPACE_2;

/// What the page remembers while the browser is open.
#[derive(Default)]
pub(super) struct ListState {
    /// The folder of the selected project. The first project shown is selected when none is.
    selected: Option<PathBuf>,
    /// The text of the search.
    pub search: String,
    /// The folders of the projects that are gone, found when the page is first drawn.
    missing: Option<HashSet<PathBuf>>,
    /// The selected row is scrolled into view in the next frame.
    scroll_to_selected: bool,
}

/// What the user chose on the page.
pub(super) enum ListAction {
    /// Open the project in this folder.
    Open(PathBuf),
    /// Remove the project in this folder from the list.
    Forget(PathBuf),
    /// Say that the selected project cannot be opened: its folder is gone.
    Missing(PathBuf),
}

impl ListState {
    /// The selected project's folder, once the page has been drawn.
    pub fn selected(&self) -> Option<&PathBuf> {
        self.selected.as_ref()
    }

    /// Whether the project in `path` is gone.
    pub fn is_missing(&self, path: &PathBuf) -> bool {
        self.missing
            .as_ref()
            .is_some_and(|gone| gone.contains(path))
    }

    /// What Enter, Open or a double click does with the project in `path`.
    pub fn open(&self, path: &PathBuf) -> ListAction {
        if self.is_missing(path) {
            ListAction::Missing(path.clone())
        } else {
            ListAction::Open(path.clone())
        }
    }
}

/// The projects that the search lets through, in the order of the list.
fn shown<'a>(projects: &'a [RecentProject], search: &str) -> Vec<&'a RecentProject> {
    let search = search.trim().to_lowercase();
    projects
        .iter()
        .filter(|project| {
            search.is_empty()
                || project.name.to_lowercase().contains(&search)
                || project
                    .path
                    .display()
                    .to_string()
                    .to_lowercase()
                    .contains(&search)
        })
        .collect()
}

/// Draws the page in `rect`: the search over the list. `open_other` is drawn at the right of
/// the search.
pub(super) fn show(
    ui: &mut Ui,
    rect: Rect,
    state: &mut ListState,
    projects: &[RecentProject],
    open_other: impl FnOnce(&mut Ui),
) -> Option<ListAction> {
    if state.missing.is_none() {
        let gone = projects.iter().filter(|p| !has_project_file(&p.path));
        state.missing = Some(gone.map(|p| p.path.clone()).collect());
    }
    let visible = shown(projects, &state.search);
    // Taken over the whole list, so that a search does not change them.
    let colours = fit::picture_colours(projects.iter().map(|p| p.name.as_str()));
    let colour_of = |project: &RecentProject| {
        let at = projects.iter().position(|p| p.path == project.path);
        at.map_or(tokens::KIND_OTHER, |at| colours[at])
    };
    keep_selection(state, &visible);
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), tokens::ROW_HEIGHT));
    let builder = UiBuilder::new()
        .max_rect(header)
        .layout(egui::Layout::right_to_left(egui::Align::Center));
    ui.scope_builder(builder, |ui| {
        open_other(ui);
        ui.add_space(tokens::SPACE_8);
        let width = ui.available_width();
        search::show(ui, &mut state.search, width);
    });
    let list = rect.with_min_y(header.bottom() + tokens::SPACE_12);
    let mut action = keys(ui, state, &visible);
    if visible.is_empty() {
        no_match(ui, list, &state.search);
        return action;
    }
    let builder = UiBuilder::new().max_rect(list);
    ui.scope_builder(builder, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(chosen) = rows(ui, state, &visible, &colour_of) {
                    action = Some(chosen);
                }
            });
    });
    action
}

/// Selects the first project shown when the selected one is not shown.
fn keep_selection(state: &mut ListState, visible: &[&RecentProject]) {
    let shown = |path: &PathBuf| visible.iter().any(|p| &p.path == path);
    if !state.selected.as_ref().is_some_and(shown) {
        state.selected = visible.first().map(|p| p.path.clone());
    }
}

/// The rows of the projects shown.
fn rows(
    ui: &mut Ui,
    state: &mut ListState,
    visible: &[&RecentProject],
    colour_of: &dyn Fn(&RecentProject) -> egui::Color32,
) -> Option<ListAction> {
    ui.spacing_mut().item_spacing.y = ROW_GAP;
    let mut action = None;
    for (index, project) in visible.iter().enumerate() {
        let size = vec2(ui.available_width(), row::HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let selected = state.selected.as_ref() == Some(&project.path);
        if selected && state.scroll_to_selected {
            ui.scroll_to_rect(rect, None);
            state.scroll_to_selected = false;
        }
        let look = Look {
            selected,
            colour: colour_of(project),
            missing: state.is_missing(&project.path),
            stripe: index % 2 == 1,
        };
        match row::show(ui, rect, project, &look) {
            Some(RowEvent::Select) => state.selected = Some(project.path.clone()),
            Some(RowEvent::Open) => {
                state.selected = Some(project.path.clone());
                action = Some(state.open(&project.path));
            }
            Some(RowEvent::Forget) => action = Some(ListAction::Forget(project.path.clone())),
            None => {}
        }
    }
    action
}

/// The keys of the list: the arrows, Home and End choose a project, Enter opens it, Delete
/// removes it from the list, and Ctrl+F (Cmd+F) goes to the search. The arrows and Enter also
/// work while the user types in the search; no key works while another field has the focus.
fn keys(ui: &Ui, state: &mut ListState, visible: &[&RecentProject]) -> Option<ListAction> {
    let in_search = search::has_focus(ui);
    if ui.ctx().text_edit_focused() && !in_search {
        return None;
    }
    let (down, up, home, end, enter, delete) = ui.input_mut(|input| {
        let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
        (
            pressed(Key::ArrowDown),
            pressed(Key::ArrowUp),
            !in_search && pressed(Key::Home),
            !in_search && pressed(Key::End),
            pressed(Key::Enter),
            !in_search && (pressed(Key::Delete) || pressed(Key::Backspace)),
        )
    });
    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
        search::request_focus(ui);
    }
    let position = visible
        .iter()
        .position(|p| Some(&p.path) == state.selected.as_ref());
    let last = visible.len().checked_sub(1)?;
    let moved = match (down, up, home, end) {
        (true, ..) => Some(position.map_or(0, |at| (at + 1).min(last))),
        (_, true, ..) => Some(position.map_or(0, |at| at.saturating_sub(1))),
        (_, _, true, _) => Some(0),
        (.., true) => Some(last),
        _ => None,
    };
    if let Some(at) = moved {
        state.selected = Some(visible[at].path.clone());
        state.scroll_to_selected = true;
    }
    let selected = state.selected.clone()?;
    if enter {
        return Some(state.open(&selected));
    }
    delete.then_some(ListAction::Forget(selected))
}

/// What the page says when the search matches no project.
fn no_match(ui: &mut Ui, rect: Rect, search: &str) {
    let title = format!("No project matches \u{201c}{}\u{201d}", search.trim());
    let centre = pos2(rect.center().x, rect.top() + rect.height() * 0.3);
    let label = egui::RichText::new(title)
        .text_style(egui::TextStyle::Heading)
        .color(tokens::TEXT_SECONDARY);
    let at = Rect::from_center_size(centre, vec2(rect.width(), tokens::ROW_HEIGHT));
    ui.put(at, egui::Label::new(label).selectable(false));
}
