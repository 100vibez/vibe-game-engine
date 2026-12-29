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
    removed.later("removed_longer");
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
