//! REQ-RND-157, criteria 6 and 7: the views that the review of the first tests found
//! missing. Level water is drawn over its own mesh, a reflection probe keeps its picture
//! from frame to frame, and an editor shows what only casts whatever its material is.

use super::*;

/// The picture of a bed with a glowing red pillar, and half a metre above the bed a black
/// plane with level water, as `water` says, or without the plane.
fn bed_under_water(shadows: bool, water: Option<MeshShadow>) -> Option<Shot> {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 5.0, 9.0), Vec3::ZERO);
    scene.exposed(0.0);
    let sun = DirectionalLight::new(sun_light().direction, Vec3::ONE);
    scene.sun(sun.with_intensity(1.0).with_shadows(true));
    let pillar = Vec3::new(0.0, 2.5, -3.0);
    scene.cube(pillar, Vec3::new(1.0, 5.0, 1.0), red_light(8.0));
    let mut config = RenderConfig::default();
    if shadows {
        cast_shadows(&mut config);
    }
    let mut renderer = scene.renderer(&config)?;
    if let Some(shadow) = water {
        let place = Transform {
            position: Vec3::Y * 0.5,
            scale: Vec3::new(32.0, 1.0, 32.0),
            ..Transform::default()
        };
        let mesh = Mesh {
            shadow,
            ..Mesh::plane()
        };
        let mut black = matte(0.001, 0.002, 0.003);
        black.roughness = 0.08;
        let water = LevelWater { ripples: 0.0 };
        renderer.world_mut().spawn((place, mesh, black, water));
    }
    renderer.run(3).expect("frames");
    let name = water.map_or("without".into(), |shadow| format!("{shadow:?}"));
    let name = format!("shadow_only_water_plane_{shadows}_{name}");
    Some(scene.shoot_with(&mut renderer, &name, 1))
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_level_water_on_what_only_casts_is_not_drawn() {
    // Without shadows a plane that only casts changes nothing at all.
    let without = require_gpu!(bed_under_water(false, None));
    let seen = bed_under_water(false, Some(MeshShadow::Casts)).expect("a GPU");
    let only = bed_under_water(false, Some(MeshShadow::Only)).expect("a GPU");
    let (seen, unseen) = (seen.changed_pixels(&without), only.changed_pixels(&without));
    assert!(seen > 5000, "water that is seen changes {seen} pixels");
    assert_eq!(unseen, 0, "of {seen} pixels of water that is seen");
    // With shadows it shades the bed below it.
    let lit = bed_under_water(true, None).expect("a GPU");
    let shaded = bed_under_water(true, Some(MeshShadow::Only)).expect("a GPU");
    let bed = Vec3::new(2.0, 0.0, 2.0);
    let (lit, shaded) = (lit.luma(bed), shaded.luma(bed));
    assert!(
        shaded < 0.8 * lit,
        "the bed {lit}, below the plane {shaded}"
    );
}

/// The ball in its probe with a glowing red cube behind the camera, which is the last
/// entity of the scene, on one renderer that keeps the picture of its probe.
struct KeptProbe {
    scene: TestScene,
    renderer: HeadlessRenderer,
    cube: Entity,
}

impl KeptProbe {
    fn config(shown: bool) -> RenderConfig {
        let mut config = RenderConfig::default();
        cast_shadows(&mut config);
        config.debug.shadow_only_shown = shown;
        config
    }

    fn new() -> Option<Self> {
        let (mut scene, _) = mirror_ball_in_a_probe();
        scene.cube(BEHIND_THE_CAMERA, Vec3::splat(2.0), red_light(3.0));
        let mut renderer = scene.renderer(&Self::config(false))?;
        let world = renderer.world_mut();
        let mut glowing = world.query::<(Entity, &Material)>();
        let mut glowing = glowing.iter(world).filter(|(_, m)| m.emissive.x > 0.5);
        let (cube, _) = glowing.next().expect("the cube");
        Some(Self {
            scene,
            renderer,
            cube,
        })
    }

    /// The picture 48 frames later: a probe is drawn again within 7.
    fn later(&mut self, name: &str) -> Shot {
        self.renderer.run(48).expect("frames");
        let name = format!("shadow_only_kept_probe_{name}");
        self.scene.shoot_with(&mut self.renderer, &name, 1)
    }

    /// The editor's switch, on the renderer that runs.
    fn show_shadow_only(&mut self, shown: bool) {
        let config = self.scene.with_light(&Self::config(shown));
        self.renderer.set_config(config);
    }

    fn switched(&mut self, shadow: MeshShadow, name: &str) -> Shot {
        let world = self.renderer.world_mut();
        world.get_mut::<Mesh>(self.cube).expect("the cube").shadow = shadow;
        self.later(name)
    }
}

