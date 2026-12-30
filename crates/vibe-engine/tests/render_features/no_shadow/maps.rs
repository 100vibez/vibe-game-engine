//! REQ-RND-157, criteria 1 and 4. What casts no shadow still takes the shadow of another, and
//! which shadow maps are drawn again when it comes, goes or changes what it says.

use vibe_engine::ecs::Entity;

use super::*;

/// The point of a table at the height `height` that is in the middle of the shadow of a thing
/// at `place`.
fn shadow_on_a_table(light: Light, place: Vec3, height: f32) -> Vec3 {
    let from = match light {
        Light::Sun => place - sun_light().direction,
        Light::Lamp => LAMP,
    };
    from + (place - from) * ((from.y - height) / (from.y - place.y))
}

/// The colour of a red table that casts no shadow, one metre above the floor, in the middle
/// of the shadow of the cube. `cube` says whether the cube is there.
fn table_under_a_cube(light: Light, cube: bool) -> Option<Vec3> {
    let mut scene = lit_floor(light);
    let table = scene.doc.spawn("Table").position(0.0, 1.0, 0.0);
    let table = table.scale(4.0, 1.0, 4.0).material(matte(0.8, 0.1, 0.1));
    table
        .component("Mesh", &Mesh::plane().without_shadow())
        .build();
    if cube {
        scene.cube(CUBE, Vec3::ONE, matte(0.5, 0.5, 0.5));
    }
    let name = format!("no_shadow_table_{light:?}_{cube}");
    let shot = scene.shoot(&name, &config(), 2)?;
    Some(shot.color(shadow_on_a_table(light, CUBE, 1.0)))
}

// REQ-RND-157, criteria 1 and 5
#[test]
fn req_rnd_157_what_casts_no_shadow_is_seen_and_takes_the_shadow_of_another() {
    for light in [Light::Sun, Light::Lamp] {
        let lit = require_gpu!(table_under_a_cube(light, false));
        let shaded = require_gpu!(table_under_a_cube(light, true));
        let what = format!("{light:?}: lit {lit}, under the cube {shaded}");
        // The table is in the picture: the floor under it is white, and has no more red
        // than green.
        assert!(lit.x > lit.y + 0.2 && shaded.x > shaded.y + 0.2, "{what}");
        assert!(luma(shaded) < 0.8 * luma(lit), "{what}");
    }
}

/// A floor under a sun and a lamp that cast shadows, with nothing above it, at rest.
struct Yard {
    renderer: HeadlessRenderer,
}

impl Yard {
    fn new() -> Option<Self> {
        let mut scene = lit_floor(Light::Lamp);
        scene.sun(DirectionalLight::new(-Vec3::Y, Vec3::ONE).with_shadows(true));
        Self::of(&scene)
    }

    /// The renderer of a scene, at rest.
    fn of(scene: &TestScene) -> Option<Self> {
        let mut renderer = scene.renderer(&config())?;
        renderer.run(4).expect("the first frames");
        let mut yard = Self { renderer };
        assert_eq!(yard.frame(), (0, 0), "at rest");
        Some(yard)
    }

    /// Draws a frame. Returns how many maps of lamps were drawn again in it, and how many
    /// draw calls the maps of the sun took.
    fn frame(&mut self) -> (u64, u64) {
        self.renderer.run(1).expect("a frame");
        let counts = self.renderer.frame_counts();
        let sun = counts.sun_maps.iter().map(|map| map.draw_calls).sum();
        (counts.lamp_maps.iter().sum(), sun)
    }

    /// A frame in which a map of the lamp and a map of the sun are drawn again, and one
    /// after it in which none is.
    fn draws_again_once(&mut self, when: &str) {
        let (lamp, sun) = self.frame();
        assert!(lamp > 0 && sun > 0, "{when}: lamp {lamp}, sun {sun}");
        assert_eq!(self.frame(), (0, 0), "after {when}");
    }

    /// A frame in which no map is drawn again.
    fn keeps_its_maps(&mut self, when: &str) {
        assert_eq!(self.frame(), (0, 0), "{when}");
    }

    /// Puts a sheet over the floor, a metre above it.
    fn sheet(&mut self, mesh: Mesh) -> Entity {
        self.sheet_of(mesh, matte(0.2, 0.3, 0.5))
    }

    fn sheet_of(&mut self, mesh: Mesh, material: Material) -> Entity {
        let place = Transform::from_xyz(0.0, 1.0, 0.0).with_scale(Vec3::new(3.0, 1.0, 3.0));
        self.renderer.world_mut().spawn((place, mesh, material))
    }

    /// Draws frames until no map is drawn again in two of them, as when the pictures of a
    /// material are read. Returns whether a map of the lamp and one of the sun were drawn.
    fn comes_to_rest(&mut self) -> (bool, bool) {
        let (mut lamp, mut sun, mut still) = (false, false, 0);
        for _ in 0..60 {
            let drawn = self.frame();
            lamp |= drawn.0 > 0;
            sun |= drawn.1 > 0;
            still = if drawn == (0, 0) { still + 1 } else { 0 };
            if still == 2 {
                return (lamp, sun);
            }
        }
        panic!("the maps are drawn again in every frame");
    }

    fn set(&mut self, sheet: Entity, mesh: Mesh) {
        self.renderer.world_mut().insert(sheet, mesh);
    }

