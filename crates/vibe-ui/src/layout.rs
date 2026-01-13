//! Layout system integration with taffy.

use taffy::prelude::*;

/// Layout style properties for a widget.
///
/// This wraps taffy's `Style` with a more ergonomic API.
#[derive(Debug, Clone, Default)]
pub struct LayoutStyle {
    /// The underlying taffy style.
    pub(crate) style: Style,
}

impl LayoutStyle {
    /// Creates a new layout style with default values.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the display mode.
    #[must_use]
    pub fn display(mut self, display: Display) -> Self {
        self.style.display = display;
        self
    }

    /// Sets flex display mode.
    #[must_use]
    pub fn flex(self) -> Self {
        self.display(Display::Flex)
    }

    /// Sets grid display mode.
    #[must_use]
    pub fn grid(self) -> Self {
        self.display(Display::Grid)
    }

    /// Hides the widget from layout.
    #[must_use]
    pub fn hidden(self) -> Self {
        self.display(Display::None)
    }

    /// Sets the flex direction.
    #[must_use]
    pub fn flex_direction(mut self, direction: FlexDirection) -> Self {
        self.style.flex_direction = direction;
        self
    }

    /// Sets flex direction to row (horizontal).
    #[must_use]
    pub fn row(self) -> Self {
        self.flex_direction(FlexDirection::Row)
    }

    /// Sets flex direction to column (vertical).
    #[must_use]
    pub fn column(self) -> Self {
        self.flex_direction(FlexDirection::Column)
    }

    /// Sets the flex wrap behavior.
    #[must_use]
    pub fn flex_wrap(mut self, wrap: FlexWrap) -> Self {
        self.style.flex_wrap = wrap;
        self
    }

    /// Enables flex wrapping.
    #[must_use]
    pub fn wrap(self) -> Self {
        self.flex_wrap(FlexWrap::Wrap)
    }

    /// Sets the flex grow factor.
    #[must_use]
    pub fn flex_grow(mut self, grow: f32) -> Self {
        self.style.flex_grow = grow;
        self
    }

    /// Sets the flex shrink factor.
    #[must_use]
    pub fn flex_shrink(mut self, shrink: f32) -> Self {
        self.style.flex_shrink = shrink;
        self
    }

    /// Sets the flex basis.
    #[must_use]
    pub fn flex_basis(mut self, basis: Dimension) -> Self {
        self.style.flex_basis = basis;
        self
    }

    /// Sets the width.
    #[must_use]
    pub fn width(mut self, width: Dimension) -> Self {
        self.style.size.width = width;
        self
    }

    /// Sets the height.
    #[must_use]
    pub fn height(mut self, height: Dimension) -> Self {
        self.style.size.height = height;
        self
    }

    /// Sets both width and height.
    #[must_use]
    pub fn size(mut self, width: Dimension, height: Dimension) -> Self {
        self.style.size.width = width;
        self.style.size.height = height;
        self
    }

    /// Sets fixed width in pixels.
    #[must_use]
    pub fn width_px(self, px: f32) -> Self {
        self.width(Dimension::length(px))
    }

    /// Sets fixed height in pixels.
    #[must_use]
    pub fn height_px(self, px: f32) -> Self {
        self.height(Dimension::length(px))
    }

    /// Sets width as percentage.
    #[must_use]
    pub fn width_percent(self, percent: f32) -> Self {
        self.width(Dimension::percent(percent / 100.0))
    }

    /// Sets height as percentage.
    #[must_use]
    pub fn height_percent(self, percent: f32) -> Self {
        self.height(Dimension::percent(percent / 100.0))
    }

    /// Sets width to auto.
    #[must_use]
    pub fn width_auto(self) -> Self {
        self.width(Dimension::AUTO)
    }

    /// Sets height to auto.
    #[must_use]
    pub fn height_auto(self) -> Self {
        self.height(Dimension::AUTO)
    }

    /// Sets minimum width.
    #[must_use]
    pub fn min_width(mut self, width: Dimension) -> Self {
        self.style.min_size.width = width;
        self
    }

    /// Sets minimum height.
    #[must_use]
    pub fn min_height(mut self, height: Dimension) -> Self {
        self.style.min_size.height = height;
        self
    }

    /// Sets maximum width.
    #[must_use]
    pub fn max_width(mut self, width: Dimension) -> Self {
        self.style.max_size.width = width;
        self
    }

