//! REQ-RND-070: where layers that follow the camera by a part are drawn.

use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec3};
use vibe_assets::{AssetNames, Assets, Sheet, TileGrid};
use vibe_core::ecs::{Query, With};
use vibe_core::systems::compute_global_transforms;
use vibe_core::{App, CorePlugin, Parent, Transform};
use vibe_renderer::{Camera, PixelArtView, Sprite};

use super::super::{camera_data, extract_from, extract_scene_data, ExtractedSceneData};
use super::*;
use crate::tile_layer::TileLayer;

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_position(Vec3::new(x, y, z))
}

fn flat() -> Camera {
    Camera::orthographic(10.0, 0.1, 100.0)
}

/// A world with a camera at `camera`, and the tiles and the sheet of a layer.
fn world_with(camera: Transform, lens: Camera) -> World {
    let mut world = World::new();
    let camera = world.spawn((camera, lens));
    let mut names = AssetNames::default();
    let mut grids = Assets::<TileGrid>::default();
    let grid = TileGrid::parse("tiles = '''\n0 0\n'''").expect("tiles");
    grids.insert_with_id(names.handle::<TileGrid>("map.vtiles").id(), grid);
    let mut sheets = Assets::<Sheet>::default();
    let sheet = "picture = 'a.png'\n[grid]\ncell = [8, 8]\ncolumns = 1\nrows = 1\n";
    let sheet = Sheet::parse(sheet).expect("a sheet");
    sheets.insert_with_id(names.handle::<Sheet>("tiles.vsheet").id(), sheet);
    world.insert_resource(names);
    world.insert_resource(grids);
    world.insert_resource(sheets);
    world.insert_resource(TheCamera(camera));
    world
}

/// The camera of [`world_with`].
struct TheCamera(Entity);
vibe_core::resource!(TheCamera);

fn sprite() -> Sprite {
    Sprite::default().with_pixels_per_unit(1.0)
}

/// Where the sprite of an entity is drawn.
fn sprite_at(scene: &ExtractedSceneData, entity: Entity) -> Vec3 {
    let mut sprites = scene.sprites.sprites.iter();
    let found = sprites.find(|sprite| sprite.entity == entity);
    Vec3::from(found.expect("the sprite is drawn").row.place.anchor)
}

/// The place and the shift of the tile layer of an entity.
fn layer_at(scene: &ExtractedSceneData, entity: Entity) -> (Vec3, Vec3) {
    let mut layers = scene.sprites.layers.iter();
    let found = layers.find(|layer| layer.entity == entity);
    let layer = found.expect("the layer is drawn");
    (layer.place.w_axis.truncate(), layer.shift)
}

fn read(world: &mut World) -> ExtractedSceneData {
    compute_global_transforms(world);
    extract_scene_data(world, (100, 100))
}

