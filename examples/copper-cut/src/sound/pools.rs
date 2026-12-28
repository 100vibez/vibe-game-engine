//! The pools in the gutter at the right, as the maker of the road froze them: where a tyre
//! is in the water. The picture and the ground under the wheels have the same outlines.

use std::sync::LazyLock;

/// The outlines of the pools.
const FILE: &str = include_str!("../../assets/copper-cut-420-contacts/pockets-section.json");
/// Half the width of the tread of a tyre, in metres.
const TREAD: f64 = 0.13;
/// Half the length of the part of a tyre that is on the ground, in metres.
const PATCH: f64 = 0.06;

/// One pool: its outline at some stations, from the right edge of the road inwards.
#[derive(Debug, Clone, PartialEq)]
struct Pool(Vec<[f64; 3]>);

static POOLS: LazyLock<Vec<Pool>> = LazyLock::new(|| read(FILE));

/// The pools of a file. What is not a pool in it is left out: a test counts them.
fn read(text: &str) -> Vec<Pool> {
    let file: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let pools = file.as_array().into_iter().flatten();
    let slices = pools.filter_map(|pool| pool["slices"].as_array());
    let numbers = |slice: &serde_json::Value| {
        Some([slice[0].as_f64()?, slice[1].as_f64()?, slice[2].as_f64()?])
    };
    slices
        .map(|slices| Pool(slices.iter().filter_map(numbers).collect()))
        .collect()
}

/// Where a tyre that rolled from the station `from` to the station `to` came into water,
/// as a part of its way from 0 to 1. Its middle is `inward` metres from the right edge of
/// the road. A step of a fast car is longer than a pool, so the whole way counts.
#[must_use]
pub fn wet_from(from: f64, to: f64, inward: f64) -> Option<f64> {
    let (low, high) = (from.min(to) - PATCH, from.max(to) + PATCH);
    let is_wet = |slice: &&[f64; 3]| {
        let [station, near, far] = **slice;
        (low..=high).contains(&station) && near <= inward + TREAD && far >= inward - TREAD
    };
    let wet = POOLS.iter().flat_map(|pool| &pool.0).filter(is_wet);
    let parts = wet.map(|slice| {
        let way = to - from;
        if way.abs() < 1.0e-6 {
            0.0
        } else {
            ((slice[0] - from) / way).clamp(0.0, 1.0)
        }
    });
    parts.min_by(f64::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fifteen_pools_are_read_and_lie_in_the_gutter() {
        assert_eq!(POOLS.len(), 15);
        for pool in POOLS.iter() {
            assert!(pool.0.len() > 10);
            for [station, near, far] in &pool.0 {
                assert!((24.0..55.0).contains(station));
                assert!(0.04 < *near && near <= far && *far < 0.25);
            }
        }
    }

    #[test]
    fn a_tyre_is_wet_in_a_pool_and_not_beside_it_and_a_fast_one_does_not_jump_over() {
        // The tenth pool: 42.55 m to 42.84 m.
        assert_eq!(wet_from(42.6, 42.65, 0.14), Some(0.0));
        assert_eq!(wet_from(43.5, 43.6, 0.14), None);
        // The normal line of the drive: 80 cm from the edge.
        assert_eq!(wet_from(42.6, 42.65, 0.82), None);
        let part = wet_from(42.3, 43.1, 0.14).expect("the way goes over the pool");
        assert!((part - 0.31).abs() < 0.02, "{part}");
    }
}
