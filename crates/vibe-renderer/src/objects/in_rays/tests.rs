//! Tests of which objects the rays meet, and where. They need no GPU.

use std::sync::Arc;

use glam::Vec3;
use vibe_core::ecs::World;

use super::*;
use crate::vertex::Vertex;

/// A flat plate, 2 m along x and z.
fn plate() -> Arc<ProxyMesh> {
    let corner = |x: f32, z: f32| Vertex {
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        uv: [0.0; 2],
        tangent: [1.0, 0.0, 0.0, 1.0],
    };
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let vertices = corners.map(|(x, z)| corner(x, z));
    Arc::new(ProxyMesh::new(&vertices, &[0, 1, 2, 0, 2, 3]))
}

fn traced(mesh: &Arc<ProxyMesh>) -> TraceObject {
    TraceObject {
        mesh: Arc::clone(mesh),
        row: 0,
        size: 1.5,
        albedo: Vec3::ONE,
        emissive: Vec3::ZERO,
        cover: 1.0,
    }
}

fn at(x: f32) -> Mat4 {
    Mat4::from_translation(Vec3::X * x)
}

/// One plate at the origin, and its mesh and entity.
fn one() -> (RayObjects, Arc<ProxyMesh>, Entity) {
    let (mesh, owner) = (plate(), World::new().spawn(()));
    let mut rays = RayObjects::default();
    put(&mut rays, &mesh, (owner, at(0.0), false));
    assert!(rays.changed());
    rays.begin_frame();
    (rays, mesh, owner)
}

/// Makes the table again with the plate in it.
fn put(rays: &mut RayObjects, mesh: &Arc<ProxyMesh>, state: (Entity, Mat4, bool)) {
    let (owner, transform, moving) = state;
    let state = RowState {
        owner,
        part: 0,
        transform,
        moving,
        through: Vec3::ZERO,
    };
    rays.replace(vec![traced(mesh)], |_| Some(state));
}

fn places(rays: &RayObjects) -> Vec<Mat4> {
    rays.placed().map(|(_, place)| place).collect()
}

