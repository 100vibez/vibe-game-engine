//! Theming system for UI styling.

/// RGBA color with floating-point components.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    /// Creates a new color from RGBA components (0.0-1.0).
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates a color from RGB components with full opacity.
    #[must_use]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::new(r, g, b, 1.0)
    }

    /// Creates a color from 8-bit RGB values.
    #[must_use]
    pub fn from_rgb8(r: u8, g: u8, b: u8) -> Self {
        Self::rgb(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
        )
    }

    /// Creates a color from 8-bit RGBA values.
    #[must_use]
    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::new(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            f32::from(a) / 255.0,
        )
    }

    /// Creates a color from a hex string (e.g., "#FF0000" or "FF0000").
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim_start_matches('#');
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Self::from_rgb8(r, g, b))
        } else if hex.len() == 8 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Self::from_rgba8(r, g, b, a))
        } else {
            None
        }
    }

    /// Returns this color with modified alpha.
    #[must_use]
    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// Linearly interpolates between two colors.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    /// Converts to an array [r, g, b, a].
    #[must_use]
    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    // Common colors
    pub const WHITE: Self = Self::rgb(1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::rgb(0.0, 0.0, 0.0);
    pub const RED: Self = Self::rgb(1.0, 0.0, 0.0);
    pub const GREEN: Self = Self::rgb(0.0, 1.0, 0.0);
    pub const BLUE: Self = Self::rgb(0.0, 0.0, 1.0);
    pub const YELLOW: Self = Self::rgb(1.0, 1.0, 0.0);
    pub const CYAN: Self = Self::rgb(0.0, 1.0, 1.0);
    pub const MAGENTA: Self = Self::rgb(1.0, 0.0, 1.0);
    pub const TRANSPARENT: Self = Self::new(0.0, 0.0, 0.0, 0.0);
}

impl Default for Color {
    fn default() -> Self {
        Self::WHITE
    }
}

impl From<[f32; 4]> for Color {
    fn from(arr: [f32; 4]) -> Self {
        Self::new(arr[0], arr[1], arr[2], arr[3])
    }
}

impl From<Color> for [f32; 4] {
    fn from(c: Color) -> Self {
        c.to_array()
    }
}

/// Global theme settings.
#[derive(Debug, Clone)]
pub struct Theme {
    // Background colors
    /// Primary background color.
    pub background: Color,
    /// Secondary/panel background.
    pub background_secondary: Color,
    /// Hover state background.
    pub background_hover: Color,
    /// Active/pressed state background.
    pub background_active: Color,

    // Foreground colors
    /// Primary text color.
    pub foreground: Color,
    /// Secondary/dimmed text.
    pub foreground_secondary: Color,
    /// Disabled text color.
    pub foreground_disabled: Color,

    // Accent colors
    /// Primary accent color (buttons, links).
    pub accent: Color,
    /// Accent hover state.
    pub accent_hover: Color,
    /// Accent active state.
    pub accent_active: Color,

    // Semantic colors
    /// Success/positive color.
    pub success: Color,
    /// Warning color.
    pub warning: Color,
    /// Error/danger color.
    pub error: Color,

    // Border colors
    /// Default border color.
    pub border: Color,
    /// Focus ring color.
    pub border_focus: Color,

    // Typography
    /// Default font family name.
    pub font_family: String,
    /// Default font size in pixels.
    pub font_size: f32,
    /// Small font size.
    pub font_size_small: f32,
    /// Large font size.
    pub font_size_large: f32,
    /// Heading font size.
    pub font_size_heading: f32,

    // Spacing
    /// Extra small spacing (2px).
    pub spacing_xs: f32,
    /// Small spacing (4px).
    pub spacing_sm: f32,
    /// Medium spacing (8px).
    pub spacing_md: f32,
    /// Large spacing (16px).
    pub spacing_lg: f32,
    /// Extra large spacing (24px).
    pub spacing_xl: f32,

    // Borders
    /// Default border radius.
    pub border_radius: f32,
    /// Small border radius.
    pub border_radius_small: f32,
    /// Large border radius.
    pub border_radius_large: f32,
    /// Default border width.
    pub border_width: f32,

