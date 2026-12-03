//! What each pane draws.

use egui_tiles::{Behavior, SimplificationOptions, TileId, UiResponse};

use crate::session::EditorSession;

use super::assets::{self, AssetsState};
use super::hierarchy::{self, HierarchyState};
use super::inspector::{self, InspectorState};
use super::viewport::{self, ViewportState};
use super::{console, ConsoleLog, Pane, ViewportLink};

pub(super) struct PaneBehavior<'a> {
    pub session: &'a mut EditorSession,
    pub viewport: &'a mut ViewportLink,
    pub viewport_state: &'a mut ViewportState,
    pub hierarchy: &'a mut HierarchyState,
    pub assets: &'a mut AssetsState,
    pub inspector: &'a mut InspectorState,
    pub console: &'a mut ConsoleLog,
}

impl Behavior<Pane> for PaneBehavior<'_> {
    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        pane.title().into()
    }

    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        match pane {
            Pane::Viewport => viewport::show(ui, self.session, self.viewport, self.viewport_state),
            Pane::Console => console::show(ui, self.console),
            Pane::Hierarchy => hierarchy::show(ui, self.session, self.hierarchy),
            Pane::Inspector => inspector::show(ui, self.session, self.inspector),
            Pane::Assets => assets::show(ui, self.session, self.assets),
        }
        UiResponse::None
    }

    /// Every pane keeps its tab, so that it has a title and a handle to drag it by.
    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..SimplificationOptions::default()
        }
    }
}
