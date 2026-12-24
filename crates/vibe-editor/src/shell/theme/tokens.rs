//! The tokens of the editor's theme: its colours, spacing, sizes, corners and shadow, with the
//! values of the design page (`docs/editor/design.md`, "Design language").
//!
//! Code names a token, never a raw colour, so that a later light theme or a theme of higher
//! contrast is a second table of these values, not other code.

use egui::{Color32, Shadow};

/// A colour from its hexadecimal value, `0xRRGGBB`.
const fn hex(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

// Surfaces, from the darkest

/// The window behind the panes, the gaps between them, the tab strips, the top and status bars.
pub const BG_BASE: Color32 = hex(0x11_12_14);
/// The body of a pane.
pub const BG_PANEL: Color32 = hex(0x1A_1B_1E);
/// Every second row of a list, a faint stripe on [`BG_PANEL`].
pub const BG_STRIPE: Color32 = hex(0x1D_1E_22);
/// Section headers, buttons, overlays on the viewport, menus, dialogs.
pub const BG_RAISED: Color32 = hex(0x23_24_28);
/// A row or a button under the pointer.
pub const BG_HOVER: Color32 = hex(0x2C_2E_33);
/// A button being pressed; a drop-down that is open.
pub const BG_ACTIVE: Color32 = hex(0x36_38_3E);
/// Text and number fields: inset, darker than the pane.
pub const BG_INPUT: Color32 = hex(0x13_14_17);
/// Behind text and marks drawn over the picture of the viewport: black at 55%.
pub const SCRIM: Color32 = Color32::from_black_alpha(140);

// Lines

/// Lines between sections; separators.
pub const LINE_SUBTLE: Color32 = hex(0x2A_2B_30);
/// The outline of fields and buttons, of a menu and of a toast: 3:1 on [`BG_PANEL`] and on
/// [`BG_RAISED`], so that a field can be told from the surface it is on (WCAG 1.4.11).
pub const LINE_STRONG: Color32 = hex(0x6B_6E_76);

// Text

/// Text.
pub const TEXT_PRIMARY: Color32 = hex(0xE6_E7_EA);
/// Labels of properties, inactive tabs, hints.
pub const TEXT_SECONDARY: Color32 = hex(0xAC_AF_B6);
/// Disabled items and placeholders.
pub const TEXT_DISABLED: Color32 = hex(0x6E_71_7A);
/// Text on a colour of a kind ([`KIND_FOLDER`], [`KIND_MESH`]).
pub const TEXT_ON_KIND: Color32 = BG_BASE;

// The accent and the selection

/// The focus ring, the selected tool's icon, progress, links.
pub const ACCENT: Color32 = hex(0x4C_8D_FF);
/// The background of a selected toggle or of a primary button, with [`TEXT_PRIMARY`].
pub const ACCENT_FILL: Color32 = hex(0x29_61_C6);
/// The background of selected rows and tiles, and of selected text.
pub const SELECTION: Color32 = hex(0x20_42_76);
/// The selection in a pane that does not have the focus.
pub const SELECTION_INACTIVE: Color32 = hex(0x2F_32_38);
/// What is selected in the viewport: the outline around a mesh, and a marker. It reads on
/// both sky and ground.
pub const VIEWPORT_SELECTION: Color32 = hex(0xFF_A0_28);

// Axes

/// X in fields and gizmos.
pub const AXIS_X: Color32 = hex(0xF0_56_5C);
/// Y in fields and gizmos.
pub const AXIS_Y: Color32 = hex(0x7D_C2_4B);
/// Z in fields and gizmos.
pub const AXIS_Z: Color32 = hex(0x4F_8E_F7);

// States

/// Done, built, saved; Play while editing.
pub const STATE_SUCCESS: Color32 = hex(0x4C_C3_8A);
/// Warnings.
pub const STATE_WARNING: Color32 = hex(0xF0_B4_3C);
/// Errors.
pub const STATE_ERROR: Color32 = hex(0xF2_55_5A);
/// Play mode: the Play button while a game runs, the frame of the viewport.
pub const STATE_PLAY: Color32 = hex(0xF0_8C_2E);

// Kinds: the colour helps a glance, the icon's shape carries the meaning

/// Folders.
pub const KIND_FOLDER: Color32 = hex(0xD9_A5_4A);
/// Meshes and models.
pub const KIND_MESH: Color32 = hex(0x7F_B0_FF);
/// Lights.
pub const KIND_LIGHT: Color32 = STATE_WARNING;
/// Cameras.
pub const KIND_CAMERA: Color32 = hex(0xB4_8C_F0);
/// Skies.
pub const KIND_SKY: Color32 = hex(0x6C_C4_E8);
/// Characters.
pub const KIND_CHARACTER: Color32 = STATE_SUCCESS;
/// Materials.
pub const KIND_MATERIAL: Color32 = hex(0xE8_8B_C4);
/// Sounds.
pub const KIND_SOUND: Color32 = STATE_PLAY;
/// Textures and images.
pub const KIND_TEXTURE: Color32 = STATE_SUCCESS;
/// Scenes.
pub const KIND_SCENE: Color32 = KIND_CAMERA;
/// The things of a game: triggers, and components of the game that name no other colour.
pub const KIND_GAMEPLAY: Color32 = hex(0xB5_D5_5B);
/// Colliders without anything that is drawn.
pub const KIND_PHYSICS: Color32 = hex(0x4C_CF_BF);
/// Files of another kind.
pub const KIND_OTHER: Color32 = TEXT_DISABLED;
/// The cool end of the slider of the color temperature.
pub const GRADE_COOL: Color32 = hex(0x4A_8C_F0);
/// The warm end of the slider of the color temperature.
pub const GRADE_WARM: Color32 = hex(0xF0_9A_3C);
/// The green end of the slider of the tint.
pub const GRADE_GREEN: Color32 = hex(0x4C_B8_5C);
/// The magenta end of the slider of the tint.
pub const GRADE_MAGENTA: Color32 = hex(0xD0_5C_C8);

// Spacing, on a scale of 4, in points

/// 2 points.
pub const SPACE_2: f32 = 2.0;
/// 4 points.
pub const SPACE_4: f32 = 4.0;
/// 6 points.
pub const SPACE_6: f32 = 6.0;
/// 8 points.
pub const SPACE_8: f32 = 8.0;
/// 12 points.
pub const SPACE_12: f32 = 12.0;
/// 16 points.
pub const SPACE_16: f32 = 16.0;
/// 24 points.
pub const SPACE_24: f32 = 24.0;

// Sizes, in points

/// A row of a list or of the property grid.
pub const ROW_HEIGHT: f32 = 24.0;
/// A field or a button: 22 inside a row of 24.
pub const FIELD_HEIGHT: f32 = 22.0;
/// The tab strip of a pane.
pub const TAB_STRIP_HEIGHT: f32 = 30.0;
/// The top bar.
pub const TOP_BAR_HEIGHT: f32 = 36.0;
/// The status bar.
pub const STATUS_BAR_HEIGHT: f32 = 26.0;
/// The gap between panes, in [`BG_BASE`].
pub const PANE_GAP: f32 = 4.0;
/// The inner margin of a pane, left and right.
pub const PANE_MARGIN_X: f32 = 8.0;
/// The inner margin of a pane, top and bottom.
pub const PANE_MARGIN_Y: f32 = 6.0;
/// The indent of a level of a tree.
pub const TREE_INDENT: f32 = 14.0;
/// The width of the focus ring.
pub const FOCUS_RING_WIDTH: f32 = 2.0;

// Corners, in points

/// Fields and buttons.
pub const RADIUS_FIELD: u8 = 4;
/// Overlays, menus and tabs.
pub const RADIUS_MENU: u8 = 6;
/// Windows and toasts.
pub const RADIUS_WINDOW: u8 = 8;

/// The shadow of menus, dialogs and toasts; nothing else has one.
pub const SHADOW: Shadow = Shadow {
    offset: [0, 6],
    blur: 20,
    spread: 0,
    color: Color32::from_black_alpha(110),
};

// Icons, in points

/// Rows, tabs and toolbar buttons.
pub const ICON_SIZE: f32 = 16.0;
/// The status bar; inline in fields.
pub const ICON_SIZE_SMALL: f32 = 14.0;
/// The play controls of the top bar.
pub const ICON_SIZE_PLAY: f32 = 18.0;
