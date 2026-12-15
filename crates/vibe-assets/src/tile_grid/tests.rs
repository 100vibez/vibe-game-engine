//! Reading `.vtiles` files (REQ-ASSET-028).

use super::*;

fn error_of(text: &str) -> TileGridError {
    TileGrid::parse(text).expect_err("the file is wrong")
}

// REQ-ASSET-028, criterion 1
#[test]
fn req_asset_028_rows_are_lines_and_tiles_are_numbers_with_letters() {
    let grid = TileGrid::parse("tiles = '''\n4 . 12\n7x 7yr 0rxy\n'''\n").expect("a grid");
    assert_eq!((grid.columns(), grid.rows()), (3, 2));
    assert_eq!(grid.tile(0, 0), Some(Tile::new(4)));
    assert_eq!(grid.tile(1, 0), None);
    assert_eq!(grid.tile(2, 0), Some(Tile::new(12)));
    let mirrored = Tile {
        mirror_x: true,
        ..Tile::new(7)
    };
    assert_eq!(grid.tile(0, 1), Some(mirrored));
    let turned = Tile {
        mirror_y: true,
        turned: true,
        ..Tile::new(7)
    };
    assert_eq!(grid.tile(1, 1), Some(turned));
    let all = Tile {
        mirror_x: true,
        mirror_y: true,
        turned: true,
        ..Tile::new(0)
    };
    assert_eq!(grid.tile(2, 1), Some(all));
    assert_eq!(grid.tile(3, 0), None, "outside");
    assert_eq!(grid.tile(0, 2), None, "outside");
}

#[test]
fn req_asset_028_spaces_and_empty_lines_do_not_count() {
    let text = "# A comment\ntiles = '''\n\n   1    2\n\n3 4   \n'''\n";
    let grid = TileGrid::parse(text).expect("a grid");
    assert_eq!((grid.columns(), grid.rows()), (2, 2));
    assert_eq!(grid.tile(1, 1), Some(Tile::new(4)));
    let one_line = TileGrid::parse("tiles = \"5 6\"").expect("a grid in one line");
    assert_eq!((one_line.columns(), one_line.rows()), (2, 1));
}

// REQ-ASSET-028, criterion 2
#[test]
fn req_asset_028_what_is_wrong_is_said_with_its_line() {
    let cases = [
        ("tiles = '''\n1 2\n3\n'''\n", 3, "the row has 1 tiles"),
        ("tiles = '''\n1 2\n3 a\n'''\n", 3, "tile 2 of the row, 'a'"),
        (
            "tiles = '''\n1 2\n3 4q\n'''\n",
            3,
            "'q' is not one of the letters",
        ),
        (
            "tiles = '''\n1 2xx\n'''\n",
            2,
            "the letter 'x' is there twice",
        ),
        ("tiles = '''\n1 99999999999\n'''\n", 2, "larger than"),
        ("tiles = '''\n\n'''\n", 2, "no tiles"),
        ("\n\ntiles = 3\n", 3, "invalid type"),
        ("tiles = '1'\nsheet = 'a.vsheet'\n", 2, "unknown field"),
        ("", 1, "missing field"),
    ];
    for (text, line, part) in cases {
        let error = error_of(text);
        assert_eq!(error.line(), line, "{text:?}: {error}");
        let message = error.to_string();
        assert!(message.contains(part), "{text:?}: {message}");
        assert!(message.starts_with(&format!("line {line}: ")), "{message}");
    }
}

#[test]
fn req_asset_028_the_lines_count_from_the_quotes_in_a_file_with_line_breaks_of_two_bytes() {
    let error = error_of("tiles = '''\r\n1 2\r\n3\r\n'''\r\n");
    assert_eq!(error.line(), 3, "{error}");
}
