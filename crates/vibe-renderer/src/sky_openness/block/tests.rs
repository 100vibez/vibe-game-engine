use super::*;
use crate::sky_openness::Occluder;

mod masks;

/// A box, seen from outside.
fn a_box(from: Vec3, to: Vec3, cover: f32) -> Vec<Occluder> {
    let corner = |bits: u32| {
        let side = |bit: u32, a: f32, b: f32| if bits & bit == 0 { a } else { b };
        let (x, y) = (side(1, from.x, to.x), side(2, from.y, to.y));
        Vec3::new(x, y, side(4, from.z, to.z))
    };
    let sides = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let halves = sides
        .iter()
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]]);
    halves
        .map(|corners| Occluder {
            corners: corners.map(corner),
            cover,
        })
        .collect()
}

fn ground() -> Vec<Occluder> {
    a_box(
        Vec3::new(-500.0, -4.0, -500.0),
        Vec3::new(500.0, 0.0, 500.0),
        1.0,
    )
}

/// How open the sky is at a cell of a metre.
fn open_at(middle: Vec3, occluders: &Occluders) -> Around {
    Looks::new(occluders, None, Detail::Coarse)
        .of_cell(middle, 1.0)
        .open
}

/// The part of the sky's light that a matt surface at a place gets, as the shader reads it.
fn light_on(open: Around, normal: Vec3) -> f32 {
    (open.part + 2.0 * open.towards.dot(normal)).clamp(0.0, 1.0)
}

/// The same from many rays, without the detour over four numbers.
fn counted(place: Vec3, normal: Vec3, occluders: &Occluders) -> f32 {
    let rays = 20_000;
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    let light = (0..rays).map(|index| {
        let up = 1.0 - (2 * index + 1) as f32 / rays as f32;
        let flat = (1.0 - up * up).sqrt();
        let (sine, cosine) = (index as f32 * golden).sin_cos();
        let ray = Vec3::new(cosine * flat, up, sine * flat);
        let cosine = ray.dot(normal).max(0.0);
        cosine * occluders.follow(place, ray, REACH).open
    });
    light.sum::<f32>() * 4.0 / rays as f32
}

// REQ-RND-156, criterion 1
#[test]
fn req_rnd_156_a_place_sees_as_much_of_the_sky_as_many_rays_find() {
    let v = Vec3::new;
    let cut = [
        a_box(v(-9.0, 0.0, -300.0), v(-3.3, 8.0, 300.0), 1.0),
        a_box(v(3.3, 0.0, -300.0), v(9.0, 8.0, 300.0), 1.0),
    ];
    let roof = a_box(v(-20.0, 4.0, -20.0), v(20.0, 5.0, 20.0), 1.0);
    // A bridge over the road, open to both sides.
    let span = a_box(v(-40.0, 5.0, -3.0), v(40.0, 6.0, 3.0), 1.0);
    let scenes = [
        ("open ground", vec![]),
        ("a wall", a_box(v(1.0, 0.0, -50.0), v(2.0, 30.0, 50.0), 1.0)),
        ("a cut", cut.concat()),
        ("a wide roof", roof),
        ("a span", span),
    ];
    let sides = [-1.0, 0.0, 1.0];
    let normals = sides.map(|x| sides.map(|y| sides.map(|z| v(x, y, z))));
    let normals = normals.as_flattened().as_flattened();
    let normals: Vec<Vec3> = normals.iter().filter_map(|n| n.try_normalize()).collect();
    for (name, things) in scenes {
        let occluders = Occluders::new([ground(), things].concat());
        for place in [v(0.0, 0.5, 0.0), v(-2.0, 1.5, 0.3), v(0.5, 3.0, 1.0)] {
            let open = open_at(place, &occluders);
            let off = |normal: &Vec3| {
                let should = counted(place, *normal, &occluders);
                (light_on(open, *normal) - should).abs()
            };
            let off: Vec<f32> = normals.iter().map(off).collect();
            let most = off.iter().copied().fold(0.0, f32::max);
            let mean = off.iter().sum::<f32>() / off.len() as f32;
            // Four numbers cannot say more of a sky that is open on two sides or in a slit.
            // On open ground, where most of a landscape is, they are right.
            let (limit, limit_of_mean) = if name == "open ground" {
                (0.02, 0.01)
            } else {
                (0.14, 0.045)
            };
            let is_near = most < limit && mean < limit_of_mean;
            assert!(
                is_near,
                "{name} at {place}: {most} at the most, {mean} on average"
            );
        }
    }
}

