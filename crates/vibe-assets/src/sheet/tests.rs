//! REQ-ASSET-027: what a sheet file says, and what is wrong with one.

use std::time::Duration;

use super::{Sheet, SheetFrame};

const HERO: &str = r#"picture = "sprites/hero.png"

[grid]
cell = [16, 24]
columns = 4
rows = 2

[rects]
sword = [64, 0, 32, 16]
shield = [64, 16, 8, 8]

[lists.walk]
time = 0.1
frames = [4, 5, { cell = 6, time = 0.25 }, 5]

[lists.attack]
frames = [{ rect = "sword", time = 0.05 }, { cell = 0, time = 1 }]

[lists.block]
time = 2
frames = ["shield"]
"#;

/// The message for `HERO` with `from` replaced by `to`.
fn error(from: &str, to: &str) -> String {
    assert_eq!(HERO.matches(from).count(), 1, "{from}");
    let sheet = Sheet::parse(&HERO.replace(from, to));
    sheet.expect_err("the sheet is wrong").to_string()
}

// Criterion 1
#[test]
fn req_asset_027_a_sheet_has_a_picture_cells_names_and_lists() {
    let sheet = Sheet::parse(HERO).expect("a sheet");

    assert_eq!(sheet.picture(), "sprites/hero.png");
    assert_eq!(sheet.cell(0), Some([0, 0, 16, 24]));
    assert_eq!(sheet.cell(3), Some([48, 0, 16, 24]));
    assert_eq!(sheet.cell(4), Some([0, 24, 16, 24]));
    assert_eq!(sheet.cell(8), None);
    assert_eq!(sheet.rect("sword"), Some([64, 0, 32, 16]));
    assert_eq!(sheet.rect("bow"), None);
    assert_eq!(sheet.rect_names().collect::<Vec<_>>(), ["shield", "sword"]);
    assert_eq!(
        sheet.list_names().collect::<Vec<_>>(),
        ["attack", "block", "walk"]
    );

    let frame = |rect, millis| SheetFrame {
        rect,
        time: Duration::from_millis(millis),
    };
    let walk = sheet.list("walk").expect("the list");
    let cells = [
        frame([0, 24, 16, 24], 100),
        frame([16, 24, 16, 24], 100),
        frame([32, 24, 16, 24], 250),
        frame([16, 24, 16, 24], 100),
    ];
    assert_eq!(walk.frames(), cells);
    let attack = sheet.list("attack").expect("the list");
    let parts = [frame([64, 0, 32, 16], 50), frame([0, 0, 16, 24], 1000)];
    assert_eq!(attack.frames(), parts);
    let block = sheet.list("block").expect("the list");
    assert_eq!(block.frames(), [frame([64, 16, 8, 8], 2000)]);
}

#[test]
fn req_asset_027_a_list_knows_the_frame_of_a_time() {
    let sheet = Sheet::parse(HERO).expect("a sheet");
    let walk = sheet.list("walk").expect("the list");
    let at = |millis| walk.frame_at(Duration::from_millis(millis));
    assert_eq!(walk.length(), Duration::from_millis(550));
    assert_eq!([at(0), at(99), at(100), at(449)], [0, 0, 1, 2]);
    assert_eq!([at(450), at(549), at(550), at(9000)], [3, 3, 3, 3]);
    assert_eq!(walk.end_of(2), Some(Duration::from_millis(450)));
    assert_eq!(walk.end_of(4), None);
}

#[test]
fn req_asset_027_a_grid_or_names_alone_are_enough() {
    let sheet = Sheet::parse("picture = \"a.png\"\n[rects]\nqueen = [0, 0, 8, 8]\n");
    let sheet = sheet.expect("a sheet");
    assert_eq!(sheet.cell(0), None);
    assert_eq!(sheet.rect("queen"), Some([0, 0, 8, 8]));
    let sheet =
        Sheet::parse("picture = \"a.png\"\ngrid = { cell = [8, 8], columns = 2, rows = 1 }");
    assert_eq!(sheet.expect("a sheet").cell(1), Some([8, 0, 8, 8]));
}

