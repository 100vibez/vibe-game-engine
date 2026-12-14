//! The tabs of the open scenes, between the top bar and the panes (REQ-EDITOR-036,
//! REQ-EDITOR-039, REQ-EDITOR-160 to REQ-EDITOR-162; `docs/editor/design.md`, "Layout", item
//! 2): one tab per open scene, of the same family as the panes' tabs (REQ-EDITOR-094).

mod paint;

use egui::{Rect, Response, Role, ScrollArea, Sense, Ui, WidgetInfo};

use crate::scene::TabInfo;
use crate::session::EditorSession;

use super::actions::Action;
use super::theme::tokens;
use paint::Look;

/// What the user asked for in the tab bar.
pub(super) enum TabAction {
    /// Make the scene with this tab id the active one.
    Activate(u64),
    /// Close the scene with this tab id.
    Close(u64),
}

/// The space at the left of a tab's icon, in points.
const PADDING_LEFT: f32 = tokens::SPACE_12;
/// The space at the right of the close button, in points.
const PADDING_RIGHT: f32 = tokens::SPACE_6;
/// The space between the icon and the name, in points.
const ICON_GAP: f32 = tokens::SPACE_6;
/// The space between the name and the close button, in points.
const CLOSE_GAP: f32 = tokens::SPACE_4;
/// The side of the close button, in points.
const CLOSE_SIZE: f32 = 18.0;
/// The space above a tab, in which the strip shows, in points.
const TOP_GAP: f32 = tokens::SPACE_4;
/// The width of a tab without its name, in points.
const CHROME_WIDTH: f32 =
    PADDING_LEFT + tokens::ICON_SIZE + ICON_GAP + CLOSE_GAP + CLOSE_SIZE + PADDING_RIGHT;
/// The widest a name is shown, in points; a longer one ends in an ellipsis.
const MAX_NAME_WIDTH: f32 = 200.0;
/// The narrowest a name is cut to when many tabs share the strip, in points.
const MIN_NAME_WIDTH: f32 = 48.0;

/// What the tooltip of a tab says while the tabs are disabled.
const DISABLED_REASON: &str = "Stop the game to switch or close scenes";

/// The frame of the strip: [`tokens::BG_BASE`], with the tabs in line with the panes below.
#[must_use]
pub(super) fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(tokens::BG_BASE)
        .inner_margin(egui::Margin::symmetric(tokens::PANE_GAP as i8, 0))
}

/// One open scene as its tab shows it.
struct SceneTab {
    info: TabInfo,
    /// Whether closing the scene would lose changes (REQ-EDITOR-036).
    unsaved: bool,
    /// The scene's file, relative to the project when it is in it; `None` before it is saved.
    path: Option<String>,
}

/// Draws one tab per open scene, in the order they were opened, and returns what the user
/// asked for. The tabs are disabled in play mode and while another project opens in place
/// of the scenes.
pub(super) fn show(ui: &mut Ui, session: &EditorSession) -> Option<TabAction> {
    let tabs = scene_tabs(session);
    let name_width = name_width(ui.available_width(), tabs.len());
    ui.add_enabled_ui(session.scenes_editable(), |ui| {
        ScrollArea::horizontal()
            .show(ui, |ui| {
                ui.horizontal(|ui| row(ui, &tabs, name_width)).inner
            })
            .inner
    })
    .inner
}

/// The tabs side by side, touching, and what the user asked for in one of them.
fn row(ui: &mut Ui, tabs: &[SceneTab], name_width: f32) -> Option<TabAction> {
    ui.spacing_mut().item_spacing.x = 0.0;
    let mut action = None;
    for tab in tabs {
        action = show_tab(ui, tab, name_width).or(action);
    }
    action
}

