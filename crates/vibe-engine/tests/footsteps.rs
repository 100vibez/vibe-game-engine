//! Footsteps of the character controller (REQ-AUDIO-025) and their sound on the surface of
//! the ground (REQ-AUDIO-026). The 2D cases need the feature `physics-2d`.

#[path = "footsteps/common.rs"]
mod common;
#[path = "footsteps/heard.rs"]
mod heard;
#[path = "footsteps/landing.rs"]
mod landing;
#[path = "footsteps/mixed.rs"]
mod mixed;
#[path = "footsteps/walking.rs"]
mod walking;
