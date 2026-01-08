//! Project Browser dialog - displays and allows selecting recent projects.

#![allow(dead_code)]

use std::path::PathBuf;
use std::time::{Instant, SystemTime};

use glam::Vec2;
use vibe_ui::draw::DrawContext;
use vibe_ui::event::{ButtonState, KeyCode, MouseButton, UiEvent};
use vibe_ui::widget::{Rect, Size};
use vibe_ui::widgets::{Dialog, DialogButton, DialogResult};
use vibe_ui::Theme;

use crate::state::RecentProject;

/// Time window for detecting double-clicks (in seconds).
const DOUBLE_CLICK_TIME: f32 = 0.3;

/// Height of each project item in the list.
const ITEM_HEIGHT: f32 = 60.0;

/// Padding inside each project item.
const ITEM_PADDING: f32 = 8.0;

/// Result of the Project Browser dialog.
#[derive(Debug, Clone)]
pub enum ProjectBrowserResult {
    /// User selected a project to open.
    OpenProject(PathBuf),
    /// User wants to create a new project.
    CreateNew,
    /// User wants to browse filesystem for a project.
    BrowseForProject,
    /// User cancelled the dialog.
    Cancelled,
}

/// Project Browser dialog for displaying and selecting recent projects.
///
/// Shows a list of recent projects with name, path, and last opened time.
/// Supports keyboard navigation, double-click to open, and various actions.
pub struct ProjectBrowserDialog {
    /// The underlying dialog (handles chrome).
    dialog: Dialog,
    /// List of recent projects to display.
    projects: Vec<RecentProject>,
    /// Currently selected project index.
    selected_index: Option<usize>,
    /// Currently hovered project index.
    hovered_index: Option<usize>,
    /// Last click time for double-click detection.
    last_click_time: Option<Instant>,
    /// Last clicked index for double-click detection.
    last_click_index: Option<usize>,
    /// Dialog result (if action taken).
    browser_result: Option<ProjectBrowserResult>,
    /// Scroll offset for the project list.
    scroll_offset: f32,
}

impl ProjectBrowserDialog {
    /// Creates a new Project Browser dialog.
    pub fn new() -> Self {
        let dialog = Dialog::new("Open Project")
            .with_size(550.0, 400.0)
            .with_button(DialogButton::custom("browse", "Open Other..."))
            .with_button(DialogButton::custom("new", "New Project").with_primary(true))
            .with_button(DialogButton::cancel());

        Self {
            dialog,
            projects: Vec::new(),
            selected_index: None,
            hovered_index: None,
            last_click_time: None,
            last_click_index: None,
            browser_result: None,
            scroll_offset: 0.0,
        }
    }

    /// Sets the list of recent projects to display.
    pub fn set_projects(&mut self, projects: Vec<RecentProject>) {
        self.projects = projects;
        // Reset selection if out of bounds
        if let Some(idx) = self.selected_index {
            if idx >= self.projects.len() {
                self.selected_index = if self.projects.is_empty() {
                    None
                } else {
                    Some(0)
                };
            }
        }
    }

    /// Shows the dialog centered on screen.
    pub fn show_centered(&mut self, screen_size: Size) {
        self.dialog.show_centered(screen_size);
        self.browser_result = None;
        self.selected_index = if self.projects.is_empty() {
            None
        } else {
            Some(0)
        };
        self.hovered_index = None;
        self.last_click_time = None;
        self.last_click_index = None;
        self.scroll_offset = 0.0;
    }

    /// Returns whether the dialog is visible.
    pub fn is_visible(&self) -> bool {
        self.dialog.is_visible()
    }

    /// Hides the dialog.
    pub fn hide(&mut self) {
        self.dialog.hide();
    }

    /// Returns the dialog result if an action was taken.
    pub fn take_result(&mut self) -> Option<ProjectBrowserResult> {
        self.browser_result.take()
    }

    /// Returns the list area rect (where projects are displayed).
    fn list_rect(&self) -> Rect {
        let content = self.dialog.content_rect();
        Rect::new(content.x, content.y, content.width, content.height)
    }

