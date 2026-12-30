//! What is kept from frame to frame of a mesh that stands at many places (REQ-RND-158): a map
//! of the sun or a reflection probe that was drawn before a change shows what a new one
//! would.
//!
//! The scenes are drawn offscreen with meshes that are made here. Without a GPU adapter the
//! tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod gpu_driver;

mod places_scene;

use image::RgbaImage;
use places_scene::{all, config, frame, in_one_tile, model, picture, scene, COARSE, FINE, MODEL};
use vibe_engine::assets::Model;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Mat4, Quat, Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{
    Material, Mesh, MeshLevelSettings, MeshLevels, MeshShadow, Place, Places, PlacesDrawn,
    ReflectionProbe, RenderConfig,
};

/// How large each of the things is.
const SCALE: f32 = 0.6;

/// Three places in a row on the floor, 6 m before the origin. The first and the last are
/// always the same, so the tile is as large whatever the middle one is.
fn row(middle: f32) -> Vec<Place> {
    let place = |x: f32| Place {
        position: Vec3::new(x, 0.0, -6.0),
        rotation: Quat::IDENTITY,
        scale: SCALE,
    };
    [1.5, middle, 8.5].map(place).to_vec()
}

/// A scene with a floor under [`row`] and a camera that looks down on it.
fn stage(model: &Model, config: &RenderConfig) -> Option<HeadlessRenderer> {
    let mut renderer = scene(model.clone(), config)?;
    let floor = Transform::from_position(Vec3::new(5.0, -SCALE - 0.1, -6.0));
    let floor = floor.with_scale(Vec3::new(30.0, 0.2, 30.0));
    let world = renderer.world_mut();
    world.spawn((floor, Mesh::cube(), Material::default()));
    renderer.move_camera(Vec3::new(5.0, 5.0, 0.0), Quat::from_rotation_x(-0.695));
    Some(renderer)
}

fn balls(renderer: &mut HeadlessRenderer, places: Places) -> Entity {
    let world = renderer.world_mut();
    world.spawn((Transform::default(), Mesh::asset(MODEL), places))
}

/// What a change does to a scene whose maps are kept, and to one that begins with it.
struct Changed {
    /// The picture before the change.
    before: RgbaImage,
    /// The frame of the change.
    counts: FrameCounts,
    /// The picture after it.
    kept: RgbaImage,
    /// The picture of a scene that never was otherwise.
    fresh: RgbaImage,
}

/// Draws a scene until its maps are kept, changes it, and draws another that is changed
/// before its first frame. Each is drawn `frames` frames after the change.
fn change(
    (model, config): (&Model, &RenderConfig),
    make: impl Fn(&mut HeadlessRenderer) -> Entity,
    change: impl Fn(&mut HeadlessRenderer, Entity),
    frames: u32,
) -> Option<Changed> {
    let mut renderer = stage(model, config)?;
    let entity = make(&mut renderer);
    renderer.run(frames).expect("frames");
    let before = picture(&mut renderer);
    let still = frame(&mut renderer);
    let drawn = |counts: &FrameCounts| counts.sun_maps.iter().any(|map| map.draw_calls > 0);
    assert!(!drawn(&still), "a map is drawn again: {still:?}");
    change(&mut renderer, entity);
    let counts = frame(&mut renderer);
    renderer.run(frames).expect("frames");
    let kept = picture(&mut renderer);
    let mut renderer = stage(model, config)?;
    let entity = make(&mut renderer);
    change(&mut renderer, entity);
    renderer.run(frames + 1).expect("frames");
    let fresh = picture(&mut renderer);
    Some(Changed {
        before,
        counts,
        kept,
        fresh,
    })
}

/// How many pixels of two pictures are not alike.
fn unlike(a: &RgbaImage, b: &RgbaImage) -> usize {
    let pairs = a.pixels().zip(b.pixels());
    let unlike = pairs.filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8));
    unlike.count()
}

