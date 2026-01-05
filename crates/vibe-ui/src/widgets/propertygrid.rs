//! `PropertyGrid` widget - displays a list of editable properties in label: value format.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// A value that can be displayed and edited in the property grid.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    /// A boolean toggle value.
    Bool(bool),
    /// A floating-point number.
    Float(f32),
    /// A 3D vector (e.g., position, rotation, scale).
    Vec3([f32; 3]),
    /// A string value.
    String(String),
    /// An RGBA color value.
    Color([f32; 4]),
}

impl PropertyValue {
    /// Returns a display string for this value.
    #[must_use]
    pub fn display_string(&self) -> String {
        match self {
            PropertyValue::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            PropertyValue::Float(f) => {
                // Normalize -0.0 to 0.0 for cleaner display
                let display_val = if *f == 0.0 { 0.0 } else { *f };
                format!("{display_val:.3}")
            }
            PropertyValue::Vec3(v) => {
                // Normalize -0.0 to 0.0 for cleaner display
                let v0 = if v[0] == 0.0 { 0.0 } else { v[0] };
                let v1 = if v[1] == 0.0 { 0.0 } else { v[1] };
                let v2 = if v[2] == 0.0 { 0.0 } else { v[2] };
                format!("({v0:.2}, {v1:.2}, {v2:.2})")
            }
            PropertyValue::String(s) => s.clone(),
            PropertyValue::Color(c) => {
                format!(
                    "#{:02X}{:02X}{:02X}{:02X}",
                    (c[0] * 255.0) as u8,
                    (c[1] * 255.0) as u8,
                    (c[2] * 255.0) as u8,
                    (c[3] * 255.0) as u8
                )
            }
        }
    }
}

/// A single property in the property grid.
#[derive(Debug, Clone)]
pub struct Property {
    /// The property name/label.
    pub name: String,
    /// The property value.
    pub value: PropertyValue,
    /// Whether this property is read-only.
    pub readonly: bool,
}

impl Property {
    /// Creates a new property with the given name and value.
    pub fn new(name: impl Into<String>, value: PropertyValue) -> Self {
        Self {
            name: name.into(),
            value,
            readonly: false,
        }
    }

    /// Sets this property as read-only.
    #[must_use]
    pub fn with_readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }
}

/// A collapsible section containing properties.
#[derive(Debug, Clone)]
pub struct PropertySection {
    /// Section name/header.
    pub name: String,
    /// Whether this section is expanded.
    pub expanded: bool,
    /// Properties within this section.
    pub properties: Vec<Property>,
}

impl PropertySection {
    /// Creates a new section with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            expanded: true,
            properties: Vec::new(),
        }
    }

    /// Sets whether the section is initially expanded.
    #[must_use]
    pub fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Adds a property to this section.
    #[must_use]
    pub fn with_property(mut self, property: Property) -> Self {
        self.properties.push(property);
        self
    }

    /// Sets the properties for this section.
    #[must_use]
    pub fn with_properties(mut self, properties: Vec<Property>) -> Self {
        self.properties = properties;
        self
    }

    /// Toggles the expanded state.
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }
}

/// Events emitted when properties change.
#[derive(Debug, Clone)]
pub enum PropertyEvent {
    /// A property value was changed.
    Changed {
        /// The section name containing the property.
        section: String,
        /// The property name that changed.
        name: String,
        /// The new value.
        value: PropertyValue,
    },
    /// A section was expanded.
    SectionExpanded(String),
    /// A section was collapsed.
    SectionCollapsed(String),
    /// A property was selected.
    Selected {
        /// The section name.
        section: String,
        /// The property name.
        name: String,
    },
}

