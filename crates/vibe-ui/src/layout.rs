//! Layout system integration with taffy.

use taffy::prelude::*;

/// Layout style properties for a widget.
///
/// This wraps taffy's `Style` with a more ergonomic API.
#[derive(Debug, Clone)]
pub struct LayoutStyle {
    /// The underlying taffy style.
    pub(crate) style: Style,
}

impl Default for LayoutStyle {
    fn default() -> Self {
        Self {
            style: Style::default(),
        }
    }
}

impl LayoutStyle {
    /// Creates a new layout style with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the display mode.
    pub fn display(mut self, display: Display) -> Self {
        self.style.display = display;
        self
    }

    /// Sets flex display mode.
    pub fn flex(self) -> Self {
        self.display(Display::Flex)
    }

    /// Sets grid display mode.
    pub fn grid(self) -> Self {
        self.display(Display::Grid)
    }

    /// Hides the widget from layout.
    pub fn hidden(self) -> Self {
        self.display(Display::None)
    }

    /// Sets the flex direction.
    pub fn flex_direction(mut self, direction: FlexDirection) -> Self {
        self.style.flex_direction = direction;
        self
    }

    /// Sets flex direction to row (horizontal).
    pub fn row(self) -> Self {
        self.flex_direction(FlexDirection::Row)
    }

    /// Sets flex direction to column (vertical).
    pub fn column(self) -> Self {
        self.flex_direction(FlexDirection::Column)
    }

    /// Sets the flex wrap behavior.
    pub fn flex_wrap(mut self, wrap: FlexWrap) -> Self {
        self.style.flex_wrap = wrap;
        self
    }

    /// Enables flex wrapping.
    pub fn wrap(self) -> Self {
        self.flex_wrap(FlexWrap::Wrap)
    }

    /// Sets the flex grow factor.
    pub fn flex_grow(mut self, grow: f32) -> Self {
        self.style.flex_grow = grow;
        self
    }

    /// Sets the flex shrink factor.
    pub fn flex_shrink(mut self, shrink: f32) -> Self {
        self.style.flex_shrink = shrink;
        self
    }

    /// Sets the flex basis.
    pub fn flex_basis(mut self, basis: Dimension) -> Self {
        self.style.flex_basis = basis;
        self
    }

    /// Sets the width.
    pub fn width(mut self, width: Dimension) -> Self {
        self.style.size.width = width;
        self
    }

    /// Sets the height.
    pub fn height(mut self, height: Dimension) -> Self {
        self.style.size.height = height;
        self
    }

    /// Sets both width and height.
    pub fn size(mut self, width: Dimension, height: Dimension) -> Self {
        self.style.size.width = width;
        self.style.size.height = height;
        self
    }

    /// Sets fixed width in pixels.
    pub fn width_px(self, px: f32) -> Self {
        self.width(Dimension::length(px))
    }

    /// Sets fixed height in pixels.
    pub fn height_px(self, px: f32) -> Self {
        self.height(Dimension::length(px))
    }

    /// Sets width as percentage.
    pub fn width_percent(self, percent: f32) -> Self {
        self.width(Dimension::percent(percent / 100.0))
    }

    /// Sets height as percentage.
    pub fn height_percent(self, percent: f32) -> Self {
        self.height(Dimension::percent(percent / 100.0))
    }

    /// Sets width to auto.
    pub fn width_auto(self) -> Self {
        self.width(Dimension::AUTO)
    }

    /// Sets height to auto.
    pub fn height_auto(self) -> Self {
        self.height(Dimension::AUTO)
    }

    /// Sets minimum width.
    pub fn min_width(mut self, width: Dimension) -> Self {
        self.style.min_size.width = width;
        self
    }

    /// Sets minimum height.
    pub fn min_height(mut self, height: Dimension) -> Self {
        self.style.min_size.height = height;
        self
    }

    /// Sets maximum width.
    pub fn max_width(mut self, width: Dimension) -> Self {
        self.style.max_size.width = width;
        self
    }

    /// Sets maximum height.
    pub fn max_height(mut self, height: Dimension) -> Self {
        self.style.max_size.height = height;
        self
    }

