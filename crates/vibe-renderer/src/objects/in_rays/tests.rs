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
        transform,
        moving,
    };
    rays.replace(vec![traced(mesh)], |_| Some(state));
}

fn places(rays: &RayObjects) -> Vec<Mat4> {
    rays.placed().map(|(_, place)| place).collect()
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
            transform: at(x),
            moving: false,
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