/// A property grid widget for displaying and editing properties in an inspector panel.
///
/// Displays properties in a two-column layout with labels on the left and values on the right.
/// Supports collapsible sections for grouping related properties.
pub struct PropertyGrid {
    base: WidgetBase,
    /// Property sections.
    pub sections: Vec<PropertySection>,
    /// Pending events to be consumed.
    pending_events: Vec<PropertyEvent>,
    /// Currently selected property (section index, property index).
    selected: Option<(usize, usize)>,
    /// Currently hovered row (section index, property index) or section header (section index, None).
    hovered: Option<(usize, Option<usize>)>,
    /// Row height in pixels.
    pub row_height: f32,
    /// Section header height in pixels.
    pub header_height: f32,
    /// Label column width ratio (0.0-1.0).
    pub label_ratio: f32,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom header background color.
    pub header_color: Option<Color>,
    /// Custom selection color.
    pub selection_color: Option<Color>,
    /// Custom hover color.
    pub hover_color: Option<Color>,
}

impl PropertyGrid {
    /// Creates a new empty property grid.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("PropertyGrid").with_focusable(true),
            sections: Vec::new(),
            pending_events: Vec::new(),
            selected: None,
            hovered: None,
            row_height: 24.0,
            header_height: 28.0,
            label_ratio: 0.4,
            text_color: None,
            header_color: None,
            selection_color: None,
            hover_color: None,
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Adds a section to the property grid.
    #[must_use]
    pub fn with_section(mut self, section: PropertySection) -> Self {
        self.sections.push(section);
        self
    }

    /// Sets all sections.
    #[must_use]
    pub fn with_sections(mut self, sections: Vec<PropertySection>) -> Self {
        self.sections = sections;
        self
    }

    /// Sets the row height.
    #[must_use]
    pub fn with_row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// Sets the header height.
    #[must_use]
    pub fn with_header_height(mut self, height: f32) -> Self {
        self.header_height = height;
        self
    }

    /// Sets the label column width ratio (0.0-1.0).
    #[must_use]
    pub fn with_label_ratio(mut self, ratio: f32) -> Self {
        self.label_ratio = ratio.clamp(0.1, 0.9);
        self
    }

    /// Sets the text color.
    #[must_use]
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Sets the header background color.
    #[must_use]
    pub fn with_header_color(mut self, color: Color) -> Self {
        self.header_color = Some(color);
        self
    }

    /// Sets the selection color.
    #[must_use]
    pub fn with_selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    /// Sets the hover color.
    #[must_use]
    pub fn with_hover_color(mut self, color: Color) -> Self {
        self.hover_color = Some(color);
        self
    }

    /// Returns the currently selected property info (section name, property name).
    #[must_use]
    pub fn selected(&self) -> Option<(&str, &str)> {
        self.selected.map(|(si, pi)| {
            let section = &self.sections[si];
            let property = &section.properties[pi];
            (section.name.as_str(), property.name.as_str())
        })
    }

    /// Sets the selected property by section and property indices.
    pub fn set_selected(&mut self, selection: Option<(usize, usize)>) {
        self.selected = selection;
    }

    /// Clears the selection.
    pub fn clear_selection(&mut self) {
        self.selected = None;
    }

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<PropertyEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns `true` if there are pending events.
    #[must_use]
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Finds a property by section and property name.
    #[must_use]
    pub fn find_property(&self, section: &str, name: &str) -> Option<&Property> {
        self.sections
            .iter()
            .find(|s| s.name == section)?
            .properties
            .iter()
            .find(|p| p.name == name)
    }

    /// Finds a mutable property by section and property name.
    pub fn find_property_mut(&mut self, section: &str, name: &str) -> Option<&mut Property> {
        self.sections
            .iter_mut()
            .find(|s| s.name == section)?
            .properties
            .iter_mut()
            .find(|p| p.name == name)
    }

    /// Updates a property value programmatically.
    pub fn set_property_value(&mut self, section: &str, name: &str, value: PropertyValue) {
        if let Some(prop) = self.find_property_mut(section, name) {
            prop.value = value;
        }
    }

    /// Expands a section by name.
    pub fn expand_section(&mut self, section: &str) {
        if let Some(s) = self.sections.iter_mut().find(|s| s.name == section) {
            if !s.expanded {
                s.expanded = true;
                self.pending_events
                    .push(PropertyEvent::SectionExpanded(section.to_string()));
            }
        }
    }