/// A table with these parts: the entity, the number of the part and the colour.
fn table(rays: &mut RayObjects, parts: &[(Entity, u32, f32, f32)]) -> bool {
    let mesh = plate();
    let object = |(row, part): (usize, &(Entity, u32, f32, f32))| TraceObject {
        row: row as u32,
        albedo: Vec3::splat(part.2),
        ..traced(&mesh)
    };
    let objects = parts.iter().enumerate().map(object).collect();
    rays.replace(objects, |row| {
        let (owner, part, _, through) = parts[row as usize];
        Some(RowState {
            owner,
            part,
            transform: at(0.0),
            moving: false,
            through: Vec3::splat(through),
        })
    })
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_light_is_compared_by_entity_and_part() {
    let mut world = World::new();
    let [a, b] = [(); 2].map(|()| world.spawn(()));
    let mut rays = RayObjects::default();
    let first = [
        (a, 0, 0.5, 0.0),
        (a, 1, 0.2, 0.1),
        (b, 0, 0.5, 0.0),
        (b, 1, 0.8, 0.1),
    ];
    assert!(!table(&mut rays, &first), "nothing was there");
    // Another order is no other light.
    let turned = [first[2], first[3], first[0], first[1]];
    assert!(!table(&mut rays, &turned));
    // The same colours by row, but the two entities have changed their rows.
    let traded = [
        (a, 0, 0.5, 0.0),
        (a, 1, 0.8, 0.1),
        (b, 0, 0.5, 0.0),
        (b, 1, 0.2, 0.1),
    ];
    assert!(table(&mut rays, &traded));
    // Only the light that passes.
    let mut passes = traded;
    passes[3].3 = 0.4;
    assert!(table(&mut rays, &passes));
    // Without a part, the others are still compared with their own.
    assert!(!table(&mut rays, &[passes[1], passes[2], passes[3]]));
}

#[test]
fn a_small_move_leaves_the_rays_as_they_are() {
    let (mut rays, ..) = one();
    rays.moved(0, &at(0.019));
    rays.settled(0, at(0.019));
    assert!(!rays.changed());
    assert_eq!(places(&rays), [at(0.0)]);
}

#[test]
fn an_object_that_goes_away_leaves_the_rays_until_it_has_settled() {
    let (mut rays, ..) = one();
    rays.moved(0, &at(0.021));
    assert!(rays.changed() && places(&rays).is_empty());
    rays.begin_frame();
    rays.moved(0, &at(0.0));
    assert!(!rays.changed() && places(&rays).is_empty());
    rays.settled(0, at(0.021));
    assert!(rays.changed());
    assert_eq!(places(&rays), [at(0.021)]);
}

#[test]
fn small_moves_add_up() {
    let (mut rays, ..) = one();
    for x in [0.004, 0.008, 0.012, 0.016] {
        rays.moved(0, &at(x));
        rays.settled(0, at(x));
        assert!(!rays.changed(), "{x}");
    }
    rays.moved(0, &at(0.0204));
    assert!(rays.changed() && places(&rays).is_empty());
    rays.settled(0, at(0.0204));
    assert_eq!(places(&rays), [at(0.0204)]);
}

/// The farthest corner is 1.414 m from the middle: 0.8° moves it by 19.7 mm, 0.82° by 20.2.
#[test]
fn a_turn_counts_by_the_farthest_corner() {
    for (degrees, leaves) in [(0.8_f32, false), (0.82, true)] {
        let (mut rays, ..) = one();
        rays.moved(0, &Mat4::from_rotation_y(degrees.to_radians()));
        assert_eq!(rays.changed(), leaves, "{degrees}°");
    }
}

#[test]
fn a_new_table_keeps_the_place_in_the_rays() {
    let (mut rays, mesh, owner) = one();
    rays.moved(0, &at(0.012));
    put(&mut rays, &mesh, (owner, at(0.012), true));
    assert!(!rays.changed());
    assert_eq!(places(&rays), [at(0.0)]);
    // The next small move is measured from there, not from the place in the last table.
    put(&mut rays, &mesh, (owner, at(0.024), true));
    assert!(rays.changed() && places(&rays).is_empty());
}

#[test]
fn an_equal_object_in_the_same_place_is_no_change() {
    let (mut rays, mesh, _) = one();
    let mut world = World::new();
    world.spawn(());
    let other = world.spawn(());
    put(&mut rays, &mesh, (other, at(0.0), false));
    assert!(!rays.changed());
    put(&mut rays, &mesh, (other, at(3.0), false));
    assert!(rays.changed());
}

/// The mesh of a crate is there only after the crate has begun to settle. It is part of the
/// scene of the rays at once, and does not come into it a second time when it rests.
#[test]
fn a_mesh_that_arrives_while_its_object_settles_is_met_at_once() {
    let (mesh, owner) = (plate(), World::new().spawn(()));
    let mut rays = RayObjects::default();
    put(&mut rays, &mesh, (owner, at(0.0), true));
    assert_eq!(places(&rays), [at(0.0)]);
    rays.begin_frame();
    rays.moved(0, &at(0.005));
    rays.settled(0, at(0.005));
    assert!(!rays.changed());
}

#[test]
fn a_new_table_does_not_bring_back_an_object_that_moves() {
    let (mut rays, mesh, owner) = one();
    rays.moved(0, &at(1.0));
    put(&mut rays, &mesh, (owner, at(1.1), true));
    assert!(places(&rays).is_empty());
}

#[test]
fn an_object_that_moves_stays_out_when_it_gets_another_mesh() {
    let (mut rays, _, owner) = one();
    rays.moved(0, &at(1.0));
    rays.begin_frame();
    put(&mut rays, &plate(), (owner, at(1.1), true));
    assert!(!rays.changed() && places(&rays).is_empty());
    rays.settled(0, at(1.1));
    assert_eq!(places(&rays), [at(1.1)]);
}

/// Only the openness of the sky knows how much of a card its mask draws. The probes would measure
/// all their light anew for nothing.
#[test]
fn another_mask_is_a_change_of_the_cover_and_not_of_the_rays() {
    let (mut rays, mesh, owner) = one();
    let mut put = |cover: f32, x: f32| {
        let object = TraceObject {
            cover,
            ..traced(&mesh)
        };
        let state = RowState {
            owner,
            part: 0,
            transform: at(x),
            moving: false,
            through: Vec3::ZERO,
        };
        rays.begin_frame();
        rays.replace(vec![object], |_| Some(state));
        (rays.changed(), rays.covers_changed())
    };
    assert_eq!(put(1.0, 0.0), (false, false), "the same");
    assert_eq!(put(0.0, 0.0), (false, true), "another mask");
    assert_eq!(put(0.0, 0.0), (false, false), "the same mask again");
    assert!(put(0.0, 3.0).0, "another place");
    rays.begin_frame();
    assert!(!rays.changed() && !rays.covers_changed());
}

/// Two cards at the same place, of which one is drawn. The colour that the sun sends back is that of
/// the drawn one, so the colour and the cover of a card are looked at together
/// (REQ-RND-156, criterion 8).
#[test]
fn two_cards_that_swap_their_masks_are_a_change_of_the_cover() {
    let (mut rays, mesh, owner) = one();
    let other = {
        let mut world = World::new();
        world.spawn(());
        world.spawn(())
    };
    let card = |row: u32, albedo: Vec3, cover: f32| TraceObject {
        row,
        albedo,
        cover,
        ..traced(&mesh)
    };
    let mut put = |cards: [TraceObject; 2]| {
        rays.begin_frame();
        rays.replace(cards.into(), |row| {
            Some(RowState {
                owner: if row == 0 { owner } else { other },
                part: 0,
                transform: at(0.0),
                moving: false,
                through: Vec3::ZERO,
            })
        });
        (rays.changed(), rays.covers_changed())
    };
    let (white, red) = (Vec3::ONE, Vec3::X);
    put([card(0, white, 1.0), card(1, red, 0.0)]);
    let swapped = || [card(0, white, 0.0), card(1, red, 1.0)];
    assert_eq!(put(swapped()), (false, true), "the red one is drawn now");
    assert_eq!(put(swapped()), (false, false), "nothing new");
    let turned = [card(0, red, 1.0), card(1, white, 0.0)];
    assert_eq!(put(turned), (false, false), "the same in another order");
}
