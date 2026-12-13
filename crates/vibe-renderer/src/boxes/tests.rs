//! What a box is sent to the GPU as. The pictures are tested in
//! `crates/vibe-engine/tests/render_features/menus.rs`.

use super::pipeline::BoxInstance;
use super::{is_seen, BoxBorder, BoxDraw};

fn solid(rect: [f32; 4], alpha: f32) -> BoxDraw {
    BoxDraw {
        rect,
        color: [1.0, 1.0, 1.0, alpha],
        border: None,
        corner: 0.0,
    }
}

#[test]
fn req_ui_005_a_box_that_covers_no_pixel_is_left_out() {
    assert!(is_seen(&&solid([0.0, 0.0, 10.0, 10.0], 1.0)));
    assert!(!is_seen(&&solid([0.0, 0.0, 0.0, 10.0], 1.0)));
    assert!(!is_seen(&&solid([0.0, 0.0, 10.0, -1.0], 1.0)));
    assert!(!is_seen(&&solid([0.0, 0.0, 10.0, 10.0], 0.0)));
    let border = BoxBorder {
        width: 2.0,
        color: [1.0; 4],
    };
    let outlined = BoxDraw {
        border: Some(border),
        ..solid([0.0, 0.0, 10.0, 10.0], 0.0)
    };
    assert!(is_seen(&&outlined), "only its border is seen");
}

#[test]
fn req_ui_005_a_negative_border_or_corner_is_none() {
    let draw = BoxDraw {
        border: Some(BoxBorder {
            width: -3.0,
            color: [1.0; 4],
        }),
        corner: -4.0,
        ..solid([0.0, 0.0, 10.0, 10.0], 1.0)
    };
    let square = BoxDraw {
        border: Some(BoxBorder {
            width: 0.0,
            color: [1.0; 4],
        }),
        corner: 0.0,
        ..draw
    };
    assert_eq!(BoxInstance::new(&draw), BoxInstance::new(&square));
}
