//! The texts of the demo's menus are inside their boxes (REQ-DEMO-004, criterion 6; the
//! engine's rule is REQ-UI-002). No window and no GPU: the menus are laid out as the engine
//! lays them out for the cursor and for the picture.

use vibe_demo::menus::{pause_hint, title_menu, PAUSE_HINT};
use vibe_engine::ui::{Menu, MenuLayout, MenuTexts, ScreenArea};

const SCREENS: [[u32; 2]; 3] = [[1280, 720], [1920, 1080], [960, 540]];

fn layout(menu: &Menu, size: [u32; 2]) -> MenuLayout {
    let screen = ScreenArea { size, scale: 1.0 };
    MenuLayout::of(menu, screen, &mut MenuTexts::new())
}

/// The width of a text in the built-in font at a size, which is that of the demo's menus:
/// each character is 0.6 of the size wide.
fn width_of(text: &str, size: f32) -> f32 {
    (text.chars().count() as f32 * 0.6 * size).ceil()
}

#[test]
fn req_demo_004_the_hint_to_pause_is_one_small_line_in_its_box() {
    let hint = pause_hint();
    assert_eq!(hint.items.len(), 1);
    assert!(!hint.takes_input(), "it is no menu to press");
    for size in SCREENS {
        let layout = layout(&hint, size);
        let (panel, line) = (layout.panel, layout.items[0]);
        let text = width_of(PAUSE_HINT, hint.look.label_size);
        assert!(text > 280.0, "wider than a button of the look");
        assert_eq!(line.width, text, "{size:?}: the box follows the line");
        assert_eq!(
            line.height,
            (hint.look.label_size * 1.3).round(),
            "one line"
        );
        assert_eq!(panel.width, text + 2.0 * hint.look.padding);
        // A hint, not a bar: less than half of the smallest screen, in its middle at the bottom.
        assert!(panel.width < size[0] as f32 / 2.0, "{size:?}: {panel:?}");
        let middle = panel.x + panel.width / 2.0;
        assert!((middle - size[0] as f32 / 2.0).abs() <= 1.0, "{size:?}");
        let bottom = panel.y + panel.height;
        assert_eq!(bottom, size[1] as f32 - 24.0, "{size:?}");
    }
}

#[test]
fn req_demo_004_the_title_keeps_the_width_of_its_buttons() {
    let title = title_menu();
    for size in SCREENS {
        let layout = layout(&title, size);
        assert!(layout.items.iter().all(|item| item.width == 280.0));
    }
}
