use super::*;

fn pane(width: f32, height: f32) -> Rect {
    Rect::from_min_size(pos2(7.0, 9.0), vec2(width, height))
}

#[test]
fn req_editor_278_layout_row_and_width_limits() {
    for scale in [1.0, 1.5, 2.0] {
        let ctx = egui::Context::default();
        theme::install_theme(&ctx);
        ctx.set_pixels_per_point(scale);
        let output = ctx.run_ui(Default::default(), check_layout);
        output.drop_without_applying_deltas();
    }
}

fn check_layout(ui: &mut Ui) {
    for keys in ["Shift+F1", "Ctrl+Alt+G"] {
        let game = Words::new(ui, true, keys);
        let editor = Words::new(ui, false, keys);
        let owners = [&game, &editor];
        assert!(fit(pane(364.0, 49.0), owners).is_none());
        assert!(fit(pane(27.99, 98.0), owners).is_none());
        let (icon, size) = fit(pane(28.0, 50.0), owners).expect("minimum");
        assert!(icon == CHOICES[10]);
        assert_eq!(size, vec2(24.0, 24.0));
        for (height, max) in [(50., 1), (73., 1), (74., 2), (97., 2), (98., 3)] {
            check_widths(height, max, owners);
        }
        let (rows, _) = fit(pane(364.0, 98.0), owners).expect("360 usable");
        assert!(CHOICES[..3].contains(&rows));
    }
}

/// Walk down from full width, testing each exact threshold and just below it.
fn check_widths(height: f32, max: usize, owners: [&Words; 2]) {
    let mut width = 900.0;
    let mut previous = None;
    while let Some((rows, size)) = fit(pane(width, height), owners) {
        assert!(rows.len() <= max);
        assert!(size.y + 26.0 <= height);
        assert!(size.x >= 24.0 && size.x + 4.0 <= width);
        assert!(previous != Some(rows));
        for (i, words) in owners.into_iter().enumerate() {
            let name = words.name(rows, i == 0);
            let full = format!(
                "{} {} {}",
                words.owner.text(),
                words.cap.text(),
                words.hint.text()
            );
            assert!(name.contains(&full));
            for row in rows {
                assert!(words.row_width(row) <= size.x - 10.0);
            }
        }
        let edge = size.x + 4.0;
        assert!(fit(pane(edge, height), owners).expect("fits").0 == rows);
        width = edge - 0.1;
        previous = Some(rows);
    }
    assert!(previous == Some(CHOICES[10]));
}

#[test]
fn req_editor_278_layout_contrast_and_rounding() {
    use theme::contrast_ratio;
    for bg in [BG_PANEL, BG_HOVER] {
        for colour in [TEXT_PRIMARY, TEXT_SECONDARY] {
            assert!(contrast_ratio(colour, bg) >= 4.5);
        }
        for colour in [STATE_PLAY, TEXT_SECONDARY, ACCENT] {
            assert!(contrast_ratio(colour, bg) >= 3.0);
        }
    }
    assert!(contrast_ratio(TEXT_PRIMARY, BG_ACTIVE) >= 4.5);
    assert_eq!(super::super::pixels(pane(11., 13.), 1.5), [17, 20]);
    assert_eq!(super::super::pixels(pane(0.1, 0.), 2.), [0, 0]);
}
