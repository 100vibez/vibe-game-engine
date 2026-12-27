//! Indirect light: the light of the sky as far as it reaches a place, and light that
//! bounces from surfaces.
//!
//! A grid of probes is spread over the scene. Each measures the light that arrives from
//! all directions, with rays through a simplified copy of the scene. The rays run in
//! compute shaders, so that no ray tracing hardware is needed. Surfaces read the probes
//! around them, and leave out those that are behind a wall.
//!
//! The method is that of Majercik et al. (*Dynamic Diffuse Global Illumination with
//! Ray-Traced Irradiance Fields*, 2019, and *Scaling Probe-Based Real-Time Dynamic Global
//! Illumination for Production*, 2021). Ours differs in two points: the probes average
//! until they are exact and then stop, so that a still scene costs nothing, and the rays
//! use a software structure instead of the one of a GPU driver.

/// Shaders for tests whose buffer holds volumes alone: no probes at surfaces.
#[cfg(test)]
pub(crate) const ONLY_VOLUMES: &str = "
fn volume_at(v: u32) -> ProbeVolume { return probe_volumes[v]; }
fn surface_probes() -> u32 { return 0u; }
fn surface_place(_slot: u32) -> ProbePlace { return ProbePlace(vec3<f32>(0.0), 1.0, vec3<i32>(0), vec3<i32>(0)); }
fn surface_in_order(order: u32) -> u32 { return order; }
fn order_of_surface(slot: u32) -> u32 { return slot; }
";

mod arrivals;
mod bvh;
mod even;
mod follow;
mod glow;
mod grid;
pub(crate) mod layers;
mod probes;
mod proxy;
mod reach;
mod rounds;
mod surfaces;
mod transition;
mod volumes;

pub(crate) use arrivals::{Arrival, Arrivals};
pub use bvh::{Bvh, BvhNode, TraceTriangle};
pub use even::SceneBouncedLight;
pub(crate) use even::Steps;
pub use follow::ViewLine;
pub(crate) use glow::GlowTree;
pub use grid::{ProbeGrid, ProbeGridUniform, Schedule};
#[cfg(test)]
use probes::read_back as probes_read_back;
pub(crate) use probes::{skip_table, Picture};
pub use probes::{LightSources, ProbeResources, Probes};
pub use proxy::{scene_triangles, ProxyMesh, TraceObject};
pub use reach::ProbeReach;
pub(crate) use rounds::Rounds;
pub(crate) use surfaces::LiveSurfaces;
pub(crate) use transition::Transition;
pub use volumes::{
    LaidVolume, ProbeVolume, ProbeVolumeUniform, VolumeLayout, VolumePlace, MAX_VOLUMES,
    MAX_VOLUME_PROBES, VOLUME_PROBES_FROM,
};

pub(crate) use grid::per_frame as grid_per_frame;

/// TRIAL ONLY: a number from the environment.
pub(crate) fn vx(name: &str, or: u32) -> u32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}
