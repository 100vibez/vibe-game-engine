//! An entity that names an asset gets its handle (REQ-ASSET-003).

use vibe_engine::ecs::{DetectChanges, Entity, Query, Ref, ResMut, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::Skybox;
use vibe_engine::{component, resource};

fn app() -> App {
    Game::new().into_app()
}

fn textured(base_color: &str, normal: Option<&str>) -> Material {
    Material {
        base_color_texture: Some(base_color.to_owned()),
        normal_texture: normal.map(str::to_owned),
        ..Default::default()
    }
}

fn sky(picture: Option<&str>) -> Skybox {
    Skybox {
        picture: picture.map(str::to_owned),
        ..Default::default()
    }
}

fn get<T: Component + Copy>(app: &App, entity: Entity) -> Option<T> {
    app.world().get::<T>(entity).copied()
}

/// Criterion 1.
#[test]
fn req_asset_003_a_mesh_that_names_a_model_gets_its_handle() {
    let mut app = app();
    let entity = app.world_mut().spawn(Mesh::asset("models/hero.glb"));

    app.update();

    let handles = get::<MeshAssets>(&app, entity).expect("a handle component");
    let names = app.world().resource::<AssetNames>();
    assert_eq!(names.find("models/hero.glb"), Some(handles.model()));
    let name = names.name_of(handles.model().id()).expect("a name");
    assert_eq!(name.as_str(), "models/hero.glb");
}

/// Criterion 2.
#[test]
fn req_asset_003_textures_and_a_sky_picture_get_handles() {
    let mut app = app();
    let world = app.world_mut();
    let wood = world.spawn(textured("textures/wood.png", Some("textures/wood_n.png")));
    let day = world.spawn(sky(Some("sky/day.hdr")));

    app.update();

    let handles = get::<MaterialAssets>(&app, wood).expect("a handle component");
    let names = app.world().resource::<AssetNames>();
    assert_eq!(handles.base_color(), names.find("textures/wood.png"));
    assert_eq!(handles.normal(), names.find("textures/wood_n.png"));
    assert!(handles.base_color().is_some() && handles.normal().is_some());
    assert_ne!(handles.base_color(), handles.normal());
    assert_eq!(handles.metallic_roughness(), None);
    assert_eq!(handles.emissive(), None);
    assert_eq!(handles.ao(), None);
    let picture = get::<SkyboxAssets>(&app, day).expect("a handle component");
    assert_eq!(names.find("sky/day.hdr"), Some(picture.picture()));
}

/// Criterion 3, with the spellings of REQ-ASSET-002.
#[test]
fn req_asset_003_one_asset_is_one_handle() {
    let mut app = app();
    let world = app.world_mut();
    let first = world.spawn(Mesh::asset("models/hero.glb"));
    let second = world.spawn(Mesh::asset("./models//hero.glb"));
    let other = world.spawn(Mesh::asset("models/tree.glb"));

    app.update();

    let model = |entity| get::<MeshAssets>(&app, entity).map(|handles| handles.model());
    assert!(model(first).is_some());
    assert_eq!(model(first), model(second));
    assert_ne!(model(first), model(other));
}

/// Criterion 4.
#[test]
fn req_asset_003_a_changed_name_gives_the_new_handle() {
    let mut app = app();
    let entity = app.world_mut().spawn(Mesh::asset("models/hero.glb"));
    app.update();
    let before = get::<MeshAssets>(&app, entity).expect("a handle component");

    *app.world_mut().get_mut::<Mesh>(entity).expect("a mesh") = Mesh::asset("models/tree.glb");
    app.update();

    let after = get::<MeshAssets>(&app, entity).expect("a handle component");
    assert_ne!(before, after);
    let names = app.world().resource::<AssetNames>();
    assert_eq!(names.find("models/tree.glb"), Some(after.model()));
}

/// Criterion 5.
#[test]
fn req_asset_003_a_removed_component_takes_its_handles() {
    let mut app = app();
    let world = app.world_mut();
    let model = world.spawn(Mesh::asset("models/hero.glb"));
    let wood = world.spawn(textured("textures/wood.png", None));
    let day = world.spawn(sky(Some("sky/day.hdr")));
    app.update();

    let world = app.world_mut();
    world.remove::<Mesh>(model);
    world.remove::<Material>(wood);
    world.remove::<Skybox>(day);
    app.update();

    assert_eq!(get::<MeshAssets>(&app, model), None);
    assert_eq!(get::<MaterialAssets>(&app, wood), None);
    assert_eq!(get::<SkyboxAssets>(&app, day), None);
}

/// Criterion 6, and the same for a material and a sky that name nothing.
#[test]
fn req_asset_003_no_name_no_handle_component() {
    let mut app = app();
    let world = app.world_mut();
    let cube = world.spawn((Mesh::cube(), Material::default()));
    let plain_sky = world.spawn(sky(None));
    let model = world.spawn(Mesh::asset("models/hero.glb"));
    app.update();
    assert!(get::<MeshAssets>(&app, model).is_some());

    *app.world_mut().get_mut::<Mesh>(model).expect("a mesh") = Mesh::cube();
    app.update();

    assert_eq!(get::<MeshAssets>(&app, cube), None);
    assert_eq!(get::<MaterialAssets>(&app, cube), None);
    assert_eq!(get::<SkyboxAssets>(&app, plain_sky), None);
    assert_eq!(get::<MeshAssets>(&app, model), None);
}

/// Criterion 7: the file of this test does not exist.
#[test]
fn req_asset_003_a_missing_file_gets_a_handle() {
    let mut app = app();
    let entity = app
        .world_mut()
        .spawn(Mesh::asset("no/such/folder/model.glb"));

    app.update();

    assert!(get::<MeshAssets>(&app, entity).is_some());
}

/// What a system in the phase `Collect` saw.
#[derive(Default)]
struct Seen(Vec<bool>);
resource!(Seen);

#[derive(Clone, Copy)]
struct Watched;
component!(Watched);

/// Criterion 8.
#[test]
fn req_asset_003_collect_sees_the_handle_in_the_same_frame() {
    fn spawn_once(world: &mut World) {
        if world.query::<&Watched>().iter(world).next().is_none() {
            world.spawn((Watched, Mesh::asset("models/hero.glb")));
        }
    }
    fn look(mut seen: ResMut<Seen>, watched: Query<(&Watched, Option<&MeshAssets>)>) {
        seen.0
            .extend(watched.iter().map(|(_, handles)| handles.is_some()));
    }
    let mut app = app();
    app.insert_resource(Seen::default());
    app.add_system_in(Phase::Update, spawn_once);
    app.add_system_in(Phase::Collect, look);

    app.update();

    assert_eq!(app.world().resource::<Seen>().0, [true]);
}

/// The frames in which a handle component counted as changed.
#[derive(Default)]
struct Writes(u32);
resource!(Writes);

/// Criterion 9.
#[test]
fn req_asset_003_nothing_is_written_when_nothing_changed() {
    fn count(mut writes: ResMut<Writes>, handles: Query<Ref<MeshAssets>>) {
        writes.0 += handles
            .iter()
            .filter(|handles| handles.is_changed())
            .count() as u32;
    }
    let mut app = app();
    app.insert_resource(Writes::default());
    app.add_system_in(Phase::Collect, count);
    let entity = app.world_mut().spawn(Mesh::asset("models/hero.glb"));

    for _ in 0..3 {
        app.update();
    }
    assert_eq!(app.world().resource::<Writes>().0, 1);

    // The same model in another spelling is a change of the mesh, not of the handle.
    *app.world_mut().get_mut::<Mesh>(entity).expect("a mesh") = Mesh::asset("./models/hero.glb");
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(app.world().resource::<Writes>().0, 1);
}

/// A despawned entity leaves nothing to do, and the next frame runs.
#[test]
fn req_asset_003_a_despawned_entity_is_no_error() {
    let mut app = app();
    let entity = app.world_mut().spawn(Mesh::asset("models/hero.glb"));
    app.update();

    app.world_mut().despawn(entity);
    app.update();

    assert_eq!(app.world().get::<MeshAssets>(entity).copied(), None);
}