// REQ-RND-070, criterion 1
#[test]
fn req_rnd_070_a_layer_is_moved_by_a_part_of_the_place_of_the_camera() {
    let mut world = world_with(at(10.0, 4.0, 10.0), flat());
    let half = world.spawn((sprite(), at(1.0, 2.0, 0.0), Parallax::new([0.5, 0.25])));
    let screen = world.spawn((sprite(), at(1.0, 2.0, 0.0), Parallax::new([0.0, 0.0])));
    let world_bound = world.spawn((sprite(), at(1.0, 2.0, 0.0), Parallax::new([1.0, 1.0])));
    let faster = world.spawn((sprite(), at(1.0, 2.0, 0.0), Parallax::new([1.5, 1.0])));
    let without = world.spawn((sprite(), at(1.0, 2.0, 0.0)));
    let layer = TileLayer::new("map.vtiles", "tiles.vsheet");
    let tiles = world.spawn((layer, at(-3.0, 1.0, -1.0), Parallax::new([0.5, 0.5])));
    let scene = read(&mut world);
    assert_eq!(sprite_at(&scene, half), Vec3::new(6.0, 5.0, 0.0));
    // Moved as far as the camera: it stays where it is on the screen. The Z of the camera
    // does not count.
    assert_eq!(sprite_at(&scene, screen), Vec3::new(11.0, 6.0, 0.0));
    assert_eq!(sprite_at(&scene, world_bound), Vec3::new(1.0, 2.0, 0.0));
    assert_eq!(sprite_at(&scene, faster), Vec3::new(-4.0, 2.0, 0.0));
    assert_eq!(sprite_at(&scene, without), Vec3::new(1.0, 2.0, 0.0));
    // A tile layer keeps its place, which its blocks are made from, and is shifted apart.
    let (place, shift) = layer_at(&scene, tiles);
    assert_eq!(
        (place, shift),
        (Vec3::new(-3.0, 1.0, -1.0), Vec3::new(5.0, 2.0, 0.0))
    );
    // The transforms do not change.
    let transform = world.get::<Transform>(half).expect("a transform");
    assert_eq!(transform.position, Vec3::new(1.0, 2.0, 0.0));
}

// REQ-RND-070, criterion 2
#[test]
fn req_rnd_070_everything_under_the_entity_follows_down_to_a_layer_of_its_own() {
    let mut world = world_with(at(8.0, -4.0, 10.0), flat());
    let root = world.spawn((at(0.0, 0.0, -1.0), Parallax::new([0.5, 0.5])));
    let child = world.spawn((sprite(), at(1.0, 0.0, 0.0), Parent(root)));
    let inner = world.spawn((at(0.0, 0.0, 0.0), Parent(child), Parallax::new([0.0; 2])));
    let grandchild = world.spawn((sprite(), at(0.0, 1.0, 0.0), Parent(inner)));
    let beside = world.spawn((sprite(), at(0.0, 0.0, 0.0)));
    let scene = read(&mut world);
    assert_eq!(sprite_at(&scene, child), Vec3::new(5.0, -2.0, -1.0));
    // The nearer component counts.
    assert_eq!(sprite_at(&scene, grandchild), Vec3::new(9.0, -3.0, -1.0));
    assert_eq!(sprite_at(&scene, beside), Vec3::ZERO);
}

