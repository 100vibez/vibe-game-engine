use super::*;
use crate::sky_openness::Occluder;

fn roof(x: f32) -> Arc<Occluders> {
    let at = |a: f32, b: f32| Vec3::new(x + a, 6.0, b);
    let halves = [
        [at(-9.0, -9.0), at(9.0, -9.0), at(9.0, 9.0)],
        [at(-9.0, -9.0), at(9.0, 9.0), at(-9.0, 9.0)],
    ];
    let halves = halves.map(|corners| Occluder {
        corners,
        cover: 1.0,
    });
    Arc::new(Occluders::new(halves))
}

/// Waits until all is made. Returns the blocks in the order in which they came.
fn made(keeper: &mut Keeper) -> Vec<OpenBlock> {
    let mut all = keeper.update();
    while !keeper.rests() {
        let (scene, block) = keeper.makers.wait().expect("a maker");
        all.extend(keeper.accept(scene, block));
    }
    all
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_wide_blocks_come_first_and_a_change_makes_only_what_it_can_shade() {
    let mut keeper = Keeper::new(&[2, 4], Detail::Coarse);
    keeper.follow(Vec3::Y);
    // Without a scene nothing is known, and nothing is made.
    assert!(keeper.update().is_empty() && !keeper.rests());
    keeper.take_scene(roof(0.0), &[]);
    let all = made(&mut keeper);
    assert_eq!(all.len(), 64);
    let last_wide = all.iter().rposition(|block| block.place.doubled == 4);
    // The makers end in another order than they begin, by a few blocks.
    assert!(last_wide.is_some_and(|last| last < 40), "{last_wide:?}");
    assert!(all.iter().all(|block| keeper.is_ready(block.place)));

    // Something 200 m to the side changes nothing within 32 m of the camera.
    let far = [Vec3::new(195.0, 0.0, -5.0), Vec3::new(205.0, 5.0, 5.0)];
    keeper.take_scene(roof(0.0), &[far]);
    let again = made(&mut keeper);
    assert!(!again.is_empty() && again.iter().all(|block| block.place.doubled == 4));

    // A block that is made again is shown as it was until then.
    let near = [Vec3::splat(-9.0), Vec3::splat(9.0)];
    keeper.take_scene(roof(3.0), &[near]);
    assert!(!keeper.rests() && all.iter().all(|block| keeper.is_ready(block.place)));
    assert_eq!(made(&mut keeper).len(), 64);
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_a_picture_waits_for_the_widest_cells_after_a_cut_and_not_on_a_drive() {
    let mut keeper = Keeper::new(&[2, 4], Detail::Coarse);
    keeper.follow(Vec3::Y);
    keeper.take_scene(roof(0.0), &[]);
    assert!(keeper.must_wait(), "nothing is there at the start");
    let is_whole = |keeper: &Keeper| {
        let mut blocks = keeper.windows[0].blocks();
        blocks.all(|block| keeper.is_ready(block))
    };
    for eye in [Vec3::Y, Vec3::X * 1000.0, Vec3::X * 1070.0, Vec3::Y * 90.0] {
        keeper.follow(eye);
        assert!(!is_whole(&keeper) && keeper.must_wait(), "a cut to {eye}");
        keeper.wait();
        assert!(is_whole(&keeper) && !keeper.must_wait());
    }
    // 72 km/h and up a hill, with threads that are 2 s late.
    let mut eye = keeper.eye;
    let mut late = std::collections::VecDeque::new();
    for frame in 0..1800 {
        eye += Vec3::new(20.0, 2.0, 5.0) / 60.0;
        keeper.follow(eye);
        assert!(!keeper.must_wait(), "in frame {frame}");
        late.push_back(keeper.windows[0].blocks().collect::<Vec<_>>());
        if late.len() < 120 {
            continue;
        }
        let done = late.pop_front().unwrap_or_default();
        keeper
            .known
            .iter_mut()
            .filter(|(block, _)| done.contains(block))
            .for_each(|(_, known)| known.made_for = Some(1));
    }
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_a_fast_drive_does_not_wait_and_no_place_is_without_cells() {
    let mut keeper = Keeper::new(&[2, 4], Detail::Coarse);
    // The worst case: threads that make nothing at all.
    keeper.makers = Makers::with_threads(0);
    // A roof over the whole drive, 600 m wide and above all cells.
    let at = |x: f32, z: f32| Vec3::new(x, 80.0, z);
    let halves = [
        [at(-900.0, -300.0), at(1900.0, -300.0), at(1900.0, 300.0)],
        [at(-900.0, -300.0), at(1900.0, 300.0), at(-900.0, 300.0)],
    ];
    let halves = halves.map(|corners| Occluder {
        corners,
        cover: 1.0,
    });
    let mut eye = Vec3::Y;
    keeper.follow(eye);
    keeper.take_scene(Arc::new(Occluders::new(halves)), &[]);
    let mut shown: HashMap<BlockPlace, OpenBlock> = HashMap::new();
    shown.extend(keeper.wait().into_iter().map(|block| (block.place, block)));
    // Along the drive all is the same, so the cells of the start stay right, but for a ray or two
    // that pass the end of their reach.
    let row = |block: BlockPlace| block.number.with_x(0);
    let first: HashMap<_, _> = shown
        .values()
        .filter(|block| block.place.doubled == 4)
        .map(|block| (row(block.place), block.cells.clone()))
        .collect();
    let furthest = |a: &[[i8; 4]], b: &[[i8; 4]]| {
        let both = a.iter().zip(b);
        both.map(|(a, b)| a[3].abs_diff(b[3])).max()
    };
    // 1 km at 80 m/s.
    for frame in 0..750 {
        eye.x += 80.0 / 60.0;
        keeper.follow(eye);
        assert!(!keeper.must_wait(), "in frame {frame}");
        shown.extend(
            keeper
                .update()
                .into_iter()
                .map(|block| (block.place, block)),
        );
        for block in keeper.windows[0].blocks() {
            assert!(keeper.is_shown(block), "{block:?} in frame {frame}");
            let off = furthest(&shown[&block].cells, &first[&row(block)]);
            assert!(off <= Some(4), "{off:?} of 127 in frame {frame}");
        }
    }
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_the_finest_detail_waits_on_a_fast_drive_and_only_near_the_camera() {
    let mut keeper = Keeper::new(&[2, 4], Detail::Fine);
    keeper.makers = Makers::with_threads(0);
    let mut eye = Vec3::new(0.0, 1.0, 1.0);
    keeper.follow(eye);
    keeper.take_scene(roof(0.0), &[]);
    keeper.wait();
    let mut waits = 0;
    for frame in 0..200 {
        eye.x += 80.0 / 60.0;
        keeper.follow(eye);
        let new = if keeper.must_wait() {
            waits += 1;
            keeper.wait()
        } else {
            keeper.update()
        };
        assert!(!keeper.must_wait(), "in frame {frame}");
        assert!(keeper.windows[0].blocks().all(|b| keeper.is_shown(b)));
        assert!(new.iter().all(|block| block.place.doubled == 4));
    }
    // 267 m, over four borders of blocks of 64 m.
    assert!((3..=5).contains(&waits), "{waits} waits");
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_another_camera_of_the_same_car_and_a_long_frame_are_no_cuts() {
    let mut keeper = Keeper::new(&[1, 2, 4], Detail::Coarse);
    let chase = Vec3::new(3.0, 3.0, 8.0);
    keeper.follow(chase);
    keeper.take_scene(roof(0.0), &[]);
    keeper.wait();
    // Behind the car, on its bonnet and in its cabin, in turns.
    for eye in [Vec3::Y, Vec3::new(3.0, 1.0, -2.0), chase, Vec3::Y, chase] {
        keeper.follow(eye);
        assert!(!keeper.must_wait(), "the camera at {eye}");
        keeper.update();
    }
    // A cut to a car with 300 km/h, whose next frames are as long as the clock allows.
    let mut eye = Vec3::X * 500.0;
    keeper.follow(eye);
    assert!(keeper.must_wait());
    keeper.wait();
    eye.x += 83.3 * 0.25;
    keeper.follow(eye);
    assert!(!keeper.must_wait(), "a long frame is taken for a cut");
    // Another cut right after the first is one.
    keeper.wait();
    keeper.follow(eye + Vec3::X * 300.0);
    assert!(keeper.must_wait());
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_a_cut_shows_no_block_of_the_scene_before() {
    for (doubled, detail) in [
        (&[2, 4][..], Detail::Coarse),
        (&[0, 1, 2, 4][..], Detail::Coarse),
    ] {
        let mut keeper = Keeper::new(doubled, detail);
        keeper.follow(Vec3::Y);
        keeper.take_scene(Arc::new(Occluders::default()), &[]);
        let open = made(&mut keeper);
        // The threads are late from now on.
        keeper.makers = Makers::with_threads(0);

        // 20 m to the side, and a roof comes there in the same frame.
        let eye = Vec3::new(20.0, 1.0, 0.0);
        let changed = [Vec3::new(11.0, 6.0, -9.0), Vec3::new(29.0, 6.0, 9.0)];
        keeper.follow(eye);
        keeper.take_scene(roof(20.0), &[changed]);
        assert!(keeper.must_wait(), "the scene is another one");
        let new = keeper.wait();
        let place = BlockPlace {
            number: glam::IVec3::X,
            doubled: 2,
        };
        let fresh = OpenBlock::new(place, &roof(20.0), None, detail);
        let shown = new.iter().find(|block| block.place == place);
        assert_eq!(shown.map(|block| &block.cells), Some(&fresh.cells));
        // What was not made for this scene is not shown, also where its cells are narrower.
        let is_old = |block: &BlockPlace| {
            let [from, to] = block.depends_on(None);
            let is_near = changed[0].cmple(to).all() && changed[1].cmpge(from).all();
            is_near && keeper.is_ready(*block) && new.iter().all(|new| new.place != *block)
        };
        let old = keeper.known.keys().filter(|block| is_old(block)).count();
        assert_eq!(old, 0, "blocks of the scene before are shown");
        // A thread that ends late with the scene before does not bring one back.
        let late = open
            .into_iter()
            .filter(|block| keeper.known.contains_key(&block.place));
        let late: Vec<_> = late.collect();
        let taken = late.into_iter().filter_map(|block| keeper.accept(1, block));
        assert_eq!(
            taken.count(),
            0,
            "late blocks of the scene before are taken"
        );
    }
}

/// One of the eight corners of a box.
fn corner([low, high]: [Vec3; 2], bits: usize) -> Vec3 {
    let side = |axis: usize| [low[axis], high[axis]][bits >> axis & 1];
    Vec3::new(side(0), side(1), side(2))
}

/// The sides of boxes.
fn boxes(all: &[[Vec3; 2]]) -> Arc<Occluders> {
    let sides = all.iter().flat_map(|one| {
        let sides = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        let halves = sides
            .into_iter()
            .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]]);
        halves.map(move |corners| Occluder {
            corners: corners.map(|bits| corner(*one, bits)),
            cover: 1.0,
        })
    });
    Arc::new(Occluders::new(sides))
}

// REQ-RND-156, criterion 8
#[test]
fn req_rnd_156_what_shades_a_wall_that_a_block_sees_makes_the_block_again() {
    let wall = [Vec3::new(13.0, 95.0, -4.0), Vec3::new(14.0, 105.0, 5.0)];
    // 139 m above the block, on the way of the sun to the wall.
    let shade = [Vec3::new(-48.0, 155.0, -6.0), Vec3::new(-36.0, 156.0, 6.0)];
    let to_sun = Vec3::new(-1.0, 1.0, 0.0).normalize();
    let mut keeper = Keeper::new(&[2], Detail::Coarse);
    keeper.take_sun(Some(to_sun));
    keeper.follow(Vec3::splat(8.0));
    keeper.take_scene(boxes(&[wall]), &[]);
    let place = BlockPlace {
        number: glam::IVec3::ZERO,
        doubled: 2,
    };
    let of_place = |all: Vec<OpenBlock>| all.into_iter().rfind(|block| block.place == place);
    let before = of_place(made(&mut keeper)).expect("the block");

    let both = boxes(&[wall, shade]);
    let fresh = OpenBlock::new(place, &both, Some(to_sun), Detail::Coarse);
    assert_ne!(before.lit, fresh.lit, "the shade changes nothing");
    keeper.take_scene(both, &[shade]);
    let after = of_place(made(&mut keeper)).unwrap_or(before);
    let wrong = after.lit.iter().zip(&fresh.lit).filter(|(a, b)| a != b);
    assert_eq!(wrong.count(), 0, "cells with the light of before");
}

#[test]
fn a_block_that_the_camera_has_left_is_not_taken() {
    let mut keeper = Keeper::new(&[2], Detail::Coarse);
    keeper.follow(Vec3::ZERO);
    keeper.take_scene(roof(0.0), &[]);
    let first = made(&mut keeper).remove(0);
    keeper.follow(Vec3::X * 1000.0);
    assert!(!keeper.is_ready(first.place));
    assert_eq!(keeper.accept(9, first), None);
}