// Criterion 2
#[test]
fn req_asset_027_an_error_names_the_line_the_entry_and_what_is_wrong() {
    assert_eq!(
        error("5, { cell", "5, 8, { cell"),
        "line 14: the list 'walk', frame 3: there is no cell 8: the grid has 8 cells, counted \
         from 0"
    );
    assert_eq!(
        error("rect = \"sword\"", "rect = \"swrod\""),
        "line 17: the list 'attack', frame 1: no rectangle has the name 'swrod'"
    );
    assert_eq!(
        error("[\"shield\"]", "[]"),
        "line 21: the list 'block' has no frames"
    );
    assert_eq!(
        error("time = 0.1", "time = 0"),
        "line 13: the list 'walk': the time 0 is not a number of seconds above 0"
    );
    assert_eq!(
        error("time = 0.25", "time = -0.25"),
        "line 14: the list 'walk', frame 3: the time -0.25 is not a number of seconds above 0"
    );
    assert_eq!(
        error("time = 0.1\n", "\n"),
        "line 14: the list 'walk', frame 1: it has no `time`, and the list has none for all \
         its frames"
    );
    assert_eq!(
        error("[64, 0, 32, 16]", "[64, 0, 0, 16]"),
        "line 9: the rectangle 'sword' has no width or no height"
    );
    assert_eq!(
        error("\"sprites/hero.png\"", "\" \""),
        "line 1: `picture` names no file"
    );
}

#[test]
fn req_asset_027_times_that_are_no_times_are_refused() {
    for time in ["nan", "inf", "-1.0", "1e-12", "1e300"] {
        let message = error("time = 0.1", &format!("time = {time}"));
        assert!(message.starts_with("line 13: the list 'walk'"), "{message}");
    }
    // Each time is one, and the two together are none.
    let message = error(
        "[4, 5, {",
        "[{ cell = 1, time = 1.8e19 }, {cell = 1, time = 1.8e19 }, {",
    );
    assert_eq!(message, "line 14: the list 'walk' is too long");
}

#[test]
fn req_asset_027_a_grid_without_cells_is_refused() {
    for (from, to) in [
        ("cell = [16, 24]", "cell = [0, 24]"),
        ("columns = 4", "columns = 0"),
        ("rows = 2", "rows = 0"),
        ("columns = 4", "columns = 4000000000"),
    ] {
        let message = error(from, to);
        assert!(message.starts_with("line 3: the grid"), "{message}");
    }
    let message = error("[grid]\ncell = [16, 24]\ncolumns = 4\nrows = 2\n", "");
    assert!(
        message.ends_with("there is no cell 0: the sheet has no `[grid]`"),
        "{message}"
    );
}

/// What the parser of TOML finds is one line too.
#[test]
fn req_asset_027_what_a_sheet_does_not_have_is_refused_with_its_line() {
    for (from, to, line, word) in [
        ("columns = 4", "colums = 4", 5, "colums"),
        ("[rects]", "[parts]", 8, "parts"),
        ("sword = [64, 0, 32, 16]", "sword = [64, 0, 32]", 9, "4"),
        (
            "sword = [64, 0, 32, 16]",
            "sword = [-64, 0, 32, 16]",
            9,
            "-64",
        ),
        (
            "frames = [4, 5",
            "frames = [true, 5",
            14,
            "the number of a cell",
        ),
        ("frames = [4, 5", "frames = [-4, 5", 14, "-4"),
        (
            "{ cell = 0, time = 1 }",
            "{ time = 1 }",
            17,
            "either a `cell`",
        ),
        ("columns = 4", "columns = ", 5, ""),
    ] {
        let message = error(from, to);
        let start = format!("line {line}: ");
        assert!(message.starts_with(&start), "{to}: {message}");
        assert!(message.contains(word), "{to}: {message}");
        assert!(!message.contains('\n'), "{to}: {message}");
    }
    assert!(Sheet::parse("").is_err());
}

// Criterion 3
#[test]
fn req_asset_027_what_reaches_out_of_the_picture_is_found_with_its_size() {
    let sheet = Sheet::parse(HERO).expect("a sheet");
    assert_eq!(sheet.check_picture(96, 48), Ok(()));
    let message = |width, height| {
        let checked = sheet.check_picture(width, height);
        checked.expect_err("it reaches out").to_string()
    };
    assert_eq!(
        message(96, 47),
        "the grid needs 64x48 pixels and reaches out of the picture 'sprites/hero.png', 96x47 \
         pixels"
    );
    assert_eq!(
        message(95, 48),
        "the rectangle 'sword' [64, 0, 32, 16] reaches out of the picture 'sprites/hero.png', \
         95x48 pixels"
    );
    let far = HERO.replace("[64, 16, 8, 8]", "[4294967295, 0, 8, 8]");
    assert!(Sheet::parse(&far)
        .expect("a sheet")
        .check_picture(96, 48)
        .is_err());
}
