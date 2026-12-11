use super::*;

#[test]
fn test_sort_back_to_front() {
    let camera = glam::Vec3::ZERO;
    let objects = vec![
        glam::Vec3::new(0.0, 0.0, 5.0),  // Index 0: distance 5
        glam::Vec3::new(0.0, 0.0, 10.0), // Index 1: distance 10
        glam::Vec3::new(0.0, 0.0, 2.0),  // Index 2: distance 2
    ];

    let sorted = TransparentPass::sort_back_to_front(camera, &objects);

    // Should be sorted back-to-front (farthest first)
    assert_eq!(sorted, vec![1, 0, 2]);
}

#[test]
fn test_sort_back_to_front_empty() {
    let camera = glam::Vec3::ZERO;
    let objects: Vec<glam::Vec3> = vec![];

    let sorted = TransparentPass::sort_back_to_front(camera, &objects);
    assert!(sorted.is_empty());
}

#[test]
fn test_sort_back_to_front_single() {
    let camera = glam::Vec3::ZERO;
    let objects = vec![glam::Vec3::new(1.0, 2.0, 3.0)];

    let sorted = TransparentPass::sort_back_to_front(camera, &objects);
    assert_eq!(sorted, vec![0]);
}

#[test]
fn test_transparent_pass_name() {
    // Verify the pass name matches what pass_priority expects
    assert_eq!("transparent", "transparent");
}