// REQ-RND-157, criteria 6 and 7
#[test]
fn req_rnd_157_a_kept_reflection_follows_what_is_seen() {
    let mut kept = require_gpu!(KeptProbe::new());
    let seen = kept.switched(MeshShadow::Casts, "seen");
    // What a probe keeps of a thing that is taken out of the world: the probe is drawn
    // again once, with mirrors that still read its picture of before.
    let mut removed = KeptProbe::new().expect("a GPU");
    removed.later("before_removal");
    removed.renderer.world_mut().despawn(removed.cube);
    let without = removed.later("removed");
    let fresh = {
        let mut fresh = KeptProbe::new().expect("a GPU");
        fresh.renderer.world_mut().despawn(fresh.cube);
        fresh.later("never_there")
    };
    let (seen_red, removed_red) = (red(&seen, &fresh), red(&without, &fresh));
    assert!(seen_red > 5.0, "{seen_red} of the cube in the ball");
    // A cube that stops being seen leaves what a cube that is removed leaves.
    let only = kept.switched(MeshShadow::Only, "only");
    let unseen = red(&only, &fresh);
    let what = format!("{unseen} left, {removed_red} after a removal, {seen_red} seen");
    assert!(unseen <= removed_red + 0.01 * seen_red, "{what}");
    assert!(unseen < 0.5 * seen_red, "{what}");
    let again = red(&kept.switched(MeshShadow::Casts, "again"), &fresh);
    assert!(again > 0.6 * seen_red, "{again} of {seen_red} came back");
    // An editor that shows what only casts has it in the ball, and one that stops has less
    // of it: the probe is drawn again once, as after a removal.
    let only = kept.switched(MeshShadow::Only, "only_again");
    kept.show_shadow_only(true);
    let whole = differs_in(0..HEIGHT);
    let shown = whole(&kept.later("shown"), &only);
    assert!(shown > 0.5, "{shown} of the ball shows it");
    kept.show_shadow_only(false);
    let left = whole(&kept.later("shown_no_more"), &only);
    assert!(left < 0.75 * shown, "{left} of {shown} is left");
}

/// How many pixels of the columns two pictures differ in.
fn changed_in(columns: Range<u32>, a: &Shot, b: &Shot) -> usize {
    let pixels = columns.flat_map(|x| (0..HEIGHT).map(move |y| (x, y)));
    let green = |shot: &Shot, (x, y)| shot.image.get_pixel(x, y).0[1];
    let differs = |at: &(u32, u32)| green(a, *at).abs_diff(green(b, *at)) > 8;
    pixels.filter(differs).count()
}

/// The bed and its pillar in the view of an editor, which shows what only casts, with what
/// `add` puts over the bed.
fn bed_in_an_editor(name: &str, add: impl FnOnce(&mut HeadlessRenderer)) -> Option<Shot> {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 5.0, 9.0), Vec3::ZERO);
    scene.exposed(0.0);
    scene.sun(DirectionalLight::new(sun_light().direction, Vec3::ONE).with_intensity(1.0));
    let pillar = Vec3::new(0.0, 2.5, -3.0);
    scene.cube(pillar, Vec3::new(1.0, 5.0, 1.0), red_light(8.0));
    let mut config = RenderConfig::default();
    config.debug.shadow_only_shown = true;
    let mut renderer = scene.renderer(&config)?;
    add(&mut renderer);
    renderer.run(3).expect("frames");
    let name = format!("shadow_only_editor_water_{name}");
    Some(scene.shoot_with(&mut renderer, &name, 1))
}

/// A model of two black squares that lie flat side by side over the bed. The left one is
/// the first node, lies higher and only casts a shadow; the right one is seen.
fn two_pools() -> String {
    let part = |position: usize| {
        let attributes = json!({"POSITION": position, "NORMAL": 2, "TEXCOORD_0": 3});
        json!({"primitives": [{"attributes": attributes, "indices": 4, "material": 0}]})
    };
    let black = json!({
        "baseColorFactor": [0.001, 0.002, 0.003, 1.0], "metallicFactor": 0, "roughnessFactor": 0.08
    });
    let upper = json!({"mesh": 0, "translation": [0, 0, 0.5], "extras": {"shadow": "only"}});
    let content = json!({
        "scenes": [{"nodes": [0]}],
        "nodes": [{"children": [1, 2]}, upper, {"mesh": 1}],
        "meshes": [part(0), part(1)],
        "materials": [{"pbrMetallicRoughness": black}],
    });
    crate::models::write_gltf("shadow_only_two_pools", content)
}

