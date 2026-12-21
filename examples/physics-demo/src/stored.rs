//! What of this game the ECS stores: its components and its resources.
//!
//! They are declared here and not beside the types, so that each module stays about the game.

use super::controls::Title;
use super::scene::{DropRng, Dropped, Path, Walker};
use super::weather::Weather;
use super::{PhysicsRenderable, RenderState, SpawnCount};

vibe_engine::component!(PhysicsRenderable);
vibe_engine::component!(Dropped);
vibe_engine::component!(Walker);
vibe_engine::resource!(SpawnCount);
vibe_engine::resource!(RenderState);
vibe_engine::resource!(DropRng);
vibe_engine::resource!(Path);
vibe_engine::resource!(Weather);
vibe_engine::resource!(Title);
