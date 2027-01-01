//! How many objects the lists look at, by the levels of detail that their views have.

use std::cell::RefCell;
use std::sync::Arc;

use glam::camera::rh::proj::directx;
use glam::{Mat4, Vec3};
use vibe_core::ecs::{Entity, World};

use super::*;
use crate::objects::{Bounds, CameraLists, DrawList, Leveled, SurfaceKind};
use crate::pass::test_context;
use crate::pbr::ModelUniformPbr;
use crate::work::CountedDevice;
use crate::{MeshLevels, QualityTier, RenderContext};

/// A thing with one object in no level, and two trees of 16 objects in five levels.
fn wood() -> Vec<Option<InLevels>> {
    let tree = |thing| {
        let levels = [8, 3, 2, 2, 1].into_iter().enumerate();
        levels.flat_map(move |(level, objects)| {
            let part = InLevels {
                thing,
                levels: level..level + 1,
                is_finest: level == 0,
            };
            std::iter::repeat_n(Some(part), objects)
        })
    };
    std::iter::once(None)
        .chain(tree(0))
        .chain(tree(1))
        .collect()
}

// REQ-RND-178, criterion 1
#[test]
fn req_rnd_178_a_list_looks_at_the_levels_that_its_view_has() {
    let wood = wood();
    let mut runs = Runs::of(wood.iter().map(Option::as_ref));
    let chosen = [1, 3];
    let walked = runs.walk(|part| part.levels.contains(&chosen[part.thing as usize]));
    // The first has the objects 1 to 16, the second those from 17 on.
    assert_eq!(walked.collect::<Vec<_>>(), [0, 9, 10, 11, 30, 31]);
    assert_eq!(runs.visits.load(Ordering::Relaxed), 6);
    runs.begin_frame();
    assert_eq!(runs.walk(|_| true).count(), wood.len());
    assert_eq!(runs.visits.load(Ordering::Relaxed), 33);
}

/// The objects of each level in the table of [`tree`], by their numbers. The last two are one that
/// is in all levels, and one of a thing without levels.
const AT_LEVEL: [&[u32]; 3] = [&[0, 1, 2, 3, 7, 8], &[4, 5, 7, 8], &[6, 7, 8]];
/// The same while the first level gives way to the second.
const IN_A_CHANGE: &[u32] = &[0, 1, 2, 3, 4, 5, 7, 8];

/// How far from the tree the camera is for each level.
const FAR: [f32; 3] = [3.0, 5.0, 20.0];
/// The time between two frames, a fifth of a change-over.
const SECONDS: f32 = 0.05;

/// The ball around everything in the table of [`tree`].
const BALL: Bounds = Bounds {
    center: Vec3::ZERO,
    radius: 1.0,
    half_size: Vec3::splat(0.5),
};

/// A table with a tree of 1 m around the origin that has three levels, and with a stone.
fn tree(context: &RenderContext) -> ObjectTable {
    let device = &context.device;
    let buffer = Arc::new(device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 128,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
        mapped_at_creation: false,
    }));
    let mut world = World::new();
    let [tree, stone] = [(); 2].map(|()| world.spawn(()));
    let parts = [0..1, 0..1, 0..1, 0..1, 1..2, 1..2, 2..3, 0..3];
    let parts = parts.map(|levels| (tree, 0, Some(levels)));
    let parts = parts.into_iter().chain([(stone, 1, None)]);
    let objects = (0..).zip(parts).map(|(number, (entity, row, levels))| {
        let in_levels = levels.map(|levels| InLevels {
            thing: 0,
            is_finest: levels.start == 0,
            levels,
        });
        object(number, &buffer, (entity, row), in_levels)
    });
    let mut table = ObjectTable::new(device);
    let rows = vec![ModelUniformPbr::default(); 2];
    table.replace(device, rows, objects.collect(), Vec::new());
    table.set_leveled(vec![Leveled {
        entity: tree,
        rows: 0..1,
        objects: 0..8,
        local: BALL,
        sizes: [0.5, 0.25].into(),
        has_objects: [true; 3].into(),
    }]);
    table
}

/// A solid object. Each is a mesh of its own, and [`listed`] knows it by that.
fn object(
    number: u32,
    buffer: &Arc<wgpu::Buffer>,
    (entity, row): (Entity, u32),
    in_levels: Option<InLevels>,
) -> DrawObject {
    DrawObject {
        entity,
        vertex_buffer: Arc::clone(buffer),
        second_coordinates: None,
        index_buffer: Arc::clone(buffer),
        indices: 3 * number..3 * number + 3,
        material: None,
        kind: SurfaceKind::Opaque,
        double_sided: false,
        seen: true,
        cast_shadows: true,
        hides_repeats: false,
        ground: None,
        is_water: false,
        row,
        local: BALL,
        bounds: BALL,
        moving: false,
        in_levels,
    }
}

fn projection() -> Mat4 {
    directx::perspective(1.0, 1.0, 0.1, 1000.0)
}

