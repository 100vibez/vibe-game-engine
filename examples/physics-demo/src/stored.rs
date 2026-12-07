//! What of this game the ECS stores: its component and its resources.
//!
//! They are declared here and not beside the types, because `main.rs` is over the limit
//! of lines of a file and may not grow.

use super::{PhysicsRenderable, RenderState, SpawnCount};

vibe_engine::component!(PhysicsRenderable);
vibe_engine::resource!(SpawnCount);
vibe_engine::resource!(RenderState);