    /// Collapses a section by name.
    pub fn collapse_section(&mut self, section: &str) {
        if let Some(s) = self.sections.iter_mut().find(|s| s.name == section) {
            if s.expanded {
                s.expanded = false;
                self.pending_events
                    .push(PropertyEvent::SectionCollapsed(section.to_string()));
            }
        }
    }

    /// Toggles a section's expanded state by name.
    pub fn toggle_section(&mut self, section: &str) {
        if let Some(s) = self.sections.iter_mut().find(|s| s.name == section) {
            s.expanded = !s.expanded;
            if s.expanded {
                self.pending_events
                    .push(PropertyEvent::SectionExpanded(section.to_string()));
            } else {
                self.pending_events
                    .push(PropertyEvent::SectionCollapsed(section.to_string()));
            }
        }
    }

    /// Expands all sections.
    pub fn expand_all(&mut self) {
        for section in &mut self.sections {
            section.expanded = true;
        }
    }

    /// Collapses all sections.
    pub fn collapse_all(&mut self) {
        for section in &mut self.sections {
            section.expanded = false;
        }
    }

    /// Calculates the total height of the property grid.
    fn calculate_total_height(&self) -> f32 {
        let mut height = 0.0;
        for section in &self.sections {
            height += self.header_height;
            if section.expanded {
                height += section.properties.len() as f32 * self.row_height;
            }
        }
        height
    }

    /// Finds which row is at the given Y position.
    /// Returns (`section_index`, `Some(property_index)`) for a property row,
    /// or (`section_index`, None) for a section header.
    fn row_at_y(&self, y: f32) -> Option<(usize, Option<usize>)> {
        let mut current_y = 0.0;

        for (si, section) in self.sections.iter().enumerate() {
            // Check if in header
            if y >= current_y && y < current_y + self.header_height {
                return Some((si, None));
            }
            current_y += self.header_height;

            if section.expanded {
                for pi in 0..section.properties.len() {
                    if y >= current_y && y < current_y + self.row_height {
                        return Some((si, Some(pi)));
                    }
                    current_y += self.row_height;
                }
            }
        }
        None
    }

    /// Calculates the value column rect for a property.
    fn value_rect(&self, row_rect: Rect) -> Rect {
        let label_width = row_rect.width * self.label_ratio;
        Rect::new(
            row_rect.x + label_width,
            row_rect.y,
            row_rect.width - label_width,
            row_rect.height,
        )
    }

    /// Checks if a click is on a boolean checkbox.
    fn is_checkbox_click(&self, x: f32, row_rect: Rect) -> bool {
        let value_rect = self.value_rect(row_rect);
        let checkbox_size = self.row_height - 8.0;
        let checkbox_x = value_rect.x + 4.0;
        x >= checkbox_x && x < checkbox_x + checkbox_size
    }
}

