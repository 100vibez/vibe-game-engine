//! Unit tests of `App`.

use super::*;
use crate::ecs::*;

#[test]
fn test_app_creation() {
    let app = App::new();
    assert!(app.world.contains_resource::<Time>());
}

#[test]
fn test_add_resource() {
    #[derive(PartialEq, Debug)]
    struct TestResource(i32);
    crate::resource!(TestResource);

    let mut app = App::new();
    app.insert_resource(TestResource(42));

    let resource = app.world.get_resource::<TestResource>();
    assert_eq!(resource, Some(&TestResource(42)));
}

#[test]
fn test_add_system() {
    #[derive(Default)]
    struct Counter(i32);
    crate::resource!(Counter);

    fn increment_system(mut counter: ResMut<Counter>) {
        counter.0 += 1;
    }

    let mut app = App::new();
    app.insert_resource(Counter::default());
    app.add_system(increment_system);

    app.update();
    let counter = app.world.get_resource::<Counter>().unwrap();
    assert_eq!(counter.0, 1);

    app.update();
    let counter = app.world.get_resource::<Counter>().unwrap();
    assert_eq!(counter.0, 2);
}

#[test]
fn test_plugin_system() {
    use crate::Plugin;

    #[derive(Default)]
    struct PluginResource(i32);
    crate::resource!(PluginResource);

    struct TestPlugin;

    impl Plugin for TestPlugin {
        fn build(&self, app: &mut App) {
            app.insert_resource(PluginResource(100));
        }
    }

    let mut app = App::new();
    app.add_plugin(TestPlugin);

    let resource = app.world.get_resource::<PluginResource>();
    assert_eq!(resource.map(|r| r.0), Some(100));
}