/// Brings the camera to the distance of a level, and begins a frame there.
fn go_to(
    table: &mut ObjectTable,
    context: &RenderContext,
    level: usize,
    settings: MeshLevels,
) -> Vec3 {
    let eye = Vec3::Z * FAR[level];
    let camera = (&Mat4::from_translation(-eye), &projection(), eye);
    table.choose_levels(&context.queue, camera, (settings, None), SECONDS);
    table.begin_frame(&context.device, 8);
    eye
}

/// The objects that the list of a view and that of a shadow map ask for, which have to be those
/// of the list, and how many each has looked at.
fn listed(
    table: &mut ObjectTable,
    context: &RenderContext,
    viewer: Viewer,
) -> [(Vec<u32>, u64); 2] {
    [false, true].map(|is_shadow| {
        table.begin_frame(&context.device, 8);
        let asked = RefCell::new(Vec::new());
        let sees = |object: &DrawObject| {
            asked.borrow_mut().push(object.indices.start / 3);
            true
        };
        let list = if is_shadow {
            table.list_casters(&context.queue, viewer, sees)
        } else {
            table.list_for(&context.queue, None, viewer, sees)
        };
        let asked = asked.into_inner();
        // Each object has a mesh of its own here and there is no eye, so each is a batch, in order.
        let drawn = list.batches.iter().map(|batch| batch.object);
        assert!(drawn.eq(asked.iter().copied()), "{:?}", list.batches);
        assert_eq!(list.instances() as usize, asked.len());
        (asked, table.list_visits())
    })
}

/// The lists of the camera at `eye`, and how many objects they have looked at: one list each of
/// what is solid, has holes, and is seen through.
fn camera_lists(table: &mut ObjectTable, context: &RenderContext, eye: Vec3) -> (CameraLists, u64) {
    table.begin_frame(&context.device, 8);
    let camera = (&Mat4::from_translation(-eye), &projection());
    let lists = table.camera_lists(&context.queue, camera, eye, None, None);
    (lists, table.list_visits())
}

/// What [`listed`] gives when the lists look at nothing in vain.
fn only(objects: &[u32]) -> [(Vec<u32>, u64); 2] {
    [(); 2].map(|()| (objects.to_vec(), objects.len() as u64))
}

/// Checks all views but that of the camera, which sees `shown` or is changing to it.
fn check_other_views(table: &mut ObjectTable, context: &RenderContext, shown: usize) {
    let mut views = vec![(Viewer::Shown, shown)];
    for steps in 0..3 {
        views.push((Viewer::Coarser { steps }, (shown + steps).min(2)));
    }
    let focal = projection().y_axis.y;
    for level in 0..3 {
        let eye = Vec3::X * FAR[level];
        views.push((Viewer::Place { eye, focal }, level));
        // The tree is 0.6, 0.35 and 0.05 of the half of a map.
        let reach = [0.8, 1.4, 10.0][level];
        views.push((Viewer::SunMap { reach, texel: 0.01 }, level));
    }
    for (viewer, level) in views {
        let listed = listed(table, context, viewer);
        assert_eq!(listed, only(AT_LEVEL[level]), "{viewer:?}, shown {shown}");
    }
}

// REQ-RND-178, criterion 1
#[test]
fn req_rnd_178_each_view_looks_at_the_level_that_it_has_chosen() {
    let Some(context) = test_context() else {
        return;
    };
    let mut table = tree(&context);
    let settings = MeshLevels::of(QualityTier::High).at_once();
    for (level, objects) in AT_LEVEL.into_iter().enumerate() {
        let eye = go_to(&mut table, &context, level, settings);
        let listed = listed(&mut table, &context, Viewer::Camera);
        assert_eq!(listed, only(objects), "the camera at level {level}");
        let (_, visits) = camera_lists(&mut table, &context, eye);
        assert_eq!(
            visits,
            3 * objects.len() as u64,
            "the camera at level {level}"
        );
        check_other_views(&mut table, &context, level);
    }
}

// REQ-RND-178, criterion 1
#[test]
fn req_rnd_178_the_camera_alone_looks_at_both_levels_of_a_change() {
    let Some(context) = test_context() else {
        return;
    };
    let mut table = tree(&context);
    let settings = MeshLevels::of(QualityTier::High);
    go_to(&mut table, &context, 0, settings);
    let eye = go_to(&mut table, &context, 1, settings);
    assert!(table.changes_levels());
    let listed = listed(&mut table, &context, Viewer::Camera);
    assert_eq!(listed, only(IN_A_CHANGE));
    check_other_views(&mut table, &context, 1);
    let is_shown = table.objects().iter().filter(|o| table.is_shown(o));
    assert!(is_shown
        .map(|o| o.indices.start / 3)
        .eq(AT_LEVEL[1].iter().copied()));

    let (lists, visits) = camera_lists(&mut table, &context, eye);
    // What comes and goes is drawn as if it had holes. What is in both levels, and the stone, stay
    // solid and are there once.
    assert_eq!(
        [&lists.opaque, &lists.masked].map(DrawList::instances),
        [2, 6]
    );
    assert_eq!(visits, 3 * IN_A_CHANGE.len() as u64);
}