    fn remove(&mut self, sheet: Entity) {
        self.renderer.world_mut().despawn(sheet);
    }
}

// REQ-RND-157, criterion 4
#[test]
fn req_rnd_157_what_casts_no_shadow_comes_and_goes_without_a_shadow_map_drawn_again() {
    let mut yard = require_gpu!(Yard::new());
    let free = yard.sheet(Mesh::plane().without_shadow());
    yard.keeps_its_maps("what casts none appears");
    yard.keeps_its_maps("it is there");
    yard.remove(free);
    yard.keeps_its_maps("what casts none goes");
    // The same sheet with its shadow: the lamp and the sun draw it in, and out again.
    let casting = yard.sheet(Mesh::plane());
    yard.draws_again_once("a caster appears");
    yard.remove(casting);
    yard.draws_again_once("a caster goes");
}

// REQ-RND-157, criterion 4
#[test]
fn req_rnd_157_shadow_maps_are_drawn_again_once_when_casting_stops_or_begins() {
    let mut yard = require_gpu!(Yard::new());
    let sheet = yard.sheet(Mesh::plane());
    yard.draws_again_once("a caster appears");
    yard.set(sheet, Mesh::plane().without_shadow());
    yard.draws_again_once("it stops casting");
    yard.set(sheet, Mesh::plane());
    yard.draws_again_once("it casts again");
    // What only casts and stops casting is nothing that a map shows, and the other way.
    yard.set(sheet, Mesh::plane().shadow_only());
    yard.keeps_its_maps("it only casts");
    yard.set(sheet, Mesh::plane().without_shadow());
    yard.draws_again_once("what only cast stops casting");
    yard.set(sheet, Mesh::plane().shadow_only());
    yard.draws_again_once("it only casts again");
}

// REQ-RND-157, criterion 4
#[test]
fn req_rnd_157_no_shadow_map_is_drawn_again_when_only_being_seen_changes() {
    let mut yard = require_gpu!(Yard::new());
    let sheet = yard.sheet(Mesh::plane());
    yard.draws_again_once("a caster appears");
    yard.set(sheet, Mesh::plane().shadow_only());
    yard.keeps_its_maps("it is seen no more, and casts as before");
    yard.keeps_its_maps("it only casts");
    yard.set(sheet, Mesh::plane());
    yard.keeps_its_maps("it is seen again, and casts as before");
}

// REQ-RND-157, criterion 4
#[test]
fn req_rnd_157_what_casts_no_shadow_still_places_the_maps_of_the_sun() {
    // A camera that is 30 m from everything: the maps of the sun reach out to what is there.
    let mut scene = TestScene::new(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 0.0, -30.0));
    scene.sun(DirectionalLight::new(-Vec3::Y, Vec3::ONE).with_shadows(true));
    let ground = scene.doc.spawn_plane().position(0.0, 0.0, -40.0);
    ground
        .scale(20.0, 1.0, 20.0)
        .material(matte(0.5, 0.5, 0.5))
        .build();
    scene.cube(Vec3::new(0.0, 1.0, -40.0), Vec3::ONE, matte(0.5, 0.5, 0.5));
    let mut far = require_gpu!(Yard::of(&scene));
    // A thing that casts no shadow, 3 m in front of the camera, takes the shadows of others:
    // the maps come in to it, and the cube far away is drawn into them again.
    let place = Transform::from_xyz(0.0, 0.0, -3.0);
    let near = (place, Mesh::plane().without_shadow(), matte(0.5, 0.5, 0.5));
    let near = far.renderer.world_mut().spawn(near);
    let (_, sun) = far.frame();
    assert!(sun > 0, "the maps are placed anew");
    far.keeps_its_maps("after it appeared");
    far.remove(near);
    let (_, sun) = far.frame();
    assert!(sun > 0, "the maps reach out again");
    far.keeps_its_maps("after it went");
}

// REQ-RND-157, criterion 4
#[test]
fn req_rnd_157_a_cutout_that_only_stops_being_seen_has_no_shadow_map_drawn_again() {
    let mut yard = require_gpu!(Yard::new());
    // A card with holes, and a picture of the light that it sends out: what only casts does
    // not send out its own light, and its holes are where they were.
    let holes = split_texture("no_shadow_cutout", [255, 255, 255, 0], [255; 4]);
    let glow = split_texture("no_shadow_cutout_glow", [255, 0, 0, 255], [0, 0, 255, 255]);
    let card = matte(0.2, 0.3, 0.5).with_base_color_texture(holes);
    let mut card = card.with_emissive_texture(glow);
    card.alpha_cutoff = Some(0.5);
    let sheet = yard.sheet_of(Mesh::plane(), card.clone());
    assert_eq!(yard.comes_to_rest(), (true, true), "a cutout appears");
    yard.set(sheet, Mesh::plane().shadow_only());
    yard.keeps_its_maps("the cutout is seen no more");
    yard.keeps_its_maps("the cutout only casts");
    yard.set(sheet, Mesh::plane());
    yard.keeps_its_maps("the cutout is seen again");
    yard.keeps_its_maps("the cutout is seen");
    // Another cutoff can put the holes elsewhere: the maps are drawn again.
    card.alpha_cutoff = Some(0.9);
    yard.renderer.world_mut().insert(sheet, card);
    assert_eq!(yard.comes_to_rest(), (true, true), "another cutoff");
}