impl Changed {
    /// The change shows, the maps of the sun were drawn again in its frame, and nothing of
    /// what was before is left.
    fn assert_nothing_is_left(&self) {
        let maps = &self.counts.sun_maps;
        assert!(unlike(&self.before, &self.fresh) > 30, "nothing changed");
        assert!(maps.iter().any(|map| map.draw_calls > 0), "{maps:?}");
        assert_eq!(unlike(&self.kept, &self.fresh), 0);
    }
}

// REQ-RND-158, criterion 7
#[test]
fn req_rnd_158_a_place_that_is_another_one_leaves_no_shadow_behind() {
    let model = model(&[FINE], &[]);
    let make = |renderer: &mut HeadlessRenderer| balls(renderer, in_one_tile(row(4.0)));
    let other = |renderer: &mut HeadlessRenderer, entity| {
        renderer.world_mut().insert(entity, in_one_tile(row(6.0)));
    };
    let Some(changed) = change((&model, &all()), make, other, 1) else {
        return;
    };
    changed.assert_nothing_is_left();
}

// REQ-RND-158, criteria 3 and 7
#[test]
fn req_rnd_158_places_that_end_nearer_leave_no_shadow_behind() {
    let model = model(&[FINE], &[]);
    let make = |renderer: &mut HeadlessRenderer| {
        balls(renderer, in_one_tile(row(4.0)).thinned(50.0, 60.0))
    };
    // The same list, and none of it is drawn from where the camera and the maps are.
    let nearer = |renderer: &mut HeadlessRenderer, entity| {
        let places = in_one_tile(row(4.0)).thinned(0.5, 1.0);
        renderer.world_mut().insert(entity, places);
    };
    let Some(changed) = change((&model, &all()), make, nearer, 1) else {
        return;
    };
    changed.assert_nothing_is_left();
}

// REQ-RND-158, criterion 7
#[test]
fn req_rnd_158_a_material_that_is_cut_away_leaves_no_shadow_behind() {
    let model = model(&[FINE], &[]);
    let cut_at = |cutoff: f32| Material {
        base_color: Vec4::new(0.3, 0.6, 0.2, 0.5),
        ..Material::default().with_alpha_cutoff(cutoff)
    };
    let make = |renderer: &mut HeadlessRenderer| {
        let places = in_one_tile(row(4.0));
        let boxes = (Transform::default(), Mesh::cube(), cut_at(0.4), places);
        renderer.world_mut().spawn(boxes)
    };
    // The alpha of the colour is below the cutoff now: all of each box is a hole.
    let cut = |renderer: &mut HeadlessRenderer, entity| {
        renderer.world_mut().insert(entity, cut_at(0.6));
    };
    let Some(changed) = change((&model, &all()), make, cut, 1) else {
        return;
    };
    changed.assert_nothing_is_left();
}

// REQ-RND-158, criteria 4 and 7
#[test]
fn req_rnd_158_other_settings_of_the_levels_leave_no_shadow_behind() {
    // The coarse level stands 3 m beside the fine one, so that it shows which is drawn.
    let mut two = model(&[FINE, COARSE], &[0.5]);
    let aside = Mat4::from_translation(Vec3::new(0.0, 0.0, -3.0) / SCALE);
    two.nodes[1].transform = aside.to_cols_array_2d();
    let make = |renderer: &mut HeadlessRenderer| balls(renderer, in_one_tile(row(4.0)));
    // The coarse level is chosen at every size.
    let coarse = |renderer: &mut HeadlessRenderer, _| {
        let levels = MeshLevels::BySize(MeshLevelSettings {
            nearer: 1000.0,
            change_seconds: 0.0,
        });
        renderer.set_config(config(PlacesDrawn::default(), levels));
    };
    let Some(changed) = change((&two, &all()), make, coarse, 1) else {
        return;
    };
    changed.assert_nothing_is_left();
}