impl Default for PropertyGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for PropertyGrid {
    impl_widget_base!(PropertyGrid);

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        Size::new(250.0, self.calculate_total_height())
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                let rect = self.base.rect;
                if rect.contains(*position) {
                    let local_y = position.y - rect.y;
                    self.hovered = self.row_at_y(local_y);
                    EventResponse::Handled
                } else {
                    self.hovered = None;
                    EventResponse::Ignored
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                let rect = self.base.rect;
                if !rect.contains(*position) {
                    return EventResponse::Ignored;
                }

                let local_x = position.x - rect.x;
                let local_y = position.y - rect.y;

                if let Some((si, prop_idx)) = self.row_at_y(local_y) {
                    match prop_idx {
                        None => {
                            // Clicked on section header - toggle expand/collapse
                            let section_name = self.sections[si].name.clone();
                            self.toggle_section(&section_name);
                            EventResponse::Handled
                        }
                        Some(pi) => {
                            let section = &self.sections[si];
                            let property = &section.properties[pi];

                            // Select the property
                            if self.selected != Some((si, pi)) {
                                self.selected = Some((si, pi));
                                self.pending_events.push(PropertyEvent::Selected {
                                    section: section.name.clone(),
                                    name: property.name.clone(),
                                });
                            }

                            // Handle boolean toggle
                            if !property.readonly {
                                if let PropertyValue::Bool(current) = property.value {
                                    // Calculate row rect for checkbox hit testing
                                    let mut y_offset = 0.0;
                                    for s in 0..si {
                                        y_offset += self.header_height;
                                        if self.sections[s].expanded {
                                            y_offset += self.sections[s].properties.len() as f32
                                                * self.row_height;
                                        }
                                    }
                                    y_offset += self.header_height;
                                    y_offset += pi as f32 * self.row_height;

                                    let row_rect =
                                        Rect::new(0.0, y_offset, rect.width, self.row_height);

                                    if self.is_checkbox_click(local_x, row_rect) {
                                        let new_value = PropertyValue::Bool(!current);
                                        let section_name = self.sections[si].name.clone();
                                        let prop_name =
                                            self.sections[si].properties[pi].name.clone();

                                        self.sections[si].properties[pi].value = new_value.clone();
                                        self.pending_events.push(PropertyEvent::Changed {
                                            section: section_name,
                                            name: prop_name,
                                            value: new_value,
                                        });
                                    }
                                }
                            }

                            EventResponse::Handled
                        }
                    }
                } else {
                    EventResponse::Ignored
                }
            }

            UiEvent::FocusLost => {
                self.hovered = None;
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Draw background
        ctx.rect(rect, theme.background_secondary);

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let header_color = self.header_color.unwrap_or(theme.background_active);
        let selection_color = self.selection_color.unwrap_or(theme.accent.with_alpha(0.3));
        let hover_color = self.hover_color.unwrap_or(theme.background_hover);
        let font_size = theme.font_size;
        let font_size_small = theme.font_size_small;

        let label_width = rect.width * self.label_ratio;
        let value_width = rect.width - label_width;

        let mut y_offset = 0.0;

        for (si, section) in self.sections.iter().enumerate() {
            // Draw section header
            let header_rect = Rect::new(rect.x, rect.y + y_offset, rect.width, self.header_height);

            ctx.rect(header_rect, header_color);

            // Draw expand/collapse arrow
            let arrow = if section.expanded {
                "\u{25BC}" // Down arrow
            } else {
                "\u{25B6}" // Right arrow
            };
            let arrow_x = rect.x + theme.spacing_sm;
            let arrow_y = header_rect.y + (self.header_height - font_size) * 0.5;
            ctx.text(
                arrow,
                Vec2::new(arrow_x, arrow_y),
                font_size * 0.8,
                theme.foreground_secondary,
            );

            // Draw section name
            let header_text_x = rect.x + theme.spacing_lg;
            let header_text_y = header_rect.y + (self.header_height - font_size) * 0.5;
            ctx.text(
                &section.name,
                Vec2::new(header_text_x, header_text_y),
                font_size,
                text_color,
            );

            // Draw header bottom border
            let border_rect = Rect::new(
                rect.x,
                header_rect.y + self.header_height - 1.0,
                rect.width,
                1.0,
            );
            ctx.rect(border_rect, theme.border);

            y_offset += self.header_height;

            // Draw properties if expanded
            if section.expanded {
                for (pi, property) in section.properties.iter().enumerate() {
                    let row_rect =
                        Rect::new(rect.x, rect.y + y_offset, rect.width, self.row_height);

                    // Draw selection/hover background
                    if self.selected == Some((si, pi)) {
                        ctx.rect(row_rect, selection_color);
                    } else if self.hovered == Some((si, Some(pi))) {
                        ctx.rect(row_rect, hover_color);
                    }

                    // Draw separator line
                    let sep_rect =
                        Rect::new(rect.x + label_width, row_rect.y, 1.0, self.row_height);
                    ctx.rect(sep_rect, theme.border.with_alpha(0.5));

                    // Draw property label
                    let label_x = rect.x + theme.spacing_md;
                    let label_y = row_rect.y + (self.row_height - font_size_small) * 0.5;
                    let label_color = if property.readonly {
                        theme.foreground_secondary
                    } else {
                        text_color
                    };
                    ctx.text(
                        &property.name,
                        Vec2::new(label_x, label_y),
                        font_size_small,
                        label_color,
                    );

                    // Draw property value
                    let value_x = rect.x + label_width + theme.spacing_sm;
                    let value_y = row_rect.y + (self.row_height - font_size_small) * 0.5;

                    self.draw_property_value(
                        ctx,
                        &property.value,
                        Rect::new(
                            rect.x + label_width,
                            row_rect.y,
                            value_width,
                            self.row_height,
                        ),
                        property.readonly,
                        value_x,
                        value_y,
                        font_size_small,
                        text_color,
                    );

                    // Draw row bottom border
                    let row_border =
                        Rect::new(rect.x, row_rect.y + self.row_height - 1.0, rect.width, 1.0);
                    ctx.rect(row_border, theme.border.with_alpha(0.3));

                    y_offset += self.row_height;
                }
            }
        }
    }
}

