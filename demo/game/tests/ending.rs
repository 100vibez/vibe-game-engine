//! The End (REQ-DEMO-017): the last switch of the Tower hands over to `Scenes/End.vscene`,
//! which thanks the player, shows the credits of the content a page at a time and returns to
//! the title by Main menu, with the keyboard or with the mouse.
//!
//! The credits are compared with the manifest of the content, `scripts/fetch_demo_content.json`,
//! read here on its own: not through the code of the demo that writes the pages.

mod common;

use common::ending::*;
use common::gate::{gated, playing, settle_alone};
use common::menu::*;
use common::Run;
use vibe_demo::credits::{
    demo_pages, read_credits, CreditPages, MANIFEST, NEXT, PREVIOUS, UNREADABLE,
};
use vibe_demo::menus::{MAIN_MENU, RETRY, START};
use vibe_demo::{Mode, PROJECT_FOLDER};
use vibe_engine::core::{MouseButton, WindowReport};
use vibe_engine::physics::PhysicsConfig;
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;
use vibe_engine::ui::MenuItem;

/// The run at the summit with a screen for the mouse, after the last switch: the End.
fn at_the_end() -> Run {
    let mut run = with_screen(at_the_summit());
    use_the_switch(&mut run);
    assert_eq!(mode(&run), Mode::Ending, "the switch leads to the End");
    run
}

/// Criterion 1: one handover to the End, whose first view has the thanks, the first page of
/// the credits and the way back, with the Tower gone and nothing of it running.
#[test]
fn req_demo_017_ending_the_last_switch_hands_over_once() {
    let mut run = at_the_end();
    assert_eq!(run.scene(), "End");
    assert_eq!(playing(&mut run, "Player"), 0, "the Tower is gone");
    assert_eq!(playing(&mut run, "Beacon"), 0, "the Tower is gone");
    assert!(run.app.world().resource::<PhysicsConfig>().paused);
    let (_, menu, _) = end_menu(&mut run);
    assert!(menu.visible);
    let Some(MenuItem::Label { text }) = menu.items.first() else {
        panic!("the End begins with its thanks");
    };
    assert_eq!(text, "Thank you for playing");
    assert_eq!(shown_page(&mut run), demo_pages()[0]);
    let buttons: Vec<&str> = menu
        .buttons()
        .filter_map(|item| menu.items[item].button_name())
        .collect();
    assert_eq!(buttons, [NEXT, PREVIOUS, MAIN_MENU]);
    run.frames(1);
    assert_eq!(
        end_focused(&mut run),
        NEXT,
        "the engine focuses the first button"
    );
    run.frames(30);
    assert_eq!(mode(&run), Mode::Ending, "the End waits for the player");
    assert_eq!(shown_page(&mut run), demo_pages()[0]);
    assert_eq!(heard(&run).1, Vec::<String>::new());
}

/// Criterion 1: keys and a button held from the switch do nothing on the End, held or let
/// go, even with the cursor over Main menu.
#[test]
fn req_demo_017_ending_held_input_does_not_dismiss_it() {
    let mut run = with_screen(at_the_summit());
    let down = |key| WindowReport::Key { key, pressed: true };
    let up = |key| WindowReport::Key {
        key,
        pressed: false,
    };
    let held = [KeyCode::Enter, KeyCode::Space, KeyCode::E];
    let mut press: Vec<WindowReport> = held.map(down).to_vec();
    press.push(button(MouseButton::Left, true));
    run.frame(&press);
    run.frames(5);
    assert_eq!(mode(&run), Mode::Ending, "the switch was used");
    let on_main_menu = over_end(&mut run, MAIN_MENU);
    run.frame(&[on_main_menu]);
    run.frames(30);
    let mut release: Vec<WindowReport> = held.map(up).to_vec();
    release.push(button(MouseButton::Left, false));
    run.frame(&release);
    run.frames(10);
    assert_eq!(mode(&run), Mode::Ending);
    assert_eq!(shown_page(&mut run), demo_pages()[0]);
    assert_eq!(heard(&run).1, Vec::<String>::new(), "nothing was pressed");
}

