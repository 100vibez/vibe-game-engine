//! The numbers of the noise before the rounding (ADR-0188): a tile that repeats without an
//! edge, in which the numbers are spread evenly at every level. Whichever lowest part of them
//! one takes, its places lie as far from each other as they can, and so do the places of
//! every highest part. Noise from such numbers leaves less of the rounding in the mean of a
//! few pixels than plain random numbers do.
//!
//! The tile was made as Ulichney describes it in "The void-and-cluster method for dither array
//! generation" (Proc. SPIE 1913, 1993), with whole numbers only, and is kept as its 4096 bytes
//! (`mask/texels.rs`): making it takes about 50 ms, which every program with a tone mapping pass
//! would pay. A test makes it again and compares (`mask/tests/construction.rs`).

mod texels;

/// The texels of a side of the tile. The shader has the same number.
pub(super) const SIDE: usize = 64;
const PLACES: usize = SIDE * SIDE;

/// The texels of the tile, row after row, a byte each: each of the 256 values as often as
/// every other. The three colours of a pixel read the same number, so that a grey stays grey
/// in every pixel.
pub(super) fn texels() -> &'static [u8] {
    &texels::TEXELS
}

#[cfg(test)]
mod tests;