    /// Sets aspect ratio.
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.style.aspect_ratio = Some(ratio);
        self
    }

    /// Sets uniform margin.
    pub fn margin(mut self, margin: LengthPercentageAuto) -> Self {
        self.style.margin = Rect {
            left: margin,
            right: margin,
            top: margin,
            bottom: margin,
        };
        self
    }

    /// Sets margin in pixels.
    pub fn margin_px(self, px: f32) -> Self {
        self.margin(LengthPercentageAuto::length(px))
    }

    /// Sets horizontal and vertical margin.
    pub fn margin_hv(
        mut self,
        horizontal: LengthPercentageAuto,
        vertical: LengthPercentageAuto,
    ) -> Self {
        self.style.margin = Rect {
            left: horizontal,
            right: horizontal,
            top: vertical,
            bottom: vertical,
        };
        self
    }

    /// Sets uniform padding.
    pub fn padding(mut self, padding: LengthPercentage) -> Self {
        self.style.padding = Rect {
            left: padding,
            right: padding,
            top: padding,
            bottom: padding,
        };
        self
    }

    /// Sets padding in pixels.
    pub fn padding_px(self, px: f32) -> Self {
        self.padding(LengthPercentage::length(px))
    }

    /// Sets horizontal and vertical padding.
    pub fn padding_hv(mut self, horizontal: LengthPercentage, vertical: LengthPercentage) -> Self {
        self.style.padding = Rect {
            left: horizontal,
            right: horizontal,
            top: vertical,
            bottom: vertical,
        };
        self
    }

    /// Sets horizontal and vertical padding in pixels.
    pub fn padding_hv_px(self, horizontal: f32, vertical: f32) -> Self {
        self.padding_hv(
            LengthPercentage::length(horizontal),
            LengthPercentage::length(vertical),
        )
    }

    /// Sets horizontal padding in pixels (left and right).
    pub fn padding_horizontal_px(mut self, px: f32) -> Self {
        self.style.padding.left = LengthPercentage::length(px);
        self.style.padding.right = LengthPercentage::length(px);
        self
    }

    /// Sets vertical padding in pixels (top and bottom).
    pub fn padding_vertical_px(mut self, px: f32) -> Self {
        self.style.padding.top = LengthPercentage::length(px);
        self.style.padding.bottom = LengthPercentage::length(px);
        self
    }

    /// Sets the gap between flex/grid items.
    pub fn gap(mut self, gap: LengthPercentage) -> Self {
        self.style.gap = taffy::Size {
            width: gap,
            height: gap,
        };
        self
    }

    /// Sets gap in pixels.
    pub fn gap_px(self, px: f32) -> Self {
        self.gap(LengthPercentage::length(px))
    }

    /// Sets align-items.
    pub fn align_items(mut self, align: AlignItems) -> Self {
        self.style.align_items = Some(align);
        self
    }

    /// Centers items along cross axis.
    pub fn items_center(self) -> Self {
        self.align_items(AlignItems::Center)
    }

    /// Stretches items along cross axis.
    pub fn items_stretch(self) -> Self {
        self.align_items(AlignItems::Stretch)
    }

    /// Aligns items to start of cross axis.
    pub fn items_start(self) -> Self {
        self.align_items(AlignItems::FlexStart)
    }

    /// Aligns items to end of cross axis.
    pub fn items_end(self) -> Self {
        self.align_items(AlignItems::FlexEnd)
    }

    /// Sets justify-content.
    pub fn justify_content(mut self, justify: JustifyContent) -> Self {
        self.style.justify_content = Some(justify);
        self
    }

    /// Centers content along main axis.
    pub fn justify_center(self) -> Self {
        self.justify_content(JustifyContent::Center)
    }

    /// Distributes space between items.
    pub fn justify_between(self) -> Self {
        self.justify_content(JustifyContent::SpaceBetween)
    }

    /// Distributes space around items.
    pub fn justify_around(self) -> Self {
        self.justify_content(JustifyContent::SpaceAround)
    }

    /// Distributes space evenly.
    pub fn justify_evenly(self) -> Self {
        self.justify_content(JustifyContent::SpaceEvenly)
    }

    /// Aligns content to start.
    pub fn justify_start(self) -> Self {
        self.justify_content(JustifyContent::FlexStart)
    }

    /// Aligns content to end.
    pub fn justify_end(self) -> Self {
        self.justify_content(JustifyContent::FlexEnd)
    }

    /// Sets align-self for this widget.
    pub fn align_self(mut self, align: AlignSelf) -> Self {
        self.style.align_self = Some(align);
        self
    }

    /// Sets position to absolute.
    pub fn absolute(mut self) -> Self {
        self.style.position = Position::Absolute;
        self
    }

    /// Sets position to relative (default).
    pub fn relative(mut self) -> Self {
        self.style.position = Position::Relative;
        self
    }

    /// Sets inset (position offsets for absolute positioning).
    pub fn inset(
        mut self,
        top: LengthPercentageAuto,
        right: LengthPercentageAuto,
        bottom: LengthPercentageAuto,
        left: LengthPercentageAuto,
    ) -> Self {
        self.style.inset = Rect {
            left,
            right,
            top,
            bottom,
        };
        self
    }

    /// Returns the underlying taffy Style.
    pub fn into_taffy(self) -> Style {
        self.style
    }
}

// Re-export taffy types for convenience
pub use taffy::{
    style_helpers::TaffyAuto, AlignContent, AlignItems, AlignSelf, AvailableSpace, Dimension,
    Display, FlexDirection, FlexWrap, JustifyContent, LengthPercentage, LengthPercentageAuto,
    Position,
};