// REQ-RND-156, criterion 1
#[test]
fn req_rnd_156_a_closed_room_sees_nothing_and_a_cell_in_a_wall_sees_the_free_side() {
    let v = Vec3::new;
    let walls = [
        a_box(v(-3.0, 0.0, -3.0), v(-2.5, 3.0, 3.0), 1.0),
        a_box(v(2.5, 0.0, -3.0), v(3.0, 3.0, 3.0), 1.0),
        a_box(v(-3.0, 0.0, -3.0), v(3.0, 3.0, -2.5), 1.0),
        a_box(v(-3.0, 0.0, 2.5), v(3.0, 3.0, 3.0), 1.0),
        a_box(v(-3.0, 3.0, -3.0), v(3.0, 3.5, 3.0), 1.0),
    ];
    let room = Occluders::new([ground(), walls.concat()].concat());
    assert_eq!(open_at(v(0.0, 1.5, 0.0), &room), Around::default());
    let ground = Occluders::new(ground());
    let below = open_at(v(0.5, -0.4, 0.5), &ground);
    assert!((light_on(below, Vec3::Y) - 1.0).abs() < 0.03, "{below:?}");
    // Far below there is no free place.
    assert_eq!(open_at(v(0.5, -3.0, 0.5), &ground), Around::default());
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_a_card_of_leaves_holds_back_its_cover() {
    let v = Vec3::new;
    let card = |y: f32, cover| a_box(v(-90.0, y, -90.0), v(90.0, y, 90.0), cover);
    for (covers, through) in [
        (vec![0.4], 0.6),
        (vec![0.4, 0.5], 0.3),
        (vec![0.4, 1.0], 0.0),
    ] {
        // Only the lower face of each, as a card is one face and not a box.
        let cards = (0..).zip(&covers);
        let cards = cards.flat_map(|(n, cover)| card(3.0 + n as f32, *cover)[4..6].to_vec());
        let crown = Occluders::new(cards);
        // Beside the seam of the two halves of a card, where a ray would meet both.
        let open = crown.follow(v(1.0, 0.0, 0.0), Vec3::Y, REACH).open;
        assert!((open - through).abs() < 1e-6, "{covers:?}: {open}");
    }
    let clear = open_at(Vec3::ZERO, &Occluders::default());
    assert!((clear.part - 1.0).abs() < 1e-6 && clear.towards.length() < 0.01);
}

// REQ-RND-156, criterion 8
#[test]
fn req_rnd_156_a_block_is_the_same_however_often_it_is_made() {
    let wall = a_box(Vec3::new(5.0, 0.0, 2.0), Vec3::new(6.0, 7.0, 13.0), 1.0);
    let occluders = Occluders::new([ground(), wall].concat());
    let place = BlockPlace {
        number: IVec3::ZERO,
        doubled: 2,
    };
    let block = OpenBlock::new(place, &occluders, Some(Vec3::Y), Detail::Coarse);
    assert_eq!(block.up.len(), 2 * 4096);
    let fine = OpenBlock::new(place, &occluders, Some(Vec3::Y), Detail::Fine);
    assert_eq!(fine.up.len(), 4 * 4096);
    assert_eq!(block.cells.len(), 4096);
    assert_eq!((place.cell_size(), place.size()), (1.0, 16.0));
    assert_eq!(
        block,
        OpenBlock::new(place, &occluders, Some(Vec3::Y), Detail::Coarse)
    );
    // Along x, then y, then z.
    assert_eq!(place.middle(UVec3::new(3, 0, 1)), Vec3::new(3.5, 0.5, 1.5));
    let at = |x: usize, y: usize, z: usize| block.cells[x + 16 * (y + 16 * z)];
    let [beside, away] = [at(4, 0, 7), at(15, 0, 15)];
    assert!(
        beside[3] < away[3] && beside[0] < -30,
        "{beside:?} {away:?}"
    );
}

// REQ-RND-156, criterion 10
#[test]
fn req_rnd_156_a_place_in_the_shade_gets_the_sun_back_from_a_wall_that_it_lights() {
    let v = Vec3::new;
    // The sun stands over the side of +x and lights the wall at -x. The ground is in the shade.
    let to_sun = v(1.0, 0.5, 0.0).normalize();
    let walls = [
        a_box(v(-4.0, 0.0, -200.0), v(-3.0, 8.0, 200.0), 1.0),
        a_box(v(3.0, 0.0, -200.0), v(4.0, 4.0, 200.0), 1.0),
    ];
    let occluders = Occluders::new([ground(), walls.concat()].concat());
    let looks = Looks::new(&occluders, Some(to_sun), Detail::Coarse);
    let seen = looks.of_cell(v(0.0, 0.5, 0.0), 1.0);
    // The same with many rays, for a floor and for each wall.
    let rays = 20_000;
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    for normal in [Vec3::Y, Vec3::X, Vec3::NEG_X] {
        let light = (0..rays).map(|index| {
            let up = 1.0 - (2 * index + 1) as f32 / rays as f32;
            let flat = (1.0 - up * up).sqrt();
            let (sine, cosine) = (index as f32 * golden).sin_cos();
            let ray = v(cosine * flat, up, sine * flat);
            let way = occluders.follow(v(0.0, 0.5, 0.0), ray, REACH);
            let lit = |wall: Wall| looks.lit(v(0.0, 0.5, 0.0) + ray * wall.distance, &wall);
            way.wall.map_or(0.0, |wall| lit(wall).x) * ray.dot(normal).max(0.0)
        });
        let should = light.sum::<f32>() * 4.0 / rays as f32;
        let is = (seen.lit.part + 2.0 * seen.lit.towards.dot(normal)).max(0.0);
        println!("{normal}: {is:.3}, counted {should:.3}");
        assert!(
            (is - should).abs() < 0.05,
            "{normal}: {is}, counted {should}"
        );
    }
    // Without a sun, and in a closed room, there is none.
    assert_eq!(
        Looks::new(&occluders, None, Detail::Coarse)
            .of_cell(v(0.0, 0.5, 0.0), 1.0)
            .lit,
        Around::default()
    );
}

// REQ-RND-156, criterion 2
#[test]
fn req_rnd_156_the_bits_of_a_place_tell_a_narrow_strip_of_sky_from_the_walls_beside_it() {
    let v = Vec3::new;
    let walls = [
        a_box(v(-3.0, 0.0, -200.0), v(-2.0, 12.0, 200.0), 1.0),
        a_box(v(2.0, 0.0, -200.0), v(3.0, 12.0, 200.0), 1.0),
    ];
    let occluders = Occluders::new([ground(), walls.concat()].concat());
    for detail in [Detail::Coarse, Detail::Fine] {
        let looks = Looks::new(&occluders, None, detail);
        let seen = looks.of_cell(v(0.0, 0.5, 0.0), 1.0);
        for (number, ray) in looks.rays.iter().take(detail.up()).enumerate() {
            // The top of a wall is 11.5 m above the place and 2 m beside it.
            let is_open = ray.y * 2.0 > ray.x.abs() * 11.5;
            assert_eq!(seen.up >> number & 1 == 1, is_open, "{ray}");
        }
        let open = seen.up.count_ones() as usize;
        assert!((4..detail.up() / 2).contains(&open), "{:b}", seen.up);
    }
}