    /// Returns the rect for a project item at the given index.
    fn item_rect(&self, index: usize) -> Rect {
        let list = self.list_rect();
        let y = list.y + (index as f32 * ITEM_HEIGHT) - self.scroll_offset;
        Rect::new(list.x, y, list.width, ITEM_HEIGHT)
    }

    /// Returns the project index at the given position, if any.
    fn project_at_position(&self, position: Vec2) -> Option<usize> {
        let list = self.list_rect();
        if !list.contains(position) {
            return None;
        }

        let relative_y = position.y - list.y + self.scroll_offset;
        let index = (relative_y / ITEM_HEIGHT) as usize;

        if index < self.projects.len() {
            Some(index)
        } else {
            None
        }
    }

    /// Opens the currently selected project.
    fn open_selected(&mut self) {
        if let Some(idx) = self.selected_index {
            if let Some(project) = self.projects.get(idx) {
                self.browser_result = Some(ProjectBrowserResult::OpenProject(project.path.clone()));
                self.dialog.hide();
            }
        }
    }

    /// Moves selection up.
    fn select_previous(&mut self) {
        if self.projects.is_empty() {
            return;
        }

        self.selected_index = match self.selected_index {
            Some(0) => Some(0),
            Some(idx) => Some(idx - 1),
            None => Some(self.projects.len() - 1),
        };

        self.ensure_selected_visible();
    }

    /// Moves selection down.
    fn select_next(&mut self) {
        if self.projects.is_empty() {
            return;
        }

        self.selected_index = match self.selected_index {
            Some(idx) if idx + 1 < self.projects.len() => Some(idx + 1),
            Some(idx) => Some(idx),
            None => Some(0),
        };

        self.ensure_selected_visible();
    }

    /// Ensures the selected item is visible by adjusting scroll offset.
    fn ensure_selected_visible(&mut self) {
        let Some(idx) = self.selected_index else {
            return;
        };

        let list = self.list_rect();
        let item_top = idx as f32 * ITEM_HEIGHT;
        let item_bottom = item_top + ITEM_HEIGHT;

        // Scroll up if item is above visible area
        if item_top < self.scroll_offset {
            self.scroll_offset = item_top;
        }

        // Scroll down if item is below visible area
        if item_bottom > self.scroll_offset + list.height {
            self.scroll_offset = item_bottom - list.height;
        }

        // Clamp scroll offset
        self.clamp_scroll();
    }

    /// Clamps the scroll offset to valid bounds.
    fn clamp_scroll(&mut self) {
        let list = self.list_rect();
        let total_height = self.projects.len() as f32 * ITEM_HEIGHT;
        let max_scroll = (total_height - list.height).max(0.0);
        self.scroll_offset = self.scroll_offset.clamp(0.0, max_scroll);
    }

    /// Handles events for the dialog. Returns true if event was consumed.
    pub fn handle_event(&mut self, event: &UiEvent, screen_size: Size, theme: &Theme) -> bool {
        if !self.dialog.is_visible() {
            return false;
        }

        let list_rect = self.list_rect();

        // Handle project list interactions
        match event {
            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                ..
            } => {
                if list_rect.contains(*position) {
                    if let Some(idx) = self.project_at_position(*position) {
                        // Check for double-click
                        let now = Instant::now();
                        let is_double_click = self
                            .last_click_time
                            .map(|t| now.duration_since(t).as_secs_f32() < DOUBLE_CLICK_TIME)
                            .unwrap_or(false)
                            && self.last_click_index == Some(idx);

                        if is_double_click {
                            // Double-click: open project
                            self.selected_index = Some(idx);
                            self.open_selected();
                            return true;
                        }

                        // Single click: select
                        self.selected_index = Some(idx);
                        self.last_click_time = Some(now);
                        self.last_click_index = Some(idx);
                        return true;
                    }
                }
            }

            UiEvent::MouseMove { position } => {
                if list_rect.contains(*position) {
                    self.hovered_index = self.project_at_position(*position);
                } else {
                    self.hovered_index = None;
                }
            }

            UiEvent::MouseWheel { delta, position } => {
                if list_rect.contains(*position) {
                    self.scroll_offset -= delta.y * 30.0;
                    self.clamp_scroll();
                    return true;
                }
            }

            UiEvent::KeyDown { key, .. } => match key {
                KeyCode::Up => {
                    self.select_previous();
                    return true;
                }
                KeyCode::Down => {
                    self.select_next();
                    return true;
                }
                KeyCode::Enter => {
                    self.open_selected();
                    return true;
                }
                KeyCode::Escape => {
                    self.browser_result = Some(ProjectBrowserResult::Cancelled);
                    self.dialog.hide();
                    return true;
                }
                KeyCode::Home => {
                    if !self.projects.is_empty() {
                        self.selected_index = Some(0);
                        self.ensure_selected_visible();
                    }
                    return true;
                }
                KeyCode::End => {
                    if !self.projects.is_empty() {
                        self.selected_index = Some(self.projects.len() - 1);
                        self.ensure_selected_visible();
                    }
                    return true;
                }
                _ => {}
            },

            _ => {}
        }

