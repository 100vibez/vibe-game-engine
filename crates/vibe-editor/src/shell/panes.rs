//! What each pane draws.

use egui_tiles::{Behavior, SimplificationOptions, TabState, Tile, TileId, Tiles, UiResponse};

use crate::session::EditorSession;

use super::assets::{self, AssetsState};
use super::hierarchy::{self, HierarchyState};
use super::inspector::{self, EnvironmentState, InspectorState};
use super::pane_tabs::{self, TabContent};
use super::play_frame;
use super::theme::tokens;
use super::undo_place::UndoPlace;
use super::viewport::{self, ViewportState};
use super::{console, ConsoleLog, Pane, ViewportLink};

pub(super) struct PaneBehavior<'a> {
    pub session: &'a mut EditorSession,
    pub viewport: &'a mut ViewportLink,
    pub viewport_state: &'a mut ViewportState,
    pub hierarchy: &'a mut HierarchyState,
    pub assets: &'a mut AssetsState,
    pub inspector: &'a mut InspectorState,
    pub environment: &'a mut EnvironmentState,
    pub console: &'a mut ConsoleLog,
    pub undo_place: &'a mut UndoPlace,
}

impl Behavior<Pane> for PaneBehavior<'_> {
    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        pane.title().into()
    }

    /// The pane's icon and name (REQ-EDITOR-094). A tab of a group of panes has no icon.
    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<Pane>,
        ui: &mut egui::Ui,
        id: egui::Id,
        tile_id: TileId,
        state: &TabState,
    ) -> egui::Response {
        let title = self.tab_title_for_tile(tiles, tile_id).text().to_owned();
        let icon = match tiles.get(tile_id) {
            Some(Tile::Pane(pane)) => Some(pane_tabs::icon(*pane)),
            _ => None,
        };
        let content = TabContent { icon, name: &title };
        let draggable = self.is_tile_draggable(tiles, tile_id);
        pane_tabs::show(ui, id, &content, state, draggable)
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        tokens::TAB_STRIP_HEIGHT
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        tokens::PANE_GAP
    }

    fn tab_bar_color(&self, _visuals: &egui::Visuals) -> egui::Color32 {
        tokens::BG_BASE
    }

    fn tab_bar_hline_stroke(&self, _visuals: &egui::Visuals) -> egui::Stroke {
        egui::Stroke::NONE
    }

    /// The line between two panes is the gap, and turns the accent under the pointer.
    fn resize_stroke(
        &self,
        ui: &egui::Ui,
        resize_id: egui::Id,
        state: egui::HighlightState,
    ) -> egui::Stroke {
        let idle = egui::Stroke::new(tokens::PANE_GAP, tokens::BG_BASE);
        let hot = egui::Stroke::new(tokens::SPACE_2, tokens::ACCENT);
        if state == egui::HighlightState::Active {
            return hot;
        }
        let strength = ui.delayed_highlight(resize_id, state, egui::style::FadeOut::Instant);
        egui::style::DelayedHighlight::fade_stroke(idle, hot, strength)
    }

    /// The body of the pane is [`tokens::BG_PANEL`], set off from the gaps around it, with the
    /// inner margin of a pane; the picture of the Viewport fills its pane, in the frame of
    /// play mode while a game runs (REQ-EDITOR-102).
    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, tokens::BG_PANEL);
        // Panels inside a pane are part of its body, not of the window around the panes.
        ui.visuals_mut().panel_fill = tokens::BG_PANEL;
        let margin = if *pane == Pane::Viewport {
            egui::Margin::ZERO
        } else {
            egui::Margin::symmetric(tokens::PANE_MARGIN_X as i8, tokens::PANE_MARGIN_Y as i8)
        };
        let body = ui.max_rect();
        self.undo_place.follow(ui, *pane);
        egui::Frame::new()
            .inner_margin(margin)
            .show(ui, |ui| self.contents(ui, *pane));
        if *pane == Pane::Viewport {
            play_frame::show(ui, body, self.session);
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

impl PaneBehavior<'_> {
    /// What `pane` shows.
    fn contents(&mut self, ui: &mut egui::Ui, pane: Pane) {
        match pane {
            Pane::Viewport => viewport::show(ui, self.session, self.viewport, self.viewport_state),
            Pane::Console => console::show(ui, self.console),
            Pane::Hierarchy => hierarchy::show(ui, self.session, self.hierarchy),
            Pane::Inspector => inspector::show(ui, self.session, self.inspector, self.assets),
            Pane::Environment => inspector::show_environment(ui, self.session, self.environment),
            Pane::Assets => assets::show(ui, self.session, self.assets),
        }
    }
}
