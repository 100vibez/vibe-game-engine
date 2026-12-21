//! Gradual removal while another cell is failed or the point comes back.

use super::{
    ask, is_ready, layer, move_to, run, state, Arc, CellState, LayerState, Reply, Trial, ERRORS,
    SECOND, TIDE_IN,
};

#[test]
fn req_scene_054_a_failed_cell_keeps_its_error_while_another_drains() {
    let mut t = Trial::new(None);
    let CellState::Failed(first) = t.state() else {
        panic!("failed cell")
    };
    *t.reply.lock().expect("next answer") = Reply::Original;
    let other = ask(&mut t.app, SECOND, None);
    run(&mut t.app, &[other]);
    assert!(state(&t.app, other, None).is_loaded());
    move_to(&mut t.app, t.point, -50.0, 2.0);
    t.app.update();
    assert!(matches!(state(&t.app, other, None), CellState::Removing));
    let CellState::Failed(same) = t.state() else {
        panic!("lost error")
    };
    assert!(Arc::ptr_eq(&first, &same));
    assert!(is_ready(&t.app, t.world));
    assert_eq!(ERRORS.get(), 1);
}

#[test]
fn req_scene_054_a_returning_layer_is_loading_when_the_last_unit_leaves() {
    let mut t = Trial::new(Some(TIDE_IN));
    t.request(Reply::Original);
    t.settle();
    let before = t.reads().len();
    move_to(&mut t.app, t.point, -50.0, 2.0);
    t.app.update();
    assert!(matches!(t.state(), CellState::Removing));
    assert_eq!(layer(&t.app, t.world, TIDE_IN), LayerState::Loaded);
    move_to(&mut t.app, t.point, 2.0, 2.0);
    t.app.update();
    assert!(matches!(t.state(), CellState::NotLoaded));
    t.empty();
    assert_eq!(layer(&t.app, t.world, TIDE_IN), LayerState::Loading);
    assert!(!is_ready(&t.app, t.world));
    assert_eq!(t.reads().len(), before);
    t.settle();
    assert_eq!(t.reads().len(), before + 1);
    assert_eq!(layer(&t.app, t.world, TIDE_IN), LayerState::Loaded);
}