        // Forward to base dialog for dragging/buttons
        let consumed = self.dialog.handle_event_at(event, screen_size, theme);

        // Check dialog result from button clicks
        match self.dialog.result() {
            DialogResult::Custom(id) if id == "browse" => {
                self.browser_result = Some(ProjectBrowserResult::BrowseForProject);
            }
            DialogResult::Custom(id) if id == "new" => {
                self.browser_result = Some(ProjectBrowserResult::CreateNew);
            }
            DialogResult::Cancelled => {
                self.browser_result = Some(ProjectBrowserResult::Cancelled);
            }
            _ => {}
        }

        consumed
    }

    /// Draws the dialog as an overlay.
    pub fn draw_overlay(&self, ctx: &mut DrawContext, screen_size: Size) {
        if !self.dialog.is_visible() {
            return;
        }

        // Draw base dialog chrome
        self.dialog.draw_overlay(ctx, screen_size);

        // Draw project list content
        self.draw_project_list(ctx);
    }

    /// Draws the project list.
    fn draw_project_list(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;
        let list = self.list_rect();

        // Draw background for the list area
        ctx.rounded_rect(list, theme.background_secondary, theme.border_radius_small);
        ctx.rounded_rect_outline(list, theme.border, 1.0, theme.border_radius_small);

        if self.projects.is_empty() {
            // Show empty state message
            let msg = "No recent projects";
            let font_size = theme.font_size;
            let text_width = msg.len() as f32 * font_size * 0.6;
            let text_x = list.x + (list.width - text_width) / 2.0;
            let text_y = list.y + (list.height - font_size) / 2.0;
            ctx.text(
                msg,
                Vec2::new(text_x, text_y),
                font_size,
                theme.foreground_disabled,
            );
            return;
        }

        // Draw each visible project item
        for (idx, project) in self.projects.iter().enumerate() {
            let item_rect = self.item_rect(idx);

            // Skip items outside visible area
            if item_rect.y + item_rect.height < list.y || item_rect.y > list.y + list.height {
                continue;
            }

            self.draw_project_item(ctx, &item_rect, project, idx);
        }
    }

    /// Draws a single project item.
    fn draw_project_item(
        &self,
        ctx: &mut DrawContext,
        rect: &Rect,
        project: &RecentProject,
        index: usize,
    ) {
        let theme = ctx.theme;
        let is_selected = self.selected_index == Some(index);
        let is_hovered = self.hovered_index == Some(index);

        // Background based on state
        let bg_color = if is_selected {
            theme.accent
        } else if is_hovered {
            theme.background_hover
        } else {
            theme.background_secondary
        };

        // Clip to list area
        let list = self.list_rect();
        let clipped = Rect::new(
            rect.x.max(list.x),
            rect.y.max(list.y),
            rect.width.min(list.x + list.width - rect.x),
            (rect.y + rect.height).min(list.y + list.height) - rect.y.max(list.y),
        );

        if clipped.height <= 0.0 || clipped.width <= 0.0 {
            return;
        }

        // Draw item background (with padding from edges)
        let padded_rect = Rect::new(
            rect.x + 2.0,
            rect.y + 2.0,
            rect.width - 4.0,
            rect.height - 4.0,
        );
        ctx.rounded_rect(padded_rect, bg_color, theme.border_radius_small);

        // Text colors
        let primary_color = if is_selected {
            theme.foreground
        } else {
            theme.foreground
        };
        let secondary_color = if is_selected {
            theme.foreground
        } else {
            theme.foreground_disabled
        };

        let font_size = theme.font_size;
        let small_font_size = theme.font_size_small;

        // Project name (primary text)
        let name_y = rect.y + ITEM_PADDING;
        if name_y >= list.y && name_y + font_size <= list.y + list.height {
            ctx.text(
                &project.name,
                Vec2::new(rect.x + ITEM_PADDING, name_y),
                font_size,
                primary_color,
            );
        }

        // Project path (secondary text)
        let path_str = project.path.display().to_string();
        let path_y = rect.y + ITEM_PADDING + font_size + 4.0;
        if path_y >= list.y && path_y + small_font_size <= list.y + list.height {
            ctx.text(
                &path_str,
                Vec2::new(rect.x + ITEM_PADDING, path_y),
                small_font_size,
                secondary_color,
            );
        }

        // Last opened time (tertiary text)
        let time_str = format_relative_time(project.last_opened);
        let time_y = rect.y + ITEM_PADDING + font_size + 4.0 + small_font_size + 2.0;
        if time_y >= list.y && time_y + small_font_size <= list.y + list.height {
            ctx.text(
                &time_str,
                Vec2::new(rect.x + ITEM_PADDING, time_y),
                small_font_size,
                secondary_color,
            );
        }
    }
}