/// Criteria 3 and 4 with the keyboard: Next to the last entry and no further, Previous back
/// to the first, then Main menu to the title once, which Start leaves for a fresh Courtyard.
#[test]
fn req_demo_017_ending_keyboard_reads_every_page_and_returns() {
    let mut run = at_the_end();
    let pages = demo_pages();
    for page in pages.iter().skip(1) {
        key(&mut run, KeyCode::Enter);
        assert_eq!(&shown_page(&mut run), page);
    }
    let last = read_credits(MANIFEST)
        .expect("the manifest")
        .pop()
        .expect("the manifest has items");
    assert!(shown_page(&mut run).contains(&last.name));
    key(&mut run, KeyCode::Enter);
    assert_eq!(&shown_page(&mut run), pages.last().expect("pages"));
    key(&mut run, KeyCode::ArrowDown);
    assert_eq!(end_focused(&mut run), PREVIOUS);
    for page in pages.iter().rev().skip(1) {
        key(&mut run, KeyCode::Enter);
        assert_eq!(&shown_page(&mut run), page);
    }
    key(&mut run, KeyCode::ArrowDown);
    assert_eq!(end_focused(&mut run), MAIN_MENU);
    key(&mut run, KeyCode::Enter);
    back_on_the_title(&mut run);
    key(&mut run, KeyCode::Enter);
    settle(&mut run);
    assert_eq!(
        (mode(&run), run.scene()),
        (Mode::Playing, "Courtyard".into())
    );
    assert_eq!(playing(&mut run, "Player"), 1);
}

/// Criterion 2: a manifest built into the game that cannot be read gives the End one page that
/// says so, and the End works as ever: Next stays there and Main menu returns.
#[test]
fn req_demo_017_ending_a_damaged_manifest_says_so() {
    let mut run = with_screen(at_the_summit());
    let damaged = CreditPages::from_manifest("{ \"items\": [ { \"name\": ");
    run.app.world_mut().insert_resource(damaged);
    use_the_switch(&mut run);
    assert_eq!(mode(&run), Mode::Ending, "the switch leads to the End");
    let page = shown_page(&mut run);
    assert!(
        page.lines()
            .nth(1)
            .is_some_and(|line| line.starts_with(UNREADABLE)),
        "{page}"
    );
    key(&mut run, KeyCode::Enter);
    assert_eq!(shown_page(&mut run), page);
    key(&mut run, KeyCode::ArrowDown);
    key(&mut run, KeyCode::ArrowDown);
    assert_eq!(end_focused(&mut run), MAIN_MENU);
    key(&mut run, KeyCode::Enter);
    back_on_the_title(&mut run);
}

/// Criteria 3 and 4 with the mouse: Next, Previous and Main menu by clicks.
#[test]
fn req_demo_017_ending_mouse_turns_pages_and_returns() {
    let mut run = at_the_end();
    let pages = demo_pages();
    click_end(&mut run, NEXT);
    click_end(&mut run, NEXT);
    assert_eq!(shown_page(&mut run), pages[2]);
    click_end(&mut run, PREVIOUS);
    assert_eq!(shown_page(&mut run), pages[1]);
    click_end(&mut run, MAIN_MENU);
    back_on_the_title(&mut run);
    click(&mut run, Mode::Title, START);
    settle(&mut run);
    assert_eq!(
        (mode(&run), run.scene()),
        (Mode::Playing, "Courtyard".into())
    );
}

/// The title after Main menu: shown once, with Start in focus and nothing pressed on it.
fn back_on_the_title(run: &mut Run) {
    settle(run);
    assert_eq!((mode(run), shows(run)), (Mode::Title, "title".into()));
    assert_eq!(focused(run, Mode::Title), START);
    run.frames(10);
    assert_eq!(mode(run), Mode::Title);
    let pressed = heard(run).1;
    let main_menu = pressed.iter().filter(|name| *name == MAIN_MENU).count();
    assert_eq!(main_menu, 1, "one return: {pressed:?}");
    assert!(!pressed.iter().any(|name| name == START), "{pressed:?}");
    assert!(!ended(run));
}

