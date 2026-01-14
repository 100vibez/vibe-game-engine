//! Plugin system for modular engine extensions.

use crate::App;

/// Trait for modular engine extensions.
///
/// Plugins provide a way to encapsulate related functionality and add it to
/// the application. They can add systems, resources, and other components
/// to the app.
///
/// # Example
///
/// ```no_run
/// use vibe_core::{App, Plugin};
///
/// struct MyPlugin;
///
/// impl Plugin for MyPlugin {
///     fn build(&self, app: &mut App) {
///         // Add systems, resources, etc.
///     }
///
///     fn name(&self) -> &'static str {
///         "MyPlugin"
///     }
/// }
///
/// let mut app = App::new();
/// app.add_plugin(MyPlugin);
/// ```
pub trait Plugin: 'static {
    /// Called when the plugin is added to the app.
    ///
    /// This is where the plugin should register its systems, resources,
    /// and any other configuration.
    fn build(&self, app: &mut App);

    /// Optional: plugin name for debugging.
    ///
    /// By default, this returns the type name of the plugin.
    fn name(&self) -> &str {
        std::any::type_name::<Self>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;

    #[test]
    fn test_plugin_build() {
        #[derive(Resource, Default, PartialEq, Debug)]
        struct TestResource(i32);

        struct TestPlugin;

        impl Plugin for TestPlugin {
            fn build(&self, app: &mut App) {
                app.insert_resource(TestResource(42));
            }

            fn name(&self) -> &'static str {
                "TestPlugin"
            }
        }

        let mut app = App::new();
        app.add_plugin(TestPlugin);

        let resource = app.world().get_resource::<TestResource>();
        assert_eq!(resource, Some(&TestResource(42)));
    }

    #[test]
    fn test_plugin_default_name() {
        struct NamedPlugin;

        impl Plugin for NamedPlugin {
            fn build(&self, _app: &mut App) {}
        }

        let plugin = NamedPlugin;
        assert!(plugin.name().contains("NamedPlugin"));
    }
}
