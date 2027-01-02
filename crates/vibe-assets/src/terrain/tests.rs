//! Tests of the reader of a terrain (REQ-ASSET-045).

use super::{HeightTile, OnePlace, RoadTile, TerrainError, TerrainHeader, TileAt};

/// A header with two levels: sixteen fine tiles under one coarse tile.
fn header() -> String {
    let fine: Vec<String> = (0..16)
        .map(|n| format!("[{}, {}]", 8 + n % 4, -4 + n / 4))
        .collect();
    format!(
        r#"{{ "version": 1, "origin": [-2304, -1792], "height_min": 0.0, "height_max": 196.605,
            "tile_cells": 256,
            "levels": [ {{ "spacing": 0.25, "tiles": [{}] }}, {{ "spacing": 1.0, "tiles": [[2, -1]] }} ],
            "layers": [ {{ "name": "rock", "metres": 3.2 }} ],
            "extra": [ {{ "name": "flow", "unit": "fraction", "scale": 0.5 }} ],
            "road": {{ "unit": "mm", "tiles": [[8, -4]] }} }}"#,
        fine.join(", ")
    )
}

#[test]
fn req_asset_045_a_header_gives_the_levels_the_heights_and_the_places_of_the_tiles() {
    let header = TerrainHeader::parse(&header()).expect("a header");
    assert_eq!(header.levels.len(), 2);
    assert_eq!(header.levels[0].tiles.len(), 16);
    assert_eq!(header.posts(), 257);
    assert_eq!(header.layers[0].name, "rock");
    assert!(header.road.contains(&[8, -4]));
    // One code is three millimetres here, and the last code is the greatest height.
    assert!((header.height_step() - 0.003).abs() < 1e-7);
    assert!((header.metres(u16::MAX) - 196.605).abs() < 1e-3);
    // A tile of the fine level is 64 m wide and one of the coarse level 256 m, from one origin.
    let fine = TileAt {
        level: 0,
        tile: [8, -4],
    };
    assert_eq!(
        header.corner(fine),
        [-2304.0 + 8.0 * 64.0, -1792.0 - 4.0 * 64.0]
    );
    assert_eq!(
        header.corner(fine.coarser()),
        [-2304.0 + 2.0 * 256.0, -1792.0 - 256.0]
    );
    assert!(header.has(fine) && header.has(fine.coarser()));
    assert!(!header.has(TileAt {
        level: 0,
        tile: [7, -4]
    }));
    let file = TerrainHeader::file("height", fine, "r16");
    assert_eq!(file.to_str(), Some("height/L0/x8_z-4.r16"));
}

#[test]
fn req_asset_045_the_tile_over_a_tile_is_found_on_both_sides_of_the_origin() {
    let over = |tile| TileAt { level: 0, tile }.coarser().tile;
    assert_eq!(over([0, 3]), [0, 0]);
    assert_eq!(over([4, 7]), [1, 1]);
    assert_eq!(over([-1, -4]), [-1, -1]);
    assert_eq!(over([-5, -8]), [-2, -2]);
}