/// A mirror with the camera before it, and a probe where the camera is. The row is behind
/// the camera, so that only the picture of the probe can show it.
fn mirror_and_probe(renderer: &mut HeadlessRenderer) {
    let mirror = Material {
        base_color: Vec4::ONE,
        metallic: 1.0,
        roughness: 0.0,
        ..Default::default()
    };
    let eye = Vec3::new(5.0, 1.0, -4.0);
    renderer.move_camera(eye, Quat::from_rotation_y(std::f32::consts::PI));
    let wall = Transform::from_position(Vec3::new(5.0, 1.0, -1.0));
    let wall = wall.with_scale(Vec3::new(12.0, 6.0, 0.2));
    let world = renderer.world_mut();
    world.spawn((wall, Mesh::cube(), mirror));
    world.spawn((Transform::from_position(eye), ReflectionProbe::default()));
}

/// An entity with the model at each of the places.
fn singles(renderer: &mut HeadlessRenderer, places: &[Place]) -> Vec<Entity> {
    let world = renderer.world_mut();
    let single = |place: &Place| {
        let transform = Transform {
            position: place.position,
            rotation: place.rotation,
            scale: Vec3::splat(place.scale),
        };
        world.spawn((transform, Mesh::asset(MODEL)))
    };
    places.iter().map(single).collect()
}

// REQ-RND-158, criterion 7
#[test]
fn req_rnd_158_a_place_that_is_another_one_leaves_in_a_reflection_probe_what_an_entity_does() {
    let model = model(&[FINE], &[]);
    let make = |renderer: &mut HeadlessRenderer| {
        mirror_and_probe(renderer);
        balls(renderer, in_one_tile(row(4.0)))
    };
    let other = |renderer: &mut HeadlessRenderer, entity| {
        renderer.world_mut().insert(entity, in_one_tile(row(6.0)));
    };
    let Some(places) = change((&model, &all()), make, other, 90) else {
        return;
    };
    // The same with an entity at each place: the one in the middle goes and another comes.
    let make = |renderer: &mut HeadlessRenderer| {
        mirror_and_probe(renderer);
        singles(renderer, &row(4.0))[1]
    };
    let other = |renderer: &mut HeadlessRenderer, entity| {
        renderer.world_mut().despawn(entity);
        singles(renderer, &row(6.0)[1..2]);
    };
    let entities = change((&model, &all()), make, other, 90).expect("a GPU");
    // A probe that is drawn again has its own first picture in what its things mirror, so
    // the scene that begins with the change is not the measure here.
    assert!(unlike(&places.before, &places.kept) > 30, "nothing changed");
    assert_eq!(unlike(&places.kept, &entities.kept), 0);
}

/// A cube behind the camera of [`mirror_and_probe`], which only the picture of the probe shows.
fn cube_at(x: f32) -> Transform {
    Transform::from_position(Vec3::new(x, 1.0, -6.0))
}

fn coloured(color: Vec3) -> Material {
    Material {
        base_color: color.extend(1.0),
        ..Material::default()
    }
}

fn own_place() -> Places {
    in_one_tile(vec![Place::at(Vec3::ZERO)])
}

// REQ-RND-158, criterion 5
#[test]
fn req_rnd_158_a_moving_mesh_that_gets_its_first_places_comes_to_rest_with_them() {
    let model = model(&[FINE], &[]);
    let make = |renderer: &mut HeadlessRenderer| {
        mirror_and_probe(renderer);
        let cube = (cube_at(3.0), Mesh::cube(), coloured(Vec3::X));
        renderer.world_mut().spawn(cube)
    };
    // It moves in two frames, and in the second it gets the list. Nothing moves after that.
    let to = |renderer: &mut HeadlessRenderer, entity, x| {
        let world = renderer.world_mut();
        *world.get_mut::<Transform>(entity).expect("the cube") = cube_at(x);
    };
    let gets_places = |renderer: &mut HeadlessRenderer, entity| {
        to(renderer, entity, 4.0);
        renderer.run(1).expect("a frame");
        to(renderer, entity, 5.0);
        renderer.world_mut().insert(entity, own_place());
    };
    let Some(first) = change((&model, &all()), make, gets_places, 90) else {
        return;
    };
    // The control: the cube goes, and a new one with the same list stands there.
    let is_replaced = |renderer: &mut HeadlessRenderer, entity| {
        to(renderer, entity, 4.0);
        renderer.run(1).expect("a frame");
        let world = renderer.world_mut();
        world.despawn(entity);
        let cube = (cube_at(5.0), Mesh::cube(), coloured(Vec3::X), own_place());
        world.spawn(cube);
    };
    let new = change((&model, &all()), make, is_replaced, 90).expect("a GPU");
    let moved = unlike(&new.before, &new.kept);
    let apart = unlike(&first.kept, &new.kept);
    println!("the move changes {moved} pixels, the first list {apart}");
    assert!(moved > 30, "the probe shows the cube: {moved}");
    assert_eq!(apart, 0);
}

