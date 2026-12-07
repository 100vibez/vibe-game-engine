//! The light types that the ECS stores as components.
//!
//! They are declared here and not beside the types, because `light.rs` is over the
//! limit of lines of a file and may not grow.

use crate::light::{AmbientLight, DirectionalLight, PointLight, SpotLight};

vibe_core::component!(DirectionalLight);
vibe_core::component!(PointLight);
vibe_core::component!(SpotLight);
vibe_core::resource!(AmbientLight);