// REQ-RND-070, criterion 3
#[test]
fn req_rnd_070_the_shift_goes_along_the_right_and_the_up_of_the_camera() {
    // Turned a quarter to the left: its right is +Y, and its up is -X.
    let turned = at(4.0, 6.0, 10.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
    let mut world = world_with(turned, flat());
    let layer = world.spawn((sprite(), at(0.0, 0.0, 0.0), Parallax::new([0.5, 0.0])));
    let drawn = sprite_at(&read(&mut world), layer);
    // Half of 6 to the right of the camera, all of -4 along its up.
    assert!(drawn.abs_diff_eq(Vec3::new(4.0, 3.0, 0.0), 1e-5), "{drawn}");

    // With perspective the same: the move is in the plane of the camera, and a move along its
    // view moves nothing.
    let deep = Camera::perspective(60.0, 0.1, 100.0);
    for distance in [10.0, 30.0] {
        let mut world = world_with(at(4.0, 6.0, distance), deep.clone());
        let layer = world.spawn((sprite(), at(0.0, 0.0, 0.0), Parallax::new([0.5, 0.5])));
        assert_eq!(
            sprite_at(&read(&mut world), layer),
            Vec3::new(2.0, 3.0, 0.0)
        );
    }
}

/// Moves the camera to the right by one unit in each frame, as a game does in `Update`.
fn move_camera(mut cameras: Query<&mut Transform, With<Camera>>) {
    for mut camera in &mut cameras {
        camera.position.x += 1.0;
    }
}

// REQ-RND-070, criterion 4
#[test]
fn req_rnd_070_the_layer_follows_the_camera_of_the_same_frame() {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_system(move_camera);
    let world = app.world_mut();
    world.spawn((at(0.0, 0.0, 10.0), flat()));
    let layer = world.spawn((sprite(), at(0.0, 0.0, 0.0), Parallax::new([0.25, 1.0])));
    for frame in 1..=5 {
        app.update();
        let scene = extract_scene_data(app.world_mut(), (100, 100));
        let camera = scene.camera.position.x;
        assert_eq!(camera, frame as f32, "the camera of this frame");
        assert_eq!(sprite_at(&scene, layer).x, 0.75 * camera, "frame {frame}");
    }
}

// REQ-RND-070, criterion 4
#[test]
fn req_rnd_070_a_camera_on_a_body_is_followed_where_it_is_drawn() {
    use vibe_core::Clock;
    use vibe_physics::prelude::*;

    let mut app = App::new();
    app.add_plugin(CorePlugin);
    let still = PhysicsConfig::default().with_gravity(Vec3::ZERO);
    app.add_plugin(PhysicsPluginWithConfig::new(still));
    let world = app.world_mut();
    let speed = Velocity::linear(Vec3::X * 6.0);
    let body = (
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
        speed,
    );
    let body = world.spawn(body);
    let camera = world.spawn((at(0.0, 0.0, 10.0), flat()));
    world.set_parent(camera, body).expect("a parent");
    let layer = world.spawn((sprite(), at(0.0, 0.0, 0.0), Parallax::new([0.5, 1.0])));
    // Frames of a display with 144 pictures in a second, between the steps of 1/60 s.
    let frame = std::time::Duration::from_nanos(1_000_000_000 / 144);
    let mut between = 0;
    for _ in 0..40 {
        app.world_mut().resource_mut::<Clock>().set_frame(frame);
        app.update();
        let scene = extract_scene_data(app.world_mut(), (100, 100));
        let drawn = scene.camera.position.x;
        let stepped = app
            .world()
            .get::<Transform>(body)
            .expect("a body")
            .position
            .x;
        between += usize::from((drawn - stepped).abs() > 1e-3);
        let shifted = sprite_at(&scene, layer).x;
        assert!(
            (shifted - 0.5 * drawn).abs() < 1e-5,
            "{shifted} for {drawn}"
        );
    }
    assert!(between > 10, "the camera is drawn between two steps");
}

// REQ-RND-070, criterion 6
#[test]
fn req_rnd_070_with_pixel_art_the_shift_is_whole_pixels_of_the_art() {
    const UNIT: f32 = 16.0;
    // Places of the camera in pixels of the art, and where a layer at a half is drawn.
    let looks = [
        (0.0, 0.0),
        (0.3, 0.0),
        (1.0, 1.0),
        (1.5, 1.0),
        (3.0, 2.0),
        (7.6, 4.0),
    ];
    for (x, expected) in looks {
        let camera = at(x / UNIT, 0.0, 10.0);
        let mut world = world_with(camera, flat());
        let camera = world.resource::<TheCamera>().0;
        world.insert(camera, PixelArtView::new(UNIT));
        let layer = world.spawn((sprite(), at(0.0, 0.0, 0.0), Parallax::new([0.5, 0.5])));
        let scene = read(&mut world);
        let followed = scene.camera.followed.expect("the camera of the scene");
        let shift = followed.shift(&scene.camera, [0.5, 0.5]) * UNIT;
        assert_eq!(shift, Vec3::new(expected, 0.0, 0.0), "camera at {x}");
        // Without a part of a pixel, for the sprite as the grid puts it.
        assert_eq!(sprite_at(&scene, layer), shift / UNIT, "camera at {x}");
    }
}

// REQ-RND-070, criterion 9
#[test]
fn req_rnd_070_a_camera_of_the_caller_moves_no_layer() {
    let mut world = world_with(at(10.0, 4.0, 10.0), flat());
    let layer = world.spawn((sprite(), at(1.0, 2.0, 0.0), Parallax::new([0.0, 0.0])));
    compute_global_transforms(&mut world);
    let place = Mat4::from_translation(Vec3::new(10.0, 4.0, 10.0));
    let camera = camera_data(&mut world, place, &flat(), 1.0);
    let scene = extract_from(&mut world, camera);
    assert_eq!(sprite_at(&scene, layer), Vec3::new(1.0, 2.0, 0.0));
}

// REQ-RND-070, criterion 8
#[test]
fn req_rnd_070_a_factor_that_means_nothing_moves_nothing() {
    let mut world = world_with(at(10.0, 4.0, 10.0), flat());
    for factor in [[f32::NAN, 0.5], [0.5, f32::INFINITY]] {
        let layer = world.spawn((sprite(), at(1.0, 2.0, 0.0), Parallax::new(factor)));
        for _ in 0..2 {
            let scene = read(&mut world);
            assert_eq!(
                sprite_at(&scene, layer),
                Vec3::new(1.0, 2.0, 0.0),
                "{factor:?}"
            );
        }
        assert!(world.despawn(layer));
    }
    // A world without the component has nothing for it.
    read(&mut world);
    assert!(world.get_resource::<LayerShifts>().is_none());
}

#[test]
fn req_core_031_an_editor_lens_keeps_the_players_exposure_grid_and_layer_shift() {
    use crate::editor_channel::{FileFrameSender, PlayInEditor};
    use vibe_renderer::CameraExposure;

    let mut world = world_with(at(10., 4., 10.), flat());
    let camera = world.resource::<TheCamera>().0;
    world.insert(camera, CameraExposure::new(8.));
    world.insert(camera, PixelArtView::new(10.));
    let layer = world.spawn((sprite(), at(1., 2., 0.), Parallax::new([0.5, 0.25])));
    let player = read(&mut world);
    let mut channel = PlayInEditor::new(Box::new(FileFrameSender::default()));
    let lens = Camera::perspective(70., 0.4, 55.);
    channel.camera.editor = Some((at(20., 6., 22.).to_matrix(), lens.projection));
    world.insert_resource(channel);
    let editor = read(&mut world);
    assert_eq!(editor.camera.position, Vec3::new(20., 6., 22.));
    assert_eq!((editor.camera.near, editor.camera.far), (0.4, 55.));
    assert_eq!(editor.camera.projection, lens.projection_matrix(1.));
    assert!(editor.camera.art_grid.is_some());
    assert_eq!(editor.exposure, CameraExposure::new(8.).exposure());
    assert_eq!(sprite_at(&editor, layer), sprite_at(&player, layer));
    assert_ne!(sprite_at(&editor, layer), Vec3::new(1., 2., 0.));
    world.remove_resource::<PlayInEditor>();
    assert_eq!(read(&mut world).camera.position, player.camera.position);
}

// REQ-RND-101, criterion 6
#[test]
fn req_rnd_101_the_view_of_the_editor_has_the_film_of_the_scene_and_its_own_field_of_view() {
    use crate::editor_channel::{FileFrameSender, PlayInEditor};
    use vibe_renderer::SceneFilm;

    let mut world = world_with(at(10., 4., 10.), flat());
    let film = SceneFilm {
        grain: 0.2,
        grain_size: 1.5,
        vignette: 0.3,
        ..SceneFilm::default()
    };
    world.insert_resource(film);
    let mut channel = PlayInEditor::new(Box::new(FileFrameSender::default()));
    let lens = Camera::perspective(70., 0.4, 55.);
    channel.camera.editor = Some((at(20., 6., 22.).to_matrix(), lens.projection));
    world.insert_resource(channel);
    let editor = read(&mut world);
    assert_eq!(editor.film, Some(film));
    // The vignette follows from this projection.
    assert_eq!(editor.camera.projection, lens.projection_matrix(1.));
}