    // Animation
    /// Default animation duration in seconds.
    pub animation_duration: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// Creates a dark theme (default for editor).
    /// Styled to match professional game editors like Unity/Godot/Unreal.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            // Backgrounds - Dark editor palette
            background: Color::from_hex("#1e1e1e").unwrap(), // Main background (like VSCode/Unity)
            background_secondary: Color::from_hex("#252526").unwrap(), // Panel backgrounds
            background_hover: Color::from_hex("#3c3c3c").unwrap(), // Hover state (more visible)
            background_active: Color::from_hex("#094771").unwrap(), // Selection/active (blue tint)

            // Foreground - Bright, high-contrast text colors
            foreground: Color::from_hex("#f0f0f0").unwrap(), // Primary text (near white)
            foreground_secondary: Color::from_hex("#b0b0b0").unwrap(), // Secondary/label text
            foreground_disabled: Color::from_hex("#707070").unwrap(), // Disabled text

            // Accent - Subdued button style (not bright blue)
            accent: Color::from_hex("#3c3c3c").unwrap(), // Button background (subdued gray)
            accent_hover: Color::from_hex("#4a4a4a").unwrap(), // Button hover
            accent_active: Color::from_hex("#505050").unwrap(), // Button pressed

            // Semantic
            success: Color::from_hex("#4ec965").unwrap(),
            warning: Color::from_hex("#cca700").unwrap(),
            error: Color::from_hex("#f14c4c").unwrap(),

            // Borders - Subtle separators
            border: Color::from_hex("#3c3c3c").unwrap(), // Panel borders
            border_focus: Color::from_hex("#0078d4").unwrap(), // Focus ring (blue)

            // Typography - Match OS default sizing
            font_family: "System".to_string(), // Uses platform system font
            font_size: 13.0,                   // Default text (OS standard)
            font_size_small: 11.0,             // Small labels
            font_size_large: 15.0,             // Emphasized text
            font_size_heading: 13.0,           // Panel headers

            // Spacing - Compact professional layout
            spacing_xs: 2.0,
            spacing_sm: 4.0,
            spacing_md: 6.0,
            spacing_lg: 12.0,
            spacing_xl: 20.0,

            // Borders - Subtle, minimal radius
            border_radius: 3.0,
            border_radius_small: 2.0,
            border_radius_large: 4.0,
            border_width: 1.0,

            // Animation
            animation_duration: 0.1,
        }
    }

    /// Creates a light theme.
    #[must_use]
    pub fn light() -> Self {
        Self {
            // Backgrounds
            background: Color::from_hex("#ffffff").unwrap(),
            background_secondary: Color::from_hex("#f4f4f5").unwrap(),
            background_hover: Color::from_hex("#e4e4e7").unwrap(),
            background_active: Color::from_hex("#d4d4d8").unwrap(),

            // Foreground
            foreground: Color::from_hex("#18181b").unwrap(),
            foreground_secondary: Color::from_hex("#52525b").unwrap(),
            foreground_disabled: Color::from_hex("#a1a1aa").unwrap(),

            // Accent
            accent: Color::from_hex("#2563eb").unwrap(),
            accent_hover: Color::from_hex("#1d4ed8").unwrap(),
            accent_active: Color::from_hex("#1e40af").unwrap(),

            // Semantic
            success: Color::from_hex("#16a34a").unwrap(),
            warning: Color::from_hex("#ca8a04").unwrap(),
            error: Color::from_hex("#dc2626").unwrap(),

            // Borders
            border: Color::from_hex("#d4d4d8").unwrap(),
            border_focus: Color::from_hex("#2563eb").unwrap(),

            // Typography (same as dark)
            font_family: "System".to_string(), // Uses platform system font
            font_size: 14.0,
            font_size_small: 12.0,
            font_size_large: 16.0,
            font_size_heading: 20.0,

            // Spacing (same as dark)
            spacing_xs: 2.0,
            spacing_sm: 4.0,
            spacing_md: 8.0,
            spacing_lg: 16.0,
            spacing_xl: 24.0,

            // Borders (same as dark)
            border_radius: 4.0,
            border_radius_small: 2.0,
            border_radius_large: 8.0,
            border_width: 1.0,

            // Animation
            animation_duration: 0.15,
        }
    }
}
