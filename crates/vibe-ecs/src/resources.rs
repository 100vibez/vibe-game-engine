//! The system parameters that read and change a resource (REQ-CORE-014).

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::SystemParam;
use std::ops::{Deref, DerefMut};

/// A resource, to read.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Score(u32);
/// resource!(Score);
///
/// fn show(score: Res<Score>) {
///     if score.is_changed() {
///         println!("{}", score.0);
///     }
/// }
/// ```
///
/// A system that takes a resource that is missing stops the app. Take [`OptionalRes`] for
/// a resource that may be missing.
#[derive(SystemParam)]
pub struct Res<'w, T: Resource> {
    inner: bevy_ecs::system::Res<'w, T>,
}

impl<T: Resource> Res<'_, T> {
    /// Says whether the value changed since the system last ran.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }

    /// Says whether the resource was put since the system last ran.
    #[must_use]
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
}

impl<T: Resource> Deref for Res<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.inner
    }
}

/// A resource, to change. A value that was given to change counts as changed.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Score(u32);
/// resource!(Score);
///
/// fn add_point(mut score: ResMut<Score>) {
///     score.0 += 1;
/// }
/// ```
#[derive(SystemParam)]
pub struct ResMut<'w, T: Resource> {
    inner: bevy_ecs::system::ResMut<'w, T>,
}

impl<T: Resource> ResMut<'_, T> {
    /// Says whether the value changed since the system last ran.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }

    /// Says whether the resource was put since the system last ran.
    #[must_use]
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
}

impl<T: Resource> Deref for ResMut<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.inner
    }
}

impl<T: Resource> DerefMut for ResMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}

/// A resource that may be missing, to read.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Level(u32);
/// resource!(Level);
///
/// fn show(level: OptionalRes<Level>) {
///     if let Some(level) = level.get() {
///         println!("{}", level.0);
///     }
/// }
/// ```
#[derive(SystemParam)]
pub struct OptionalRes<'w, T: Resource> {
    inner: Option<bevy_ecs::system::Res<'w, T>>,
}

impl<T: Resource> OptionalRes<'_, T> {
    /// The value, or `None` when the world has no such resource.
    #[must_use]
    pub fn get(&self) -> Option<&T> {
        self.inner.as_deref()
    }
}

/// A resource that may be missing, to change.
#[derive(SystemParam)]
pub struct OptionalResMut<'w, T: Resource> {
    inner: Option<bevy_ecs::system::ResMut<'w, T>>,
}

impl<T: Resource> OptionalResMut<'_, T> {
    /// The value to read, or `None` when the world has no such resource.
    #[must_use]
    pub fn get(&self) -> Option<&T> {
        self.inner.as_deref()
    }

    /// The value to change, or `None` when the world has no such resource. A value that
    /// was given to change counts as changed.
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.inner.as_deref_mut()
    }
}
