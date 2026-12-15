//! Builds the source of `vibe-physics` for two dimensions (ADR-0076).

fn main() {
    println!("cargo::rustc-check-cfg=cfg(dim2, dim3)");
    println!("cargo::rustc-cfg=dim2");
}