// REQ-RND-157, criteria 6 and 7
#[test]
fn req_rnd_157_an_editor_shows_no_water_on_what_only_casts() {
    // One plane that only casts: its one colour is not painted over with water.
    let plane = |water: bool| {
        move |renderer: &mut HeadlessRenderer| {
            let place = Transform {
                position: Vec3::Y * 0.5,
                scale: Vec3::new(32.0, 1.0, 32.0),
                ..Transform::default()
            };
            let mesh = Mesh::plane().shadow_only();
            let world = renderer.world_mut();
            let plane = world.spawn((place, mesh, matte(0.001, 0.002, 0.003)));
            if water {
                world.insert(plane, LevelWater { ripples: 0.0 });
            }
        }
    };
    let dry = require_gpu!(bed_in_an_editor("plane_dry", plane(false)));
    let wet = bed_in_an_editor("plane_wet", plane(true)).expect("a GPU");
    let changed = wet.changed_pixels(&dry);
    assert_eq!(changed, 0, "pixels of water on the plane that only casts");

    // Two pieces of one model: the higher one, which only casts, is first. The lower one
    // has its water, at its own height.
    let model = two_pools();
    let pools = |water: bool| {
        let model = model.clone();
        move |renderer: &mut HeadlessRenderer| {
            let place = Transform {
                position: Vec3::Y * 0.5,
                rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                scale: Vec3::new(3.0, 3.0, 1.0),
            };
            let world = renderer.world_mut();
            let pools = world.spawn((place, Mesh::asset(model)));
            if water {
                world.insert(pools, LevelWater { ripples: 0.0 });
            }
        }
    };
    let dry = bed_in_an_editor("pools_dry", pools(false)).expect("a GPU");
    let wet = bed_in_an_editor("pools_wet", pools(true)).expect("a GPU");
    let middle = WIDTH / 2;
    let left = changed_in(0..middle - 4, &wet, &dry);
    let right = changed_in(middle + 4..WIDTH, &wet, &dry);
    assert_eq!(left, 0, "pixels of water on the piece that only casts");
    assert!(
        right > 1000,
        "{right} pixels of water on the piece that is seen"
    );
}

/// A model of two grey squares that lie side by side and only cast a shadow. The right one
/// is of `right`.
fn two_cards(name: &str, right: &serde_json::Value) -> String {
    let part = |position: usize| {
        let attributes = json!({"POSITION": position, "NORMAL": 2, "TEXCOORD_0": 3});
        json!({"primitives": [{"attributes": attributes, "indices": 4, "material": position}]})
    };
    let only = |mesh: usize| json!({"mesh": mesh, "extras": {"shadow": "only"}});
    let content = json!({
        "extensionsUsed": ["KHR_materials_diffuse_transmission"],
        "scenes": [{"nodes": [0, 1]}],
        "nodes": [only(0), only(1)],
        "meshes": [part(0), part(1)],
        "materials": [grey_sheet(), right],
    });
    crate::models::write_gltf(name, content)
}

/// A rough grey sheet with two sides.
fn grey_sheet() -> serde_json::Value {
    let grey = json!({"baseColorFactor": [0.5, 0.5, 0.5, 1.0], "metallicFactor": 0});
    json!({"pbrMetallicRoughness": grey, "doubleSided": true})
}

// REQ-RND-157, criterion 7
#[test]
fn req_rnd_157_an_editor_shows_the_one_colour_on_a_thin_sheet_that_only_casts() {
    // The light that a thin sheet passes is kept where another surface has its emission,
    // which is where the one colour is: the sheet is not a thin one while it is shown so.
    let mut leaf = grey_sheet();
    leaf["extensions"]["KHR_materials_diffuse_transmission"] = json!({
        "diffuseTransmissionFactor": 0.4, "diffuseTransmissionColorFactor": [0.25, 1.0, 0.5]
    });
    let cards = |name: &str, right: &serde_json::Value| {
        let model = two_cards(name, right);
        move |renderer: &mut HeadlessRenderer| {
            let place = Transform {
                position: Vec3::Y * 0.5,
                rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                scale: Vec3::new(3.0, 3.0, 1.0),
            };
            renderer.world_mut().spawn((place, Mesh::asset(model)));
        }
    };
    let plain = cards("shadow_only_cards_plain", &grey_sheet());
    let plain = require_gpu!(bed_in_an_editor("cards_plain", plain));
    let thin = cards("shadow_only_cards_thin", &leaf);
    let thin = bed_in_an_editor("cards_thin", thin).expect("a GPU");
    let changed = thin.changed_pixels(&plain);
    assert_eq!(
        changed, 0,
        "pixels of the thin sheet are not in the one colour"
    );
}

