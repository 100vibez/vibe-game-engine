//! What a ray meets counts in the order in which it meets it, and a card by its share.

use super::*;
use crate::sky_openness::occluders::Way;

const PLACE: BlockPlace = BlockPlace {
    number: IVec3::ZERO,
    doubled: 2,
};

/// A wide triangle across the x axis.
fn across(x: f32, cover: f32) -> Occluder {
    let corners = [(-200.0, -200.0), (-200.0, 200.0), (200.0, 0.0)];
    Occluder {
        corners: corners.map(|(y, z)| Vec3::new(x, y, z)),
        cover,
    }
}

/// A flat card, from below.
fn card(y: f32, x: [f32; 2], z: [f32; 2], cover: f32) -> Vec<Occluder> {
    a_box(Vec3::new(x[0], y, z[0]), Vec3::new(x[1], y, z[1]), cover)[4..6].to_vec()
}

// REQ-RND-156, criteria 7, 8 and 10
#[test]
fn req_rnd_156_a_card_behind_a_wall_holds_nothing_back_in_whatever_order_they_come() {
    let (card, wall) = (across(18.0, 0.75), across(17.0, 1.0));
    // Out of reach of the block and of the way from the wall to the sun.
    let distant = across(-500.0, 1.0);
    let made = |things: &[Occluder]| {
        let occluders = Occluders::new(things.iter().copied());
        OpenBlock::new(PLACE, &occluders, Some(Vec3::NEG_X), Detail::Coarse)
    };
    let alone = made(&[wall]);
    assert!(alone.lit.iter().all(|lit| lit[3] > 0), "a wall in the sun");
    let orders: [(&str, &[Occluder]); 4] = [
        ("the card first", &[card, wall]),
        ("the wall first", &[wall, card]),
        ("a distant thing after them", &[card, wall, distant]),
        ("a distant thing before them", &[distant, wall, card]),
    ];
    let mut wrong = Vec::new();
    for (name, things) in orders {
        let block = made(things);
        let other = |a: &[[i8; 4]], b: &[[i8; 4]]| a.iter().zip(b).filter(|(a, b)| a != b).count();
        let (lit, cells) = (
            other(&block.lit, &alone.lit),
            other(&block.cells, &alone.cells),
        );
        println!("{name}: {lit} cells with another light, {cells} with another sky");
        if block != alone {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A number from 0 to 1 that follows from another one.
fn random(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 8) as f32 / (1 << 24) as f32
}

// REQ-RND-156, criterion 8
#[test]
fn req_rnd_156_what_a_ray_finds_does_not_depend_on_the_order_of_the_triangles() {
    let mut state = 7;
    let mut point = |size: f32| {
        let mut side = || (random(&mut state) * 2.0 - 1.0) * size;
        Vec3::new(side(), side(), side())
    };
    let mut things: Vec<Occluder> = (0..400)
        .map(|number| {
            let middle = point(40.0);
            Occluder {
                corners: [0; 3].map(|_| middle + point(9.0)),
                cover: [0.3, 0.55, 0.8, 1.0][number % 4],
            }
        })
        .collect();
    // The same wall from its other side: a ray meets both at once.
    let turned = things.iter().skip(3).step_by(4).map(|wall| {
        let [a, b, c] = wall.corners;
        Occluder {
            corners: [a, c, b],
            cover: 1.0,
        }
    });
    let turned: Vec<_> = turned.collect();
    things.extend(turned);
    let rays = directions(Detail::Fine);
    let ways = |things: &[Occluder]| -> Vec<Way> {
        let occluders = Occluders::new(things.iter().copied());
        let places = [Vec3::ZERO, Vec3::splat(11.0), Vec3::new(-20.0, 3.0, 8.0)];
        let all = places.into_iter().flat_map(|place| {
            let follow = |ray: &Vec3| occluders.follow(place, *ray, REACH);
            rays.iter().map(follow).collect::<Vec<_>>()
        });
        all.collect()
    };
    let first = ways(&things);
    let behind = first.iter().filter(|way| way.wall.is_some()).count();
    assert!(behind > 100 && behind < first.len(), "{behind} walls");
    let mut wrong = Vec::new();
    for order in 0..6 {
        let mut key = 100 + order;
        let mut shuffled: Vec<_> = things.iter().map(|one| (random(&mut key), *one)).collect();
        shuffled.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        let mut shuffled: Vec<_> = shuffled.into_iter().map(|(_, one)| one).collect();
        // A distant thing gives the tree another form.
        shuffled.insert(order as usize * 50, across(-900.0 - order as f32, 1.0));
        let again = ways(&shuffled);
        wrong.push(again.iter().zip(&first).filter(|(a, b)| a != b).count());
    }
    println!("{wrong:?} of {} ways differ", first.len());
    assert!(wrong.iter().all(|count| *count == 0), "{wrong:?}");
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_a_ray_through_the_seam_of_a_card_meets_it_once() {
    let wide = [-90.0, 90.0];
    let one = card(3.0, wide, wide, 0.4);
    let turned: Vec<_> = one
        .iter()
        .map(|half| {
            let [a, b, c] = half.corners;
            Occluder {
                corners: [b, a, c],
                ..*half
            }
        })
        .collect();
    // Four cards that meet in a corner over the origin.
    let sides = [[-90.0, 0.0], [0.0, 90.0]];
    let four = sides.iter().flat_map(|x| sides.map(|z| (*x, z)));
    let four: Vec<_> = four.flat_map(|(x, z)| card(3.0, x, z, 0.4)).collect();
    let two = [one.clone(), card(4.0, wide, wide, 0.5)].concat();
    let wall = card(3.0, wide, wide, 1.0);
    let cases = [
        ("a card", one, 0.6),
        ("the same from its other side", turned, 0.6),
        ("four cards that meet", four, 0.6),
        ("two cards one above the other", two, 0.3),
        ("a wall", wall, 0.0),
    ];
    let mut wrong = Vec::new();
    for (name, things, through) in cases {
        let things = Occluders::new(things);
        for place in [
            Vec3::ZERO,
            Vec3::new(8.0, 0.0, 8.0),
            Vec3::new(-8.0, 0.0, 8.0),
        ] {
            let open = things.follow(place, Vec3::Y, REACH).open;
            if (open - through).abs() > 1e-6 {
                wrong.push(format!("{name} at {place}: {open}, not {through}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_a_card_that_holds_nothing_back_is_as_no_card() {
    let (x, z) = ([4.0, 12.0], [-4.0, 20.0]);
    let wall = card(8.75, x, z, 1.0);
    let empty = card(6.0, x, z, 0.0);
    let made = |things: Vec<Occluder>| {
        let occluders = Occluders::new(things);
        OpenBlock::new(PLACE, &occluders, Some(Vec3::Y), Detail::Coarse)
    };
    let alone = made(wall.clone());
    let both = made([wall, empty].concat());
    let bits = both
        .up
        .iter()
        .zip(&alone.up)
        .map(|(a, b)| (a ^ b).count_ones());
    let most = bits.max().unwrap_or_default();
    assert!(both == alone, "up to {most} of 32 bits differ");
}

/// How far the bits of 2 x 2 x 2 cells beside one another are from what a card lets through, at the
/// most and on average, over the steepest rays.
fn off_the_share(block: &OpenBlock, detail: Detail, through: f32, steep: usize) -> (f32, f32) {
    let words = detail.words();
    let is_open = |cell: UVec3, ray: usize| {
        let word = index(cell, BLOCK_CELLS) * words + ray / 32;
        f32::from((block.up[word] >> (ray % 32) & 1) as u8)
    };
    let of_cells = |first: UVec3, ray: usize| {
        let open = cells_below(2).map(|cell| is_open(first * 2 + cell, ray));
        open.sum::<f32>() / 8.0 - through
    };
    let firsts = cells_below(BLOCK_CELLS / 2);
    let off = firsts.flat_map(|first| (0..steep).map(move |ray| of_cells(first, ray)));
    let off: Vec<f32> = off.collect();
    let most = off.iter().fold(0.0, |most: f32, off| most.max(off.abs()));
    (most, off.iter().sum::<f32>() / off.len() as f32)
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_the_bits_of_neighbouring_cells_have_the_share_of_a_card() {
    let wide = [-90.0, 90.0];
    let covers = [0.25, 0.4, 0.6, 0.9];
    // Near the card every cell is made for itself, and elsewhere only the corners are.
    let cases = covers
        .iter()
        .flat_map(|cover| [2, 0].map(|doubled| (*cover, doubled)));
    let cases: Vec<(f32, u32)> = cases.collect();
    for detail in [Detail::Coarse, Detail::Fine] {
        // Those that meet the card within reach.
        let steep = directions(detail).iter().filter(|ray| ray.y > 0.3).count();
        for (cover, doubled) in &cases {
            let things = Occluders::new(card(16.5, wide, wide, *cover));
            let doubled = *doubled;
            let place = BlockPlace { doubled, ..PLACE };
            let block = OpenBlock::new(place, &things, None, detail);
            let (most, mean) = off_the_share(&block, detail, 1.0 - cover, steep);
            println!("{detail:?}, cover {cover}: {most:.3} off at the most, {mean:.3} mean");
            assert!(most <= 0.125 + 1e-4, "{detail:?}, {cover}: {most} off");
            assert!(
                mean.abs() < 0.02,
                "{detail:?}, {cover}: {mean} off on average"
            );
        }
    }
}
