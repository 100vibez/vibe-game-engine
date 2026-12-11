//! What the check and the spawner read of an entity, in a text scene and in a runtime
//! scene. Both forms go through the same code, so they give the same world
//! (REQ-SCENE-028).

use uuid::Uuid;
use vibe_core::Transform;

use crate::{EntityData, RuntimeEntity};

/// An entity of a scene, without its components.
pub(crate) trait EntityParts {
    fn id(&self) -> Uuid;
    fn name(&self) -> &str;
    fn parent(&self) -> Option<Uuid>;
    fn transform(&self) -> Transform;
    fn tags(&self) -> &[String];
}

impl EntityParts for EntityData {
    fn id(&self) -> Uuid {
        self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn parent(&self) -> Option<Uuid> {
        self.parent
    }

    fn transform(&self) -> Transform {
        self.transform
    }

    fn tags(&self) -> &[String] {
        &self.tags
    }
}

impl EntityParts for RuntimeEntity {
    fn id(&self) -> Uuid {
        self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn parent(&self) -> Option<Uuid> {
        self.parent
    }

    fn transform(&self) -> Transform {
        self.transform
    }

    fn tags(&self) -> &[String] {
        &self.tags
    }
}
