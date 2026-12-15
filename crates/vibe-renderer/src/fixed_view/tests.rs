use super::*;

const VIEW: FixedView = FixedView::new(320, 180);

// REQ-RND-057, criterion 2
#[test]
fn req_rnd_057_the_factor_is_the_largest_whole_number_that_fits() {
    let cases = [
        ((320, 180), 1.0),
        ((639, 359), 1.0),
        ((640, 360), 2.0),
        ((1280, 720), 4.0),
        ((1280, 800), 4.0),
        ((1366, 768), 4.0),
        ((1600, 900), 5.0),
        ((1920, 1080), 6.0),
        ((1920, 1200), 6.0),
        ((2560, 1440), 8.0),
        ((3840, 2160), 12.0),
        ((800, 600), 2.0),
        ((1081, 1921), 3.0),
        ((10_000, 181), 1.0),
    ];
    for (window, factor) in cases {
        assert_eq!(VIEW.factor(window), factor, "{window:?}");
    }
    // Every size from that of the picture to five times it.
    for width in 320..1600 {
        for height in [180, 359, 360, 541, 900, 4000] {
            let factor = VIEW.factor((width, height));
            assert_eq!(factor.fract(), 0.0, "{width} x {height}");
            let fits =
                |factor: f32| 320.0 * factor <= width as f32 && 180.0 * factor <= height as f32;
            assert!(
                fits(factor) && !fits(factor + 1.0),
                "{width} x {height}: {factor}"
            );
        }
    }
}

// REQ-RND-057, criterion 3
#[test]
fn req_rnd_057_the_picture_is_in_the_middle_at_whole_pixels() {
    let cases = [
        ((320, 180), [0.0, 0.0]),
        ((1280, 720), [0.0, 0.0]),
        ((1280, 800), [0.0, 40.0]),
        ((1366, 768), [43.0, 24.0]),
        ((1367, 769), [43.0, 24.0]),
        ((1368, 770), [44.0, 25.0]),
        ((800, 600), [80.0, 120.0]),
    ];
    for (window, corner) in cases {
        assert_eq!(VIEW.corner(window), Vec2::from(corner), "{window:?}");
    }
    for width in 320..1000 {
        for height in [180, 181, 400, 401] {
            let shown = shown_in((320, 180), (width, height));
            let right = width as f32 - shown.corner.x - shown.size.x;
            let below = height as f32 - shown.corner.y - shown.size.y;
            assert!(shown.corner.cmpge(Vec2::ZERO).all(), "{width} x {height}");
            assert_eq!(shown.corner.fract(), Vec2::ZERO, "{width} x {height}");
            assert!((right - shown.corner.x) == 0.0 || (right - shown.corner.x) == 1.0);
            assert!((below - shown.corner.y) == 0.0 || (below - shown.corner.y) == 1.0);
            assert_eq!(shown.size, Vec2::new(320.0, 180.0) * shown.factor);
        }
    }
}

// REQ-RND-057, criterion 5
#[test]
fn req_rnd_057_a_smaller_window_shows_the_whole_picture_made_smaller() {
    let cases = [
        // Too narrow: the width fills the window, and the height has a border.
        ((160, 180), 0.5, [0.0, 45.0]),
        // Too low.
        ((320, 90), 0.5, [80.0, 0.0]),
        ((300, 100), 100.0 / 180.0, [61.0, 0.0]),
        ((1, 1), 1.0 / 320.0, [0.0, 0.0]),
    ];
    for (window, factor, corner) in cases {
        let shown = shown_in((320, 180), window);
        assert!(
            (shown.factor - factor).abs() < 1e-6,
            "{window:?}: {shown:?}"
        );
        assert_eq!(shown.corner, Vec2::from(corner), "{window:?}");
        let window = Vec2::new(window.0 as f32, window.1 as f32);
        let inside = (shown.corner + shown.size).cmple(window + 1e-3).all();
        assert!(inside, "{window}: {shown:?}");
        let fills = (shown.size - window).abs().cmplt(Vec2::splat(1e-3)).any();
        assert!(fills, "{window}: {shown:?}");
    }
}

#[test]
fn req_rnd_057_the_border_is_black_unless_it_is_set() {
    assert_eq!(VIEW.border, [0, 0, 0]);
    assert_eq!(VIEW.with_border([1, 2, 3]).border, [1, 2, 3]);
    assert_eq!(VIEW.with_border([1, 2, 3]).width, 320);
}