// REQ-RND-158, criteria 1 and 7
#[test]
fn req_rnd_158_another_colour_at_places_is_seen_in_a_probe_and_draws_no_map_of_the_sun() {
    let model = model(&[FINE], &[]);
    let of = |as_place: bool| {
        let make = move |renderer: &mut HeadlessRenderer| {
            mirror_and_probe(renderer);
            let cube = (cube_at(5.0), Mesh::cube(), coloured(Vec3::X));
            let world = renderer.world_mut();
            let entity = world.spawn(cube);
            if as_place {
                world.insert(entity, own_place());
            }
            entity
        };
        let green = |renderer: &mut HeadlessRenderer, entity| {
            renderer.world_mut().insert(entity, coloured(Vec3::Y));
        };
        change((&model, &all()), make, green, 90)
    };
    let Some(entity) = of(false) else {
        return;
    };
    let place = of(true).expect("a GPU");
    for (name, seen) in [("entity", &entity), ("place", &place)] {
        let maps = &seen.counts.sun_maps;
        let drawn = maps.iter().any(|map| map.draw_calls > 0);
        let changed = unlike(&seen.before, &seen.kept);
        println!("{name}: {changed} pixels change, a map of the sun is drawn: {drawn}");
        assert!(!drawn, "{name}: a colour makes no shadow: {maps:?}");
    }
    assert!(
        unlike(&entity.before, &entity.kept) > 30,
        "the probe shows it"
    );
    assert_eq!(unlike(&place.kept, &entity.kept), 0);
}

// REQ-RND-158, criteria 1 and 7, with REQ-RND-157
#[test]
fn req_rnd_158_a_map_of_the_sun_is_drawn_again_for_places_when_it_is_for_an_entity() {
    let model = model(&[FINE], &[]);
    let of = |as_place: bool, shadow: MeshShadow| {
        let at = Vec3::new(4.0, 0.0, -6.0);
        let make = move |renderer: &mut HeadlessRenderer| {
            if as_place {
                return balls(renderer, in_one_tile(vec![Place::at(at)]));
            }
            let world = renderer.world_mut();
            world.spawn((Transform::from_position(at), Mesh::asset(MODEL)))
        };
        let other = move |renderer: &mut HeadlessRenderer, entity| {
            let mesh = Mesh {
                shadow,
                ..Mesh::asset(MODEL)
            };
            renderer.world_mut().insert(entity, mesh);
        };
        change((&model, &all()), make, other, 1)
    };
    // What is hidden and still casts its shadow changes no map. What casts none does.
    for (shadow, redraws) in [(MeshShadow::Only, false), (MeshShadow::None, true)] {
        let Some(entity) = of(false, shadow) else {
            return;
        };
        let place = of(true, shadow).expect("a GPU");
        for (name, seen) in [("entity", &entity), ("place", &place)] {
            let maps = &seen.counts.sun_maps;
            let drawn = maps.iter().any(|map| map.draw_calls > 0);
            assert_eq!(drawn, redraws, "{name}, {shadow:?}: {maps:?}");
            assert!(unlike(&seen.before, &seen.kept) > 30, "{name}, {shadow:?}");
        }
        assert_eq!(unlike(&place.kept, &entity.kept), 0, "{shadow:?}");
    }
}
