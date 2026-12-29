//! Tests of the reader of a terrain (REQ-ASSET-045).

use super::{HeightTile, RoadTile, TerrainError, TerrainHeader, TileAt};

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
