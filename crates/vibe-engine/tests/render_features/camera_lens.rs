//! The lens of the camera (REQ-RND-099, ADR-0179).
//!
//! The tests read the light of the picture before tone mapping. A disc is small against the
//! picture and stands in the dark, so its light and its size can be summed over its pixels.

mod beside;
mod bright;
mod cut;
mod discs;
mod focus;
mod off;
mod snow;
mod sprite_pictures;
mod sprites;
mod stage;