impl Default for ProjectBrowserDialog {
    fn default() -> Self {
        Self::new()
    }
}

/// Formats a SystemTime as a human-readable relative time string.
fn format_relative_time(time: SystemTime) -> String {
    let Ok(elapsed) = time.elapsed() else {
        return "Unknown".to_string();
    };

    let secs = elapsed.as_secs();

    if secs < 60 {
        return "Just now".to_string();
    }

    let mins = secs / 60;
    if mins < 60 {
        return if mins == 1 {
            "1 minute ago".to_string()
        } else {
            format!("{} minutes ago", mins)
        };
    }

    let hours = mins / 60;
    if hours < 24 {
        return if hours == 1 {
            "1 hour ago".to_string()
        } else {
            format!("{} hours ago", hours)
        };
    }

    let days = hours / 24;
    if days < 7 {
        return if days == 1 {
            "Yesterday".to_string()
        } else {
            format!("{} days ago", days)
        };
    }

    let weeks = days / 7;
    if weeks < 4 {
        return if weeks == 1 {
            "1 week ago".to_string()
        } else {
            format!("{} weeks ago", weeks)
        };
    }

    let months = days / 30;
    if months < 12 {
        return if months == 1 {
            "1 month ago".to_string()
        } else {
            format!("{} months ago", months)
        };
    }

    let years = days / 365;
    if years == 1 {
        "1 year ago".to_string()
    } else {
        format!("{} years ago", years)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    #[test]
    fn test_project_browser_dialog_new() {
        let dialog = ProjectBrowserDialog::new();
        assert!(!dialog.is_visible());
        assert!(dialog.browser_result.is_none());
        assert!(dialog.projects.is_empty());
        assert!(dialog.selected_index.is_none());
    }

    #[test]
    fn test_project_browser_dialog_set_projects() {
        let mut dialog = ProjectBrowserDialog::new();

        let projects = vec![
            RecentProject::new("Project A".to_string(), PathBuf::from("/path/to/a")),
            RecentProject::new("Project B".to_string(), PathBuf::from("/path/to/b")),
        ];

        dialog.set_projects(projects);
        assert_eq!(dialog.projects.len(), 2);
    }

    #[test]
    fn test_project_browser_dialog_show() {
        let mut dialog = ProjectBrowserDialog::new();

        let projects = vec![RecentProject::new(
            "Project A".to_string(),
            PathBuf::from("/path/to/a"),
        )];
        dialog.set_projects(projects);

        dialog.show_centered(Size::new(800.0, 600.0));

        assert!(dialog.is_visible());
        assert_eq!(dialog.selected_index, Some(0));
        assert!(dialog.browser_result.is_none());
    }

    #[test]
    fn test_project_browser_dialog_show_empty() {
        let mut dialog = ProjectBrowserDialog::new();
        dialog.show_centered(Size::new(800.0, 600.0));

        assert!(dialog.is_visible());
        assert!(dialog.selected_index.is_none());
    }

    #[test]
    fn test_project_browser_select_navigation() {
        let mut dialog = ProjectBrowserDialog::new();

        let projects = vec![
            RecentProject::new("Project A".to_string(), PathBuf::from("/path/to/a")),
            RecentProject::new("Project B".to_string(), PathBuf::from("/path/to/b")),
            RecentProject::new("Project C".to_string(), PathBuf::from("/path/to/c")),
        ];
        dialog.set_projects(projects);
        dialog.show_centered(Size::new(800.0, 600.0));

        assert_eq!(dialog.selected_index, Some(0));

        dialog.select_next();
        assert_eq!(dialog.selected_index, Some(1));

        dialog.select_next();
        assert_eq!(dialog.selected_index, Some(2));

        // Should not go past the last item
        dialog.select_next();
        assert_eq!(dialog.selected_index, Some(2));

        dialog.select_previous();
        assert_eq!(dialog.selected_index, Some(1));

        dialog.select_previous();
        assert_eq!(dialog.selected_index, Some(0));

        // Should not go before the first item
        dialog.select_previous();
        assert_eq!(dialog.selected_index, Some(0));
    }

    #[test]
    fn test_project_browser_result() {
        let mut dialog = ProjectBrowserDialog::new();
        assert!(dialog.take_result().is_none());

        dialog.browser_result = Some(ProjectBrowserResult::CreateNew);
        let result = dialog.take_result();
        assert!(matches!(result, Some(ProjectBrowserResult::CreateNew)));

        // Should be None after take
        assert!(dialog.take_result().is_none());
    }

    #[test]
    fn test_format_relative_time_just_now() {
        let time = SystemTime::now();
        assert_eq!(format_relative_time(time), "Just now");
    }

    #[test]
    fn test_format_relative_time_minutes() {
        let time = SystemTime::now() - Duration::from_secs(60);
        assert_eq!(format_relative_time(time), "1 minute ago");

        let time = SystemTime::now() - Duration::from_secs(5 * 60);
        assert_eq!(format_relative_time(time), "5 minutes ago");
    }

    #[test]
    fn test_format_relative_time_hours() {
        let time = SystemTime::now() - Duration::from_secs(60 * 60);
        assert_eq!(format_relative_time(time), "1 hour ago");

        let time = SystemTime::now() - Duration::from_secs(3 * 60 * 60);
        assert_eq!(format_relative_time(time), "3 hours ago");
    }

    #[test]
    fn test_format_relative_time_days() {
        let time = SystemTime::now() - Duration::from_secs(24 * 60 * 60);
        assert_eq!(format_relative_time(time), "Yesterday");

        let time = SystemTime::now() - Duration::from_secs(3 * 24 * 60 * 60);
        assert_eq!(format_relative_time(time), "3 days ago");
    }

    #[test]
    fn test_format_relative_time_weeks() {
        let time = SystemTime::now() - Duration::from_secs(7 * 24 * 60 * 60);
        assert_eq!(format_relative_time(time), "1 week ago");

        let time = SystemTime::now() - Duration::from_secs(14 * 24 * 60 * 60);
        assert_eq!(format_relative_time(time), "2 weeks ago");
    }
}
