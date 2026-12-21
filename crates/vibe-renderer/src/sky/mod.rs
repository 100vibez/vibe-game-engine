//! The sky: what is seen behind everything, and the light that comes from it.

mod maps;
mod skybox;

pub(crate) use maps::{draw_into, Params as MapParams, FORMAT as MAP_FORMAT};
pub use maps::{
    AirSource, PictureLight, PictureSun, SkyMaps, SkyPicture, SkySource, SkySun, MIRRORED_LEVELS,
};
pub use skybox::{Skybox, SkyboxUniform};
