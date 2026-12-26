//! The texts of the demo's menus are inside their boxes (REQ-DEMO-004, criterion 6; the
//! engine's rule is REQ-UI-002). No window and no GPU: the menus are laid out as the engine
//! lays them out for the cursor and for the picture.

use vibe_demo::menus::{
    failure_text, failure_view, loading_text, loading_view, pause_hint, title_menu, PAUSE_HINT,
};
use vibe_engine::ui::{Menu, MenuItem, MenuLayout, MenuTexts, ScreenArea};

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

/// A view of the demo with this text as its label, as the game sets it.
fn with_label(mut view: Menu, text: String) -> Menu {
    let Some(MenuItem::Label { text: label }) = view.items.first_mut() else {
        panic!("the first item is the label");
    };
    *label = text;
    view
}

/// Checks that the label of a view is inside its row, in one line or broken into lines, and
/// that the panel is inside the screen from side to side.
fn expect_label_inside(view: &Menu, size: [u32; 2]) {
    let layout = layout(view, size);
    let text = width_of(view.items[0].text(), view.look.label_size);
    let share = (0.8 * size[0] as f32).floor();
    let row = text.clamp(280.0, share);
    let one_line = (view.look.label_size * 1.3).round();
    for item in &layout.items {
        assert_eq!(item.width, row, "{size:?}: every row follows the label");
    }
    let label = layout.items[0];
    if text <= share {
        assert_eq!(label.height, one_line, "{size:?}: one line");
    } else {
        assert!(label.height >= 2.0 * one_line - 1.0, "{size:?}: {label:?}");
    }
    let panel = layout.panel;
    assert!(panel.x >= 0.0 && panel.x + panel.width <= size[0] as f32);
}

#[test]
fn req_demo_004_the_name_of_a_level_that_loads_is_inside_its_box() {
    for name in ["Tower", "The Archive of the Tower"] {
        let view = with_label(loading_view(), loading_text(name));
        for size in SCREENS {
            expect_label_inside(&view, size);
        }
    }
    // A name of more than 14 letters is wider than a button: Quit is as wide as the label.
    let view = with_label(loading_view(), loading_text("The Archive of the Tower"));
    let layout = layout(&view, [1280, 720]);
    assert!(layout.items[1].width > 280.0, "{:?}", layout.items);
}

#[test]
fn req_demo_004_the_reason_of_a_failed_load_is_inside_its_box() {
    let reason = "cannot read Content/Scenes/Gone.vscene: No such file or directory (os error 2)";
    let view = with_label(failure_view(), failure_text("Archive", reason));
    for size in SCREENS {
        // Wider than the widest row of every one of the screens: broken into lines.
        let text = width_of(view.items[0].text(), view.look.label_size);
        assert!(text > 0.8 * size[0] as f32, "{size:?}: {text}");
        expect_label_inside(&view, size);
        // The three buttons under it are still on the screen.
        let layout = layout(&view, size);
        let last = layout.items[3];
        assert!(last.y + last.height <= size[1] as f32, "{size:?}: {last:?}");
    }
}