    /// Sets maximum height.
    #[must_use]
    pub fn max_height(mut self, height: Dimension) -> Self {
        self.style.max_size.height = height;
        self
    }

    /// Sets aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.style.aspect_ratio = Some(ratio);
        self
    }

    /// Sets uniform margin.
    #[must_use]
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
    #[must_use]
    pub fn margin_px(self, px: f32) -> Self {
        self.margin(LengthPercentageAuto::length(px))
    }

    /// Sets horizontal and vertical margin.
    #[must_use]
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
    #[must_use]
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
    #[must_use]
    pub fn padding_px(self, px: f32) -> Self {
        self.padding(LengthPercentage::length(px))
    }

    /// Sets horizontal and vertical padding.
    #[must_use]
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
    #[must_use]
    pub fn padding_hv_px(self, horizontal: f32, vertical: f32) -> Self {
        self.padding_hv(
            LengthPercentage::length(horizontal),
            LengthPercentage::length(vertical),
        )
    }

    /// Sets horizontal padding in pixels (left and right).
    #[must_use]
    pub fn padding_horizontal_px(mut self, px: f32) -> Self {
        self.style.padding.left = LengthPercentage::length(px);
        self.style.padding.right = LengthPercentage::length(px);
        self
    }

    /// Sets vertical padding in pixels (top and bottom).
    #[must_use]
    pub fn padding_vertical_px(mut self, px: f32) -> Self {
        self.style.padding.top = LengthPercentage::length(px);
        self.style.padding.bottom = LengthPercentage::length(px);
        self
    }

    /// Sets the gap between flex/grid items.
    #[must_use]
    pub fn gap(mut self, gap: LengthPercentage) -> Self {
        self.style.gap = taffy::Size {
            width: gap,
            height: gap,
        };
        self
    }

    /// Sets gap in pixels.
    #[must_use]
    pub fn gap_px(self, px: f32) -> Self {
        self.gap(LengthPercentage::length(px))
    }

    /// Sets align-items.
    #[must_use]
    pub fn align_items(mut self, align: AlignItems) -> Self {
        self.style.align_items = Some(align);
        self
    }

    /// Centers items along cross axis.
    #[must_use]
    pub fn items_center(self) -> Self {
        self.align_items(AlignItems::Center)
    }

    /// Stretches items along cross axis.
    #[must_use]
    pub fn items_stretch(self) -> Self {
        self.align_items(AlignItems::Stretch)
    }

    /// Aligns items to start of cross axis.
    #[must_use]
    pub fn items_start(self) -> Self {
        self.align_items(AlignItems::FlexStart)
    }

    /// Aligns items to end of cross axis.
    #[must_use]
    pub fn items_end(self) -> Self {
        self.align_items(AlignItems::FlexEnd)
    }

    /// Sets justify-content.
    #[must_use]
    pub fn justify_content(mut self, justify: JustifyContent) -> Self {
        self.style.justify_content = Some(justify);
        self
    }

    /// Centers content along main axis.
    #[must_use]
    pub fn justify_center(self) -> Self {
        self.justify_content(JustifyContent::Center)
    }

    /// Distributes space between items.
    #[must_use]
    pub fn justify_between(self) -> Self {
        self.justify_content(JustifyContent::SpaceBetween)
    }

    /// Distributes space around items.
    #[must_use]
    pub fn justify_around(self) -> Self {
        self.justify_content(JustifyContent::SpaceAround)
    }

    /// Distributes space evenly.
    #[must_use]
    pub fn justify_evenly(self) -> Self {
        self.justify_content(JustifyContent::SpaceEvenly)
    }

    /// Aligns content to start.
    #[must_use]
    pub fn justify_start(self) -> Self {
        self.justify_content(JustifyContent::FlexStart)
    }

    /// Aligns content to end.
    #[must_use]
    pub fn justify_end(self) -> Self {
        self.justify_content(JustifyContent::FlexEnd)
    }

    /// Sets align-self for this widget.
    #[must_use]
    pub fn align_self(mut self, align: AlignSelf) -> Self {
        self.style.align_self = Some(align);
        self
    }

    /// Sets position to absolute.
    #[must_use]
    pub fn absolute(mut self) -> Self {
        self.style.position = Position::Absolute;
        self
    }

    /// Sets position to relative (default).
    #[must_use]
    pub fn relative(mut self) -> Self {
        self.style.position = Position::Relative;
        self
    }

    /// Sets inset (position offsets for absolute positioning).
    #[must_use]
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
    #[must_use]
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