/// Criterion 4: both changes of the End hold their read with the loading view, and a failed
/// read offers Retry, which then arrives.
#[test]
fn req_demo_017_ending_changes_wait_for_and_survive_failed_reads() {
    let (mut run, gate) = gated(at_the_summit());
    gate.set(|gate| gate.failing = Some("End.vscene"));
    use_the_switch(&mut run);
    settle_alone(&mut run);
    assert_eq!(mode(&run), Mode::Failed);
    let (_, menu, _) = menu_of(&mut run, Mode::Failed);
    assert!(menu.items[0].text().contains("End"), "{:?}", menu.items[0]);
    gate.set(|gate| {
        gate.failing = None;
        gate.held = Some("End.vscene");
    });
    click(&mut run, Mode::Failed, RETRY);
    for _ in 0..3 {
        run.frame(&[]);
        assert_eq!(mode(&run), Mode::Loading);
        assert_eq!(
            run.scene(),
            "Tower",
            "the Tower is shown until the End is read"
        );
    }
    gate.set(|gate| gate.held = None);
    settle_alone(&mut run);
    assert_eq!((mode(&run), run.scene()), (Mode::Ending, "End".into()));
    gate.set(|gate| gate.failing = Some("Courtyard.vscene"));
    click_end(&mut run, MAIN_MENU);
    settle_alone(&mut run);
    assert_eq!(mode(&run), Mode::Failed);
    gate.set(|gate| gate.failing = None);
    click(&mut run, Mode::Failed, RETRY);
    settle_alone(&mut run);
    assert_eq!(mode(&run), Mode::Title);
}

/// Criterion 1: the End is a scene of the project as the editor saves it, so that opening it
/// in the editor and saving it again gives the same file.
#[test]
fn req_demo_017_ending_the_end_scene_is_as_the_editor_saves_it() {
    let file = std::path::Path::new(PROJECT_FOLDER).join("Content/Scenes/End.vscene");
    let text = std::fs::read_to_string(&file).expect("the End is in the project");
    let scene = SceneDocument::from_json(&text).expect("the End is a scene");
    assert_eq!(scene.format_version, 3);
    assert_eq!(scene.to_json().expect("the End is written"), text);
}

/// Criterion 3: each page fits the screen at 1280 × 720 and 1920 × 1080 with room to spare,
/// in lines that fit the width of the menu, of characters that the font of the engine has.
#[test]
fn req_demo_017_ending_every_page_fits_both_screens() {
    let mut run = at_the_end();
    let (_, mut menu, _) = end_menu(&mut run);
    let width = menu.look.button[0];
    for page in demo_pages() {
        for line in page.lines() {
            assert!(
                line.chars().all(|c| c == ' ' || c.is_ascii_graphic()),
                "{line}"
            );
            // Wider than any letter of a line of the credits but a capital W or M.
            let wide = line.chars().count() as f32 * menu.look.label_size * 0.62;
            assert!(wide <= width, "{line}");
        }
        let Some(MenuItem::Label { text }) = menu.items.get_mut(1) else {
            panic!("the credits label");
        };
        text.clone_from(&page);
        for size in [[1280, 720], [1920, 1080]] {
            let area = vibe_engine::ui::ScreenArea { size, scale: 1.0 };
            let panel = vibe_engine::ui::MenuLayout::of(
                &menu,
                area,
                &mut vibe_engine::ui::MenuTexts::new(),
            )
            .panel;
            assert!(panel.x >= 0.0 && panel.y >= 16.0, "{size:?}: {panel:?}");
            assert!(
                panel.x + panel.width <= size[0] as f32,
                "{size:?}: {panel:?}"
            );
            assert!(
                panel.y + panel.height <= size[1] as f32 - 16.0,
                "{size:?}: {panel:?}"
            );
        }
    }
}

#[path = "ending/credits.rs"]
mod credits;
