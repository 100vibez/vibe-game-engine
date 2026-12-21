use super::*;
use crate::world_transform::rotation_of;
use vibe_core::Transform;
use vibe_scene::SceneBuilderExt;

fn empty(dir: &tempfile::TempDir) -> EditorSession {
    let mut s = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    s.new_scene();
    s
}

fn cube(s: &mut EditorSession, transform: Transform, parent: Option<Uuid>) -> Uuid {
    let doc = s.active_document_mut().expect("scene");
    let mut e = doc.spawn_cube().into_entity();
    e.transform = transform;
    e.parent = parent;
    let id = e.id;
    doc.add_entity(e);
    id
}

#[test]
fn req_editor_279_ground_limit_and_distant_visible_faces() {
    let dir = tempfile::tempdir().expect("folder");
    let mut s = empty(&dir);
    for (height, y) in [(99.9, 0.), (100., 95.), (-1., -6.)] {
        let eye = Vec3::Y * height;
        let hit = s.surface(&Ray::new(eye, Vec3::NEG_Y), eye, &[], None);
        assert_eq!(hit.point, Vec3::Y * y);
        assert_eq!(hit.normal, (y == 0.).then_some(Vec3::Y));
    }
    let eye = Vec3::new(30000., 0., 500.);
    let ray = Ray::new(eye, Vec3::NEG_Z);
    for z in [1., 2., 3.] {
        let id = cube(&mut s, Transform::from_xyz(30000., 0., z), None);
        if z == 3. {
            s.set_hidden(id, true);
        }
    }
    let hit = s.surface(&ray, eye, &[], None);
    assert_eq!(hit.point, Vec3::new(30000., 0., 2.5));
}

#[test]
fn req_editor_279_slide_inverts_parent_and_starts_each_turn_afresh() {
    let dir = tempfile::tempdir().expect("folder");
    for y in [0., 1., 2.] {
        let mut s = empty(&dir);
        let parent = Transform {
            rotation: Quat::from_rotation_x(0.4),
            scale: Vec3::new(1., y, 1.),
            ..Transform::IDENTITY
        };
        let root = cube(&mut s, parent, None);
        let start = Transform {
            rotation: Quat::from_rotation_y(0.3),
            scale: Vec3::splat(1.5),
            ..Transform::IDENTITY
        };
        let child = cube(&mut s, start, Some(root));
        s.set_selection(vec![child]);
        assert_eq!(s.begin_slide(child), y != 0.);
        if y == 0. {
            assert!(!s.is_dragging_transform());
            continue;
        }
        let eye = Vec3::new(3., 4., 0.);
        s.slide(&Ray::new(eye, Vec3::NEG_Y), eye, Alignment::Front);
        let placed = read(&s, child);
        let matrix = parent.to_matrix();
        assert_eq!(placed.scale, start.scale);
        assert!(
            matrix
                .transform_point3(placed.position)
                .distance(Vec3::X * 3.)
                < 0.001
        );
        let world = rotation_of(matrix);
        let from = world * start.rotation;
        let wanted = Quat::from_rotation_arc(from * Vec3::Z, Vec3::Y) * from;
        assert!((world * placed.rotation).angle_between(wanted) < 0.0017);
        s.slide(&Ray::new(eye, Vec3::Y), eye, Alignment::Front);
        assert_eq!(read(&s, child).rotation, start.rotation);
        assert!(
            matrix
                .transform_point3(read(&s, child).position)
                .distance(eye + Vec3::Y * 5.)
                < 0.001
        );
    }
}

#[test]
fn req_editor_279_return_to_start_has_no_undo() {
    let dir = tempfile::tempdir().expect("folder");
    let mut s = empty(&dir);
    let id = cube(&mut s, Transform::IDENTITY, None);
    cube(&mut s, Transform::from_xyz(0., 2., 0.), Some(id));
    assert!(s.begin_slide(id));
    for x in [3., 0.] {
        let eye = Vec3::new(x, 5., 0.);
        s.slide(&Ray::new(eye, Vec3::NEG_Y), eye, Alignment::Off);
    }
    assert!(!s.end_transform_drag());
    assert!(!s.undo());
    assert!(
        (Alignment::Front.turn(Quat::IDENTITY, Vec3::NEG_Z) * Vec3::Z).distance(Vec3::NEG_Z)
            < 0.001
    );
}

#[test]
fn req_editor_279_later_face_wins_a_tie_at_game_transforms() {
    let dir = tempfile::tempdir().expect("folder");
    let mut s = empty(&dir);
    let first = cube(&mut s, Transform::IDENTITY, None);
    let last = cube(&mut s, Transform::IDENTITY, None);
    let mut shear = Mat4::IDENTITY;
    shear.x_axis.z = 0.5;
    let places = HashMap::from([(first, Mat4::IDENTITY), (last, shear)]);
    let eye = Vec3::Z * 5.;
    let hit = s.surface(&Ray::new(eye, Vec3::NEG_Z), eye, &[], Some(&places));
    assert_eq!(hit.point, Vec3::Z * 0.5);
    let expected = Vec3::new(-0.5, 0., 1.).normalize();
    assert!(hit.normal.expect("sloping face").distance(expected) < 0.001);
}

fn read(session: &EditorSession, child: Uuid) -> Transform {
    session
        .active_document()
        .expect("scene")
        .get_entity(child)
        .expect("child")
        .transform
}

#[test]
fn req_editor_279_sprites_and_markers_are_not_surfaces() {
    let dir = tempfile::tempdir().expect("folder");
    let mut s = empty(&dir);
    let doc = s.active_document_mut().expect("scene");
    let mut card = doc.spawn_empty("Card").into_entity();
    let sprite =
        vibe_renderer::Sprite::default().with_rect(vibe_renderer::PictureRect::new(0, 0, 4, 4));
    card.components.insert(
        "Sprite".into(),
        vibe_scene::ComponentData::from_value(&sprite).expect("sprite"),
    );
    doc.add_entity(card);
    let marker = doc.spawn_empty("Marker").into_entity();
    doc.add_entity(marker);
    let visible = s.visible_entities();
    assert!(visible.iter().any(|e| matches!(e.look, Look::Sprite(_))));
    assert!(visible.iter().any(|e| matches!(e.look, Look::Marker)));
    let eye = Vec3::Z * 10.;
    let hit = s.surface(&Ray::new(eye, Vec3::NEG_Z), eye, &[], None);
    assert_eq!(hit.point, Vec3::Z * 5.);
    assert_eq!(hit.normal, None);
}