#[test]
fn req_asset_045_a_header_that_cannot_be_drawn_is_refused_with_its_reason() {
    let good = header();
    let refused = |from: &str, to: &str| {
        assert!(good.contains(from), "the header has {from}");
        TerrainHeader::parse(&good.replace(from, to)).expect_err("a header that is refused")
    };
    assert_eq!(
        refused(r#""version": 1"#, r#""version": 2"#),
        TerrainError::Version(2)
    );
    let spacing = refused(r#""spacing": 1.0"#, r#""spacing": 0.5"#);
    assert!(
        matches!(spacing, TerrainError::Spacing { level: 1, .. }),
        "{spacing:?}"
    );
    // A fine tile with no coarse tile over it.
    let alone = refused("[[2, -1]]", "[[3, -1]]");
    assert!(
        matches!(alone, TerrainError::NoCoarserTile { level: 0, .. }),
        "{alone:?}"
    );
    let twice = refused("[[2, -1]]", "[[2, -1], [2, -1]]");
    assert_eq!(
        twice,
        TerrainError::Twice {
            level: 1,
            tile: [2, -1]
        }
    );
    let road = refused(r#""tiles": [[8, -4]] }"#, r#""tiles": [[7, -4]] }"#);
    assert_eq!(road, TerrainError::RoadWithoutGround([7, -4]));
    // A tile of the road that is named twice is a tile that is named twice.
    let road_twice = good.replace(
        r#""tiles": [[8, -4]] }"#,
        r#""tiles": [[8, -4], [8, -4]] }"#,
    );
    let road_twice = TerrainHeader::parse(&road_twice).expect_err("a road tile named twice");
    assert_eq!(road_twice, TerrainError::RoadTwice([8, -4]));
    for (from, to) in [
        (r#""height_max": 196.605"#, r#""height_max": 0.0"#),
        (r#""tile_cells": 256"#, r#""tile_cells": 250"#),
        (r#""unit": "mm""#, r#""unit": "m""#),
        (r#""spacing": 0.25"#, r#""spacing": 0.0"#),
    ] {
        let number = refused(from, to);
        assert!(
            matches!(number, TerrainError::Number(_)),
            "{from}: {number:?}"
        );
    }
    let broken = TerrainHeader::parse("{").expect_err("no header");
    assert!(matches!(broken, TerrainError::Header(_)));
}

/// A header of two levels with tiles of 16 cells: the tiles `fine` under the tiles `wide`.
fn small_header(fine: &str, wide: &str) -> String {
    format!(
        r#"{{ "version": 1, "origin": [0, 0], "height_min": 0.0, "height_max": 65.535,
            "tile_cells": 16,
            "levels": [ {{ "spacing": 0.5, "tiles": [{fine}] }}, {{ "spacing": 2.0, "tiles": [{wide}] }} ] }}"#
    )
}

/// Headers that the form allows and that nothing can be made of (the review of pull request
/// 1730): each made what reads the terrain stop with a panic.
#[test]
fn req_asset_045_a_header_without_a_tile_or_with_a_tile_too_far_is_refused() {
    assert!(TerrainHeader::parse(&small_header("[0, 0]", "[0, 0]")).is_ok());
    // No level has a tile: there is no ground, and a texture of no layers cannot be made.
    let empty = TerrainHeader::parse(&small_header("", ""));
    let empty = empty.expect_err("a terrain without a tile");
    assert_eq!(empty, TerrainError::Number("no level has a tile"));
    // A tile whose posts cannot be counted: 134,217,728 tiles of 16 cells from the origin.
    let far = TerrainHeader::parse(&small_header("[134217728, 0]", "[33554432, 0]"));
    let far = far.expect_err("a tile too far from the origin");
    let tile = [134_217_728, 0];
    assert_eq!(far, TerrainError::TooFar { level: 0, tile });
    assert!(far.to_string().contains("16777216 posts"), "{far}");
    let far = TerrainHeader::parse(&small_header("[0, -134217729]", "[0, -33554433]"));
    let far = far.expect_err("a tile too far from the origin, below zero");
    let tile = [0, -134_217_729];
    assert_eq!(far, TerrainError::TooFar { level: 0, tile });
    // The last tile that can be counted, on both sides: 2 to the power of 24 posts of 0.5 m.
    let last = small_header("[1048575, -1048576]", "[262143, -262144]");
    assert!(TerrainHeader::parse(&last).is_ok());
    let beyond = small_header("[1048576, 0]", "[262144, 0]");
    assert!(TerrainHeader::parse(&beyond).is_err());
}

/// Numbers that the text can hold and that the numbers of 32 bits of the picture and of physics
/// cannot (the review of pull request 1730): the ground was then at no place, or had no collider
/// and no reason.
#[test]
fn req_asset_045_a_header_whose_numbers_do_not_fit_in_32_bits_is_refused() {
    let good = small_header("[0, 0]", "[0, 0]");
    let read = |changes: &[(&str, &str)]| {
        let mut text = good.clone();
        for (from, to) in changes {
            assert!(text.contains(from), "the header has {from}");
            text = text.replace(from, to);
        }
        TerrainHeader::parse(&text)
    };
    let (finest, next) = (r#""spacing": 0.5"#, r#""spacing": 2.0"#);
    let (low, high) = (r#""height_min": 0.0"#, r#""height_max": 65.535"#);
    let origin = r#""origin": [0, 0]"#;
    let refused: [&[(&str, &str)]; 11] = [
        &[(origin, r#""origin": [1e39, 0]"#)],
        &[(origin, r#""origin": [0, -1e39]"#)],
        // A number of 32 bits holds this one, and not the next post beside it.
        &[(origin, r#""origin": [8388600, 0]"#)],
        &[(finest, r#""spacing": 1e39"#), (next, r#""spacing": 4e39"#)],
        &[
            (finest, r#""spacing": 1e-39"#),
            (next, r#""spacing": 4e-39"#),
        ],
        // Four times the first spacing is more than a number of 64 bits holds.
        &[
            (finest, r#""spacing": 1e308"#),
            (next, r#""spacing": 1e308"#),
        ],
        &[(finest, r#""spacing": 1e17"#), (next, r#""spacing": 4e17"#)],
        &[
            (low, r#""height_min": -3e38"#),
            (high, r#""height_max": 3e38"#),
        ],
        &[(high, r#""height_max": 1e39"#)],
        &[(high, r#""height_max": 3e38"#)],
        &[(high, r#""height_max": 1e-44"#)],
    ];
    for changes in refused {
        let header = read(changes);
        assert!(
            matches!(header, Err(TerrainError::Number(_))),
            "{changes:?}: {header:?}"
        );
    }
    // The last place at which the posts are told apart: 2 to the power of 24 posts of 0.5 m.
    let last = read(&[(origin, r#""origin": [8388576, -8388608]"#)]);
    assert!(last.is_ok(), "{last:?}");
}

/// The header of one tile a level with the spacings, the origin and the tiles that are given.
fn placed(spacing: [&str; 2], origin: [i32; 2], tiles: [[i32; 2]; 2]) -> String {
    let [fine, wide] = tiles.map(|tile| format!("{tile:?}"));
    small_header(&fine, &wide)
        .replace(r#""origin": [0, 0]"#, &format!(r#""origin": {origin:?}"#))
        .replace(": 0.5,", &format!(": {},", spacing[0]))
        .replace(": 2.0,", &format!(": {},", spacing[1]))
}

const TENTHS: [&str; 2] = ["0.1", "0.4"];

/// A spacing that is no power of two is rounded for each post: 1,600 km from the origin two posts
/// 0.1 m apart have one place, where 2 to the power of 24 of them would be 1,677 km (the third
/// review of pull request 1730). The reason names the tile, the axis and what helps.
#[test]
fn req_asset_045_ground_whose_posts_are_rounded_onto_one_place_is_refused() {
    let none = [[0, 0]; 2];
    let in_the_world = [
        ([1_600_000, 0], none, "x"),
        ([0, 1_600_000], none, "z"),
        ([-1_600_000, 0], none, "x"),
        // So far out by the number of the tile: another number would not help.
        ([0, 0], [[1_000_000, 0], [250_000, 0]], "x"),
    ];
    // The ground lies at 0 m and at 400 km, and its posts have the numbers from 16,000,000 on
    // (the fourth review).
    let high = [[1_000_000, 0], [250_000, 0]];
    let by_number = [
        ([-1_600_000, 0], high, "x"),
        ([-1_200_000, 0], high, "x"),
        ([0, -1_600_000], high.map(|[x, z]| [z, x]), "z"),
    ];
    let causes = [OnePlace::InTheWorld, OnePlace::ByTheirNumber];
    for (cases, cause) in [&in_the_world[..], &by_number].into_iter().zip(causes) {
        for (origin, tiles, axis) in cases.iter().copied() {
            let refused = TerrainHeader::parse(&placed(TENTHS, origin, tiles));
            let expected = TerrainError::OnePlace {
                level: 0,
                tile: tiles[0],
                axis,
                cause,
            };
            assert_eq!(refused.expect_err("posts on one place"), expected);
        }
    }
}

/// The same ground with numbers from 0 on, and a spacing that is a power of two, are read.
#[test]
fn req_asset_045_ground_whose_posts_have_places_of_their_own_is_read() {
    let none = [[0, 0]; 2];
    let high = [[1_000_000, 0], [250_000, 0]];
    for (spacing, origin, tiles) in [
        (TENTHS, [0, 0], none),
        (TENTHS, [400_000, -400_000], none),
        (["0.125", "0.5"], [1_600_000, 0], none),
        (["0.125", "0.5"], [-1_600_000, 0], high),
    ] {
        let header = TerrainHeader::parse(&placed(spacing, origin, tiles));
        assert!(header.is_ok(), "{spacing:?} {origin:?}: {header:?}");
    }
}

#[test]
fn req_asset_045_the_maps_of_a_tile_are_read_by_rows_with_the_lower_byte_first() {
    // Three posts a side: the codes 0, 1, 2 in the first row, and 0x0102 last.
    let mut bytes = vec![0_u8; 18];
    bytes[2] = 1;
    bytes[4] = 2;
    bytes[6] = 0x34;
    bytes[7] = 0x12;
    bytes[16] = 0x02;
    bytes[17] = 0x01;
    let heights = HeightTile::from_bytes(3, &bytes).expect("a tile");
    assert_eq!(heights.code(1, 0), 1);
    assert_eq!(heights.code(2, 0), 2);
    assert_eq!(heights.code(0, 1), 0x1234);
    assert_eq!(heights.code(2, 2), 0x0102);
    assert_eq!(heights, HeightTile::from_codes(3, heights.codes().to_vec()));
    // The road's numbers have a sign: 0xFFFF is one millimetre inside the paved part.
    bytes[0] = 0xFF;
    bytes[1] = 0xFF;
    let road = RoadTile::from_bytes(3, &bytes).expect("a tile");
    assert_eq!(road.millimetres()[0], -1);
    assert_eq!(road.millimetres()[3], 0x1234);
    let short = HeightTile::from_bytes(3, &bytes[..17]).expect_err("a file that is too short");
    assert_eq!(
        short,
        TerrainError::Size {
            posts: 3,
            wanted: 18,
            found: 17
        }
    );
}
