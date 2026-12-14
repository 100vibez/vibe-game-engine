//! The sky: what is seen behind everything, and the light that comes from it.

mod maps;
mod skybox;

pub use maps::{AirSource, PictureLight, SkyMaps, SkyPicture, SkySource, SkySun, MIRRORED_LEVELS};
pub use skybox::{Skybox, SkyboxUniform};