impl PropertyGrid {
    /// Draws the value portion of a property row.
    fn draw_property_value(
        &self,
        ctx: &mut DrawContext,
        value: &PropertyValue,
        value_rect: Rect,
        readonly: bool,
        value_x: f32,
        value_y: f32,
        font_size: f32,
        text_color: Color,
    ) {
        let theme = ctx.theme;
        let dimmed_color = if readonly {
            theme.foreground_disabled
        } else {
            text_color
        };

        match value {
            PropertyValue::Bool(b) => {
                // Draw checkbox
                let checkbox_size = self.row_height - 10.0;
                let checkbox_x = value_rect.x + 4.0;
                let checkbox_y = value_rect.y + (self.row_height - checkbox_size) * 0.5;
                let checkbox_rect = Rect::new(checkbox_x, checkbox_y, checkbox_size, checkbox_size);

                // Checkbox background
                ctx.rounded_rect(checkbox_rect, theme.background, theme.border_radius_small);
                ctx.rounded_rect_outline(
                    checkbox_rect,
                    theme.border,
                    1.0,
                    theme.border_radius_small,
                );

                // Checkmark if checked
                if *b {
                    let inner_rect = Rect::new(
                        checkbox_x + 3.0,
                        checkbox_y + 3.0,
                        checkbox_size - 6.0,
                        checkbox_size - 6.0,
                    );
                    ctx.rounded_rect(inner_rect, theme.accent, theme.border_radius_small);
                }
            }

            PropertyValue::Float(f) => {
                ctx.text(
                    format!("{f:.3}"),
                    Vec2::new(value_x, value_y),
                    font_size,
                    dimmed_color,
                );
            }

            PropertyValue::Vec3(v) => {
                // Draw X, Y, Z components with labels
                let component_width = (value_rect.width - theme.spacing_sm * 4.0) / 3.0;
                let labels = ["X", "Y", "Z"];
                let label_colors = [
                    Color::from_hex("#ef4444").unwrap_or(Color::RED), // Red for X
                    Color::from_hex("#22c55e").unwrap_or(Color::GREEN), // Green for Y
                    Color::from_hex("#3b82f6").unwrap_or(Color::BLUE), // Blue for Z
                ];

                for (i, (component, label)) in v.iter().zip(labels.iter()).enumerate() {
                    let comp_x = value_rect.x + theme.spacing_sm + i as f32 * component_width;

                    // Draw label
                    ctx.text(
                        *label,
                        Vec2::new(comp_x, value_y),
                        font_size * 0.9,
                        label_colors[i],
                    );

                    // Draw value (normalize -0.0 to 0.0 for cleaner display)
                    let display_val = if *component == 0.0 { 0.0 } else { *component };
                    let val_x = comp_x + font_size * 0.8;
                    ctx.text(
                        format!("{display_val:.1}"),
                        Vec2::new(val_x, value_y),
                        font_size * 0.9,
                        dimmed_color,
                    );
                }
            }

            PropertyValue::String(s) => {
                // Truncate if too long
                let max_chars =
                    ((value_rect.width - theme.spacing_sm * 2.0) / (font_size * 0.6)) as usize;
                let display = if s.len() > max_chars {
                    format!("{}...", &s[..max_chars.saturating_sub(3)])
                } else {
                    s.clone()
                };
                ctx.text(
                    &display,
                    Vec2::new(value_x, value_y),
                    font_size,
                    dimmed_color,
                );
            }

            PropertyValue::Color(c) => {
                // Draw color preview swatch
                let swatch_size = self.row_height - 8.0;
                let swatch_x = value_rect.x + 4.0;
                let swatch_y = value_rect.y + (self.row_height - swatch_size) * 0.5;
                let swatch_rect = Rect::new(swatch_x, swatch_y, swatch_size, swatch_size);

                // Draw checkerboard pattern background for transparency
                let checker_size = swatch_size / 2.0;
                let light_checker = Color::from_hex("#cccccc").unwrap_or(Color::WHITE);
                let dark_checker = Color::from_hex("#999999").unwrap_or(Color::WHITE);

                ctx.rect(
                    Rect::new(swatch_x, swatch_y, checker_size, checker_size),
                    light_checker,
                );
                ctx.rect(
                    Rect::new(
                        swatch_x + checker_size,
                        swatch_y,
                        checker_size,
                        checker_size,
                    ),
                    dark_checker,
                );
                ctx.rect(
                    Rect::new(
                        swatch_x,
                        swatch_y + checker_size,
                        checker_size,
                        checker_size,
                    ),
                    dark_checker,
                );
                ctx.rect(
                    Rect::new(
                        swatch_x + checker_size,
                        swatch_y + checker_size,
                        checker_size,
                        checker_size,
                    ),
                    light_checker,
                );

                // Draw actual color on top
                ctx.rounded_rect(swatch_rect, Color::new(c[0], c[1], c[2], c[3]), 2.0);

                // Draw border
                ctx.rounded_rect_outline(swatch_rect, theme.border, 1.0, 2.0);

                // Draw hex value
                let hex_x = swatch_x + swatch_size + theme.spacing_sm;
                let hex_str = format!(
                    "#{:02X}{:02X}{:02X}",
                    (c[0] * 255.0) as u8,
                    (c[1] * 255.0) as u8,
                    (c[2] * 255.0) as u8
                );
                ctx.text(
                    &hex_str,
                    Vec2::new(hex_x, value_y),
                    font_size * 0.9,
                    dimmed_color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_value_display() {
        assert_eq!(PropertyValue::Bool(true).display_string(), "true");
        assert_eq!(PropertyValue::Bool(false).display_string(), "false");
        assert_eq!(PropertyValue::Float(3.14159).display_string(), "3.142");
        assert_eq!(
            PropertyValue::Vec3([1.0, 2.0, 3.0]).display_string(),
            "(1.00, 2.00, 3.00)"
        );
        assert_eq!(
            PropertyValue::String("hello".to_string()).display_string(),
            "hello"
        );
        assert_eq!(
            PropertyValue::Color([1.0, 0.0, 0.0, 1.0]).display_string(),
            "#FF0000FF"
        );
    }

    #[test]
    fn property_creation() {
        let prop = Property::new("Position", PropertyValue::Vec3([0.0, 1.0, 2.0]));
        assert_eq!(prop.name, "Position");
        assert!(!prop.readonly);

        let readonly_prop = prop.clone().with_readonly(true);
        assert!(readonly_prop.readonly);
    }

    #[test]
    fn section_creation() {
        let section = PropertySection::new("Transform")
            .with_expanded(true)
            .with_property(Property::new(
                "Position",
                PropertyValue::Vec3([0.0, 0.0, 0.0]),
            ))
            .with_property(Property::new(
                "Rotation",
                PropertyValue::Vec3([0.0, 0.0, 0.0]),
            ));

        assert_eq!(section.name, "Transform");
        assert!(section.expanded);
        assert_eq!(section.properties.len(), 2);
    }

    #[test]
    fn section_toggle() {
        let mut section = PropertySection::new("Test").with_expanded(true);
        assert!(section.expanded);

        section.toggle();
        assert!(!section.expanded);

        section.toggle();
        assert!(section.expanded);
    }

    #[test]
    fn property_grid_creation() {
        let grid = PropertyGrid::new()
            .with_section(
                PropertySection::new("Transform").with_property(Property::new(
                    "Position",
                    PropertyValue::Vec3([0.0, 0.0, 0.0]),
                )),
            )
            .with_section(
                PropertySection::new("Material").with_property(Property::new(
                    "Color",
                    PropertyValue::Color([1.0, 1.0, 1.0, 1.0]),
                )),
            );

        assert_eq!(grid.sections.len(), 2);
        assert!(grid.selected().is_none());
    }

    #[test]
    fn property_grid_find_property() {
        let grid =
            PropertyGrid::new().with_section(PropertySection::new("Transform").with_property(
                Property::new("Position", PropertyValue::Vec3([1.0, 2.0, 3.0])),
            ));

        let prop = grid.find_property("Transform", "Position");
        assert!(prop.is_some());
        let prop = prop.unwrap();
        assert_eq!(prop.name, "Position");
        assert!(matches!(prop.value, PropertyValue::Vec3([1.0, 2.0, 3.0])));

        assert!(grid.find_property("Transform", "NonExistent").is_none());
        assert!(grid.find_property("NonExistent", "Position").is_none());
    }

    #[test]
    fn property_grid_set_value() {
        let mut grid = PropertyGrid::new().with_section(
            PropertySection::new("Transform")
                .with_property(Property::new("Visible", PropertyValue::Bool(true))),
        );

        grid.set_property_value("Transform", "Visible", PropertyValue::Bool(false));

        let prop = grid.find_property("Transform", "Visible").unwrap();
        assert!(matches!(prop.value, PropertyValue::Bool(false)));
    }

    #[test]
    fn property_grid_section_operations() {
        let mut grid =
            PropertyGrid::new().with_section(PropertySection::new("Test").with_expanded(true));

        assert!(grid.sections[0].expanded);

        grid.collapse_section("Test");
        assert!(!grid.sections[0].expanded);

        let events = grid.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], PropertyEvent::SectionCollapsed(ref s) if s == "Test"));

        grid.expand_section("Test");
        assert!(grid.sections[0].expanded);

        let events = grid.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], PropertyEvent::SectionExpanded(ref s) if s == "Test"));
    }

    #[test]
    fn property_grid_selection() {
        let mut grid = PropertyGrid::new().with_section(
            PropertySection::new("Section1")
                .with_property(Property::new("Prop1", PropertyValue::Bool(true)))
                .with_property(Property::new("Prop2", PropertyValue::Float(0.0))),
        );

        grid.set_selected(Some((0, 1)));
        let selected = grid.selected();
        assert!(selected.is_some());
        let (section, prop) = selected.unwrap();
        assert_eq!(section, "Section1");
        assert_eq!(prop, "Prop2");

        grid.clear_selection();
        assert!(grid.selected().is_none());
    }

    #[test]
    fn property_grid_calculate_height() {
        let grid = PropertyGrid::new()
            .with_row_height(24.0)
            .with_header_height(28.0)
            .with_section(
                PropertySection::new("Section1")
                    .with_expanded(true)
                    .with_property(Property::new("P1", PropertyValue::Bool(true)))
                    .with_property(Property::new("P2", PropertyValue::Bool(false))),
            )
            .with_section(
                PropertySection::new("Section2")
                    .with_expanded(false)
                    .with_property(Property::new("P3", PropertyValue::Float(0.0))),
            );

        // Section1: header (28) + 2 props (48) = 76
        // Section2: header (28) + 0 visible = 28 (collapsed)
        // Total: 104
        assert_eq!(grid.calculate_total_height(), 104.0);
    }
}
