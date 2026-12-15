//! REQ-TEXT-003 and REQ-TEXT-004: layout without a GPU, and layouts that are kept.

use vibe_text::{Align, Fonts, LayoutCache, Text, TextLayout, TextStyle};

const SENTENCE: &str = "The quick brown fox jumps over the lazy dog";

fn sentence(align: Align) -> Text {
    Text::new(SENTENCE, TextStyle::new(20.0))
        .with_width(200.0)
        .with_align(align)
}

#[test]
fn req_text_003_2_lines_break_at_the_width_and_are_aligned() {
    let mut fonts = Fonts::new();
    let left = fonts.layout(&sentence(Align::Left));
    assert_eq!(left.lines().len(), 3);
    for line in left.lines() {
        assert_eq!(line.x, 0.0);
        assert!(line.width <= 200.0);
    }

    let center = fonts.layout(&sentence(Align::Center));
    for (line, base) in center.lines().iter().zip(left.lines()) {
        assert!(
            (line.x - (200.0 - base.width) / 2.0).abs() < 0.5,
            "{line:?}"
        );
    }

    let right = fonts.layout(&sentence(Align::Right));
    for line in right.lines() {
        assert!((line.x + line.width - 200.0).abs() < 0.5, "{line:?}");
    }

    let justified = fonts.layout(&sentence(Align::Justified));
    let lines = justified.lines();
    assert!((lines[0].width - 200.0).abs() < 0.5, "{:?}", lines[0]);
    assert_eq!(lines[2].x, 0.0);
}

/// Without a width, the width of a text is that of its longest line.
#[test]
fn req_text_003_2_lines_without_a_width_are_aligned_in_the_longest_one() {
    let mut fonts = Fonts::new();
    let mut layout = |align| {
        let text = Text::new("Hi\nA longer line\n\nthree", TextStyle::new(20.0));
        fonts.layout(&text.with_align(align))
    };
    let left = layout(Align::Left);
    let (width, _) = left.size();
    assert_eq!(left.lines()[1].width, width);
    // The part of the free room that is before a line. A line that ends at a `\n` is not
    // stretched.
    for (align, part) in [
        (Align::Left, 0.0),
        (Align::Center, 0.5),
        (Align::Right, 1.0),
        (Align::Justified, 0.0),
    ] {
        let aligned = layout(align);
        assert_eq!(aligned.size(), left.size(), "{align:?}");
        for (line, base) in aligned.lines().iter().zip(left.lines()) {
            assert_eq!(line.width, base.width, "{align:?}");
            let expected = (width - base.width) * part;
            assert!((line.x - expected).abs() < 0.01, "{align:?}: {line:?}");
        }
        // The glyphs are where their lines are.
        let first = aligned.glyphs().next().expect("a glyph");
        assert!((first.x - aligned.lines()[0].x).abs() < 0.01, "{align:?}");
    }
}

#[test]
fn req_text_003_3_parts_have_their_own_size_and_colour() {
    let mut fonts = Fonts::new();
    let red = [1.0, 0.0, 0.0, 1.0];
    let text =
        Text::new("ab", TextStyle::new(20.0)).with_span("cd", TextStyle::new(40.0).with_color(red));
    let layout = fonts.layout(&text);
    // 2 * 12 + 2 * 24 pixels, and the line is as high as its largest part.
    assert_eq!(layout.size(), (72.0, 52.0));
    let colors: Vec<_> = layout.place([0.0, 0.0]).map(|glyph| glyph.color).collect();
    assert_eq!(colors, vec![None, None, Some(red), Some(red)]);
}

/// The smallest box around all drawn pixels, relative to the text's top left corner.
fn ink(fonts: &mut Fonts, layout: &TextLayout) -> [i32; 4] {
    let mut bounds = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    let glyphs: Vec<_> = layout.place([0.0, 0.0]).collect();
    for glyph in glyphs {
        let Some(image) = fonts.rasterize(glyph.key) else {
            continue;
        };
        let (x, y) = (glyph.x + image.left, glyph.y - image.top);
        bounds[0] = bounds[0].min(x);
        bounds[1] = bounds[1].min(y);
        bounds[2] = bounds[2].max(x + image.width as i32);
        bounds[3] = bounds[3].max(y + image.height as i32);
    }
    bounds
}

