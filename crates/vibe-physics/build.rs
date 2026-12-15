//! Builds the source of this crate for three dimensions. `vibe-physics-2d` builds the same
//! source for two (ADR-0079).

fn main() {
    println!("cargo::rustc-check-cfg=cfg(dim2, dim3)");
    println!("cargo::rustc-cfg=dim3");
}
