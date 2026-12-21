//! What a registered component type adds to the box of its entity (REQ-SCENE-033).

use std::any::{Any, TypeId};
use std::sync::Arc;

use glam::Vec3;
use serde_json::Value;

use super::ComponentRegistry;
use crate::boxes::{AxisBox, Extent};

/// Reads the data of a component into its type, as the spawner of the type does.
pub(super) type ReadAny = Arc<dyn Fn(&Value) -> Result<Box<dyn Any>, String> + Send + Sync>;

/// Gives what a component adds to the box of its entity.
pub(super) type ExtentOf = Arc<dyn Fn(&dyn Any) -> Option<Extent> + Send + Sync>;

/// A reader for [`ReadAny`] from the reader of a type.
pub(super) fn read_any<T: 'static>(read: fn(&Value) -> Result<T, String>) -> ReadAny {
    Arc::new(move |value| Ok(Box::new(read(value)?) as Box<dyn Any>))
}

impl ComponentRegistry {
    /// Says what a component of the type `T` adds to the box of its entity, when the build
    /// step computes the boxes of a world ([`EntityBoxes`](crate::EntityBoxes)). `None`
    /// from the function adds nothing, as a type does that says nothing.
    ///
    /// `T` has to be registered first, with [`ComponentRegistry::register`] or
    /// [`ComponentRegistry::register_with_defaults`]. For a type that is not, nothing is
    /// kept and a warning is written to the log.
    ///
    /// ```
    /// use serde::{Deserialize, Serialize};
    /// use vibe_scene::{ComponentRegistry, Extent};
    ///
    /// #[derive(Serialize, Deserialize)]
    /// struct Alarm {
    ///     heard_within: f32,
    /// }
    /// vibe_core::component!(Alarm);
    ///
    /// let mut registry = ComponentRegistry::new();
    /// registry.register::<Alarm>("Alarm");
    /// registry.extent::<Alarm>(|alarm| Some(Extent::Around(alarm.heard_within)));
    /// ```
    pub fn extent<T: 'static>(&mut self, extent: fn(&T) -> Option<Extent>) {
        let name = self.type_names.get(&TypeId::of::<T>());
        let Some(info) = name.and_then(|name| self.components.get_mut(name)) else {
            let name = std::any::type_name::<T>();
            log::warn!("The type {name} is not registered, so it adds nothing to a box");
            return;
        };
        info.extent = Some(Arc::new(move |component| {
            component.downcast_ref::<T>().and_then(extent)
        }));
    }

    /// What the data of a component adds to the box of its entity. `None` for a name that
    /// is not registered, for a type that says nothing, and for data that the type cannot
    /// read: the spawner leaves such a component out.
    pub(crate) fn extent_of(&self, name: &str, data: &Value) -> Option<Extent> {
        let info = self.components.get(name)?;
        let (read, extent) = (info.read_any.as_ref()?, info.extent.as_ref()?);
        extent(read(data).ok()?.as_ref())
    }

    /// The boxes of the built-in components: the mesh of a `Mesh`, and the range of a
    /// `PointLight` and of a `SpotLight`.
    pub(super) fn register_builtin_extents(&mut self) {
        use vibe_renderer::{Mesh, MeshData, MeshSource, PointLight, SpotLight};

        self.extent::<Mesh>(|mesh| match &mesh.source {
            MeshSource::Primitive(shape) => {
                let shape = MeshData::from_primitive(shape);
                let points = shape
                    .vertices
                    .iter()
                    .map(|vertex| Vec3::from(vertex.position));
                AxisBox::around(points).map(Extent::Local)
            }
            MeshSource::Asset(file) => Some(Extent::Model(file.clone())),
        });
        self.extent::<PointLight>(|light| Some(Extent::Around(light.range)));
        self.extent::<SpotLight>(|light| Some(Extent::Around(light.range)));
    }
}