/// The open scenes of `session` as their tabs show them.
fn scene_tabs(session: &EditorSession) -> Vec<SceneTab> {
    let unsaved: Vec<u64> = session
        .unsaved_scenes()
        .iter()
        .map(|scene| scene.tab_id)
        .collect();
    let root = session
        .project
        .as_ref()
        .map(|project| project.root.as_path());
    session
        .scenes
        .tab_info()
        .into_iter()
        .map(|info| {
            let path = session
                .scenes
                .get(info.index)
                .and_then(|scene| scene.path());
            let path = path.map(|path| {
                let shown = root.and_then(|root| path.strip_prefix(root).ok());
                shown.unwrap_or(path).display().to_string()
            });
            SceneTab {
                unsaved: unsaved.contains(&info.tab_id),
                info,
                path,
            }
        })
        .collect()
}

/// The widest a name may be when `count` tabs share `available` points: up to
/// [`MAX_NAME_WIDTH`], and no narrower than [`MIN_NAME_WIDTH`], past which the strip scrolls.
fn name_width(available: f32, count: usize) -> f32 {
    let share = available / count.max(1) as f32 - CHROME_WIDTH;
    share.clamp(MIN_NAME_WIDTH, MAX_NAME_WIDTH)
}

/// The tab of one scene: a click on it activates the scene; its close button, or a click with
/// the middle button anywhere on it, closes the scene.
fn show_tab(ui: &mut Ui, tab: &SceneTab, name_width: f32) -> Option<TabAction> {
    let name = paint::name_galley(ui, &tab.info.name, name_width);
    let width = CHROME_WIDTH + name.size().x;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, tokens::TAB_STRIP_HEIGHT), Sense::hover());
    let rect = rect.with_min_y(rect.top() + TOP_GAP);
    let id = ui.scope_id().with(("scene_tab", tab.info.tab_id));
    let body = ui.interact(rect, id, Sense::click());
    let close = ui.interact(close_rect(rect), id.with("close"), Sense::click());
    describe(ui, &body, &close, tab);
    if ui.is_rect_visible(rect) {
        let look = Look::of(ui, &body, &close, tab);
        paint::tab(ui, rect, &look, name);
    }
    let action = if close.clicked() || close.middle_clicked() || body.middle_clicked() {
        Some(TabAction::Close(tab.info.tab_id))
    } else if body.clicked() {
        Some(TabAction::Activate(tab.info.tab_id))
    } else {
        None
    };
    tooltips(ui, body, close, tab);
    action
}

/// The square of the close button, at the right of the tab.
fn close_rect(tab: Rect) -> Rect {
    let centre = egui::pos2(
        tab.right() - PADDING_RIGHT - CLOSE_SIZE / 2.0,
        tab.center().y,
    );
    Rect::from_center_size(centre, egui::vec2(CLOSE_SIZE, CLOSE_SIZE))
}

/// The names of the tab and of its close button, by which tests and assistive technology
/// find them: "Scene Room", "Scene Room, unsaved changes" and "Close Room".
fn describe(ui: &Ui, body: &Response, close: &Response, tab: &SceneTab) {
    let name = &tab.info.name;
    let described = if tab.unsaved {
        format!("Scene {name}, unsaved changes")
    } else {
        format!("Scene {name}")
    };
    let enabled = ui.is_enabled();
    body.widget_info(|| WidgetInfo::selected(Role::Button, enabled, tab.info.active, &described));
    close.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, format!("Close {name}")));
}

/// The tooltips: the tab's whole name and its file, the close button's shortcut on the
/// active scene, and why the tabs are disabled in play mode.
fn tooltips(ui: &Ui, body: Response, close: Response, tab: &SceneTab) {
    body.on_hover_ui(|ui| paint::tooltip(ui, &tab.info.name, tab.path.as_deref(), tab.unsaved))
        .on_disabled_hover_text(DISABLED_REASON);
    let shortcut = Action::CloseScene
        .shortcut()
        .filter(|_| tab.info.active)
        .map(|shortcut| ui.ctx().format_shortcut(&shortcut));
    let text = match shortcut {
        Some(shortcut) => format!("Close Scene  {shortcut}"),
        None => "Close Scene".to_owned(),
    };
    close
        .on_hover_text(text)
        .on_disabled_hover_text(DISABLED_REASON);
}