#[test]
fn req_text_003_4_the_reported_size_is_the_drawn_size() {
    let mut fonts = Fonts::new();
    for text in [
        Text::new("Hello, world! Ag|", TextStyle::new(20.0)),
        Text::new("[Mgjpqy]\n{0123456789}", TextStyle::new(33.0)),
        sentence(Align::Right),
    ] {
        let layout = fonts.layout(&text);
        let (width, height) = layout.size();
        let [left, top, right, bottom] = ink(&mut fonts, &layout);
        // Glyphs may reach one pixel past their advance, by antialiasing.
        assert!(
            left >= -1 && right as f32 <= width + 1.0,
            "{left}..{right} in {width}"
        );
        assert!(
            top >= 0 && bottom as f32 <= height,
            "{top}..{bottom} in {height}"
        );
        // And the size is not much larger than what is drawn.
        assert!(right as f32 >= width - 30.0 && bottom as f32 >= height - 15.0);
    }
}

#[test]
fn req_text_003_5_a_text_that_does_not_fit_ends_with_an_ellipsis() {
    let mut fonts = Fonts::new();
    let style = TextStyle::new(20.0);
    let cut = Text::new(SENTENCE, style.clone())
        .with_width(200.0)
        .with_ellipsis(1);
    let layout = fonts.layout(&cut);
    assert_eq!(layout.lines().len(), 1);
    assert!(layout.lines()[0].width <= 200.0);

    // The last glyph is the ellipsis of the font.
    let ellipsis = fonts.layout(&Text::new("…", style));
    let last = layout.place([0.0, 0.0]).last().expect("glyphs");
    let expected = ellipsis.place([0.0, 0.0]).next().expect("glyph");
    assert_eq!(last.key, expected.key);
}

#[test]
fn req_text_003_6_req_text_004_1_the_size_is_known_without_a_gpu_and_kept() {
    let mut fonts = Fonts::new();
    let mut cache = LayoutCache::new();
    let texts: Vec<Text> = (0..10)
        .map(|i| Text::new(format!("Line {i}"), TextStyle::new(20.0)))
        .collect();
    for text in &texts {
        assert_eq!(cache.get(&mut fonts, text).size(), (72.0, 26.0));
    }
    cache.end_frame();
    assert_eq!(cache.layouts(), 10);

    // The same texts in a second frame lay out nothing.
    for text in &texts {
        cache.get(&mut fonts, text);
    }
    cache.end_frame();
    assert_eq!(cache.layouts(), 10);
}

#[test]
fn req_text_004_2_only_the_text_that_changes_is_laid_out_again() {
    let mut fonts = Fonts::new();
    let mut cache = LayoutCache::new();
    let mut texts: Vec<Text> = (0..10)
        .map(|i| Text::new(format!("Line {i}"), TextStyle::new(20.0)))
        .collect();
    for text in &texts {
        cache.get(&mut fonts, text);
    }
    cache.end_frame();

    texts[3] = Text::new("Changed", TextStyle::new(20.0));
    texts[7] = texts[7].clone().with_width(500.0);
    for text in &texts {
        cache.get(&mut fonts, text);
    }
    cache.end_frame();
    assert_eq!(cache.layouts(), 12);
}

#[test]
fn req_text_004_3_moving_a_text_needs_no_new_layout() {
    let mut fonts = Fonts::new();
    let mut cache = LayoutCache::new();
    let text = Text::new("Moving", TextStyle::new(20.0));
    let layout = cache.get(&mut fonts, &text);
    let here: Vec<_> = layout.place([0.0, 0.0]).collect();
    let there: Vec<_> = layout.place([100.0, 50.0]).collect();
    assert_eq!(here.len(), there.len());
    for (a, b) in here.iter().zip(&there) {
        assert_eq!((b.x - a.x, b.y - a.y), (100, 50));
    }
    cache.end_frame();
    // The colour is given when the layout is drawn: the same text is the same layout.
    cache.get(&mut fonts, &text);
    assert_eq!(cache.layouts(), 1);
}

#[test]
fn req_text_004_6_texts_that_are_not_shown_cost_nothing() {
    let mut fonts = Fonts::new();
    let mut cache = LayoutCache::new();
    cache.get(&mut fonts, &Text::new("Shown once", TextStyle::new(20.0)));
    cache.end_frame();
    assert_eq!(cache.len(), 1);
    cache.end_frame();
    assert!(cache.is_empty());
}