// REQ-RND-157, criterion 7
#[test]
fn req_rnd_157_an_editor_shows_no_coat_on_what_only_casts() {
    let ball = |name: &str, material: Material| {
        let mut scene = floor_under_a_sun(EYE, sun_light().direction, 2.0);
        let ball = scene.doc.spawn("Ball").position(1.0, 2.0, 0.0);
        let mesh = Mesh {
            shadow: MeshShadow::Only,
            ..Mesh::from(MeshSource::Primitive(PrimitiveType::Sphere {
                subdivisions: 32,
            }))
        };
        ball.material(material).component("Mesh", &mesh).build();
        let mut config = RenderConfig::default();
        cast_shadows(&mut config);
        config.clear_coat = ClearCoat::Layer;
        config.debug.shadow_only_shown = true;
        scene.shoot(&format!("shadow_only_editor_{name}"), &config, 2)
    };
    let plain = require_gpu!(ball("ball", red_matte()));
    let mut coated = red_matte();
    coated.clearcoat = 1.0;
    coated.clearcoat_roughness = 0.05;
    let coated = ball("coated_ball", coated).expect("a GPU");
    let changed = coated.changed_pixels(&plain);
    assert_eq!(changed, 0, "pixels of the ball show its coat");
}

// REQ-RND-157, criterion 7
#[test]
fn req_rnd_157_an_editor_shows_one_colour_under_a_normal_map() {
    // Half of the map leans the surface away from where it faces. Under a strong sun the
    // highlight of a surface that is no metal would show the border of the halves.
    let leaning = [36, 128, 190, 255];
    let map = split_texture("shadow_only_normals", [128, 128, 255, 255], leaning);
    let mapped = red_matte().with_normal_texture(map);
    let renderer = with_shadows(|config| config.debug.shadow_only_shown = true);
    // The strong sun is for what only casts. A cube that is seen would be all white under
    // it, so that one has the sun of the other tests.
    let cube = |name: &str, material: &Material, shadow: MeshShadow| {
        let mut view = cube_in_the_picture(name, &renderer);
        let sun = if shadow == MeshShadow::Only {
            100.0
        } else {
            2.0
        };
        view.scene = floor_under_a_sun(EYE, sun_light().direction, sun);
        view.thing = (Vec3::new(1.0, 2.0, 0.0), Vec3::splat(3.0), material.clone());
        view.shoot(Some(shadow))
    };
    let plain = require_gpu!(cube("sun_plain", &red_matte(), MeshShadow::Only));
    let only = cube("sun_mapped", &mapped, MeshShadow::Only).expect("a GPU");
    let changed = only.changed_pixels(&plain);
    assert_eq!(
        changed, 0,
        "pixels of the cube that only casts show its map"
    );
    // A cube that is seen does show it.
    let seen = cube("sun_seen", &red_matte(), MeshShadow::Casts).expect("a GPU");
    let shown = cube("sun_mapped_seen", &mapped, MeshShadow::Casts).expect("a GPU");
    let changed = shown.changed_pixels(&seen);
    assert!(changed > 500, "{changed} pixels of a cube that is seen");
}

// REQ-RND-157, criterion 7
#[test]
fn req_rnd_157_an_editor_shows_one_colour_whatever_the_material_is() {
    let renderer = with_shadows(|config| config.debug.shadow_only_shown = true);
    let shown = |name: &str, material: Material| {
        let mut view = cube_in_the_picture(name, &renderer);
        view.thing.2 = material;
        let only = view.shoot(Some(MeshShadow::Only))?;
        Some(only.color(view.thing.0))
    };
    let matte_red = require_gpu!(shown("editor_matte", red_matte()));
    assert!(matte_red.z > matte_red.x + 0.2, "{matte_red}");
    let others = [
        ("editor_glowing", red_light(400.0)),
        ("editor_mirror", mirror(Vec3::ONE)),
        ("editor_black", matte(0.0, 0.0, 0.0)),
    ];
    for (name, material) in others {
        let colour = shown(name, material).expect("a GPU");
        let apart = (colour - matte_red).abs().max_element();
        assert!(apart < 0.04, "{name}: {colour} for {matte_red}");
    }
    // A card keeps its holes: the left half of each side of this cube is cut away.
    let holes = split_texture("shadow_only_holes", [255, 255, 255, 0], [255; 4]);
    let mut card = red_matte().with_base_color_texture(holes);
    card.alpha_cutoff = Some(0.5);
    let mut view = cube_in_the_picture("editor_holes", &renderer);
    view.thing.2 = card;
    let shot = view.shoot(Some(MeshShadow::Only)).expect("a GPU");
    let front = view.thing.0 + Vec3::Z * 0.5;
    let halves = [-0.25, 0.25].map(|x| shot.color(front + Vec3::X * x));
    let in_the_colour = |colour: &&Vec3| (**colour - matte_red).abs().max_element() < 0.04;
    let coloured = halves.iter().filter(in_the_colour).count();
    assert_eq!(
        coloured, 1,
        "one half is cut away: {halves:?} for {matte_red}"
    );
}
