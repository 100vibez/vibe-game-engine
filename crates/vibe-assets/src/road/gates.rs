//! Gates along a road, and the laps of what drives through them (REQ-ASSET-039).
//!
//! Who is ahead of whom, and the way over a branch, are not here yet (issue #1596).

/// The gates of a road: stations that a vehicle has to pass, in their order.
///
/// A gate is passed when the station of a vehicle goes from before it to after it between
/// two steps. Two stations are compared and not a thin box in the world, so no speed is
/// too high for a gate.
#[derive(Debug, Clone, PartialEq)]
pub struct Gates {
    /// The stations of the gates, in the order in which they are passed.
    stations: Vec<f64>,
    /// The length of the road when it is closed: there the stations go around.
    around: Option<f64>,
}

/// How far something has come through the gates of a road.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progress {
    /// The laps that are done: how often every gate was passed in order.
    pub laps: u32,
    /// The gate that comes next, by its place in the list.
    pub next: usize,
    /// The station at the last step. `None` before the first step.
    station: Option<f64>,
}

/// What a step did to a [`Progress`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passed {
    /// No gate.
    Nothing,
    /// The gate with this place in the list.
    Gate(usize),
    /// The last gate of a lap: the lap with this number is done, counted from one.
    Lap(u32),
}

impl Gates {
    /// Gates at the stations given, in the order in which they are passed. `around` is
    /// the length of a closed road, and `None` for an open one.
    ///
    /// The last gate ends a lap. On a closed road that is the line across the start: give
    /// it as the last station, either as zero or as the length of the road.
    #[must_use]
    pub fn new(stations: Vec<f64>, around: Option<f64>) -> Self {
        let within = |station: f64| around.map_or(station, |length| station.rem_euclid(length));
        Self {
            stations: stations.into_iter().map(within).collect(),
            around,
        }
    }

    /// How many gates there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.stations.len()
    }

    /// Whether there is no gate.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stations.is_empty()
    }

    /// Takes the station of a vehicle in this step, and says what it passed since the
    /// step before.
    ///
    /// `inside` says whether the vehicle is where a gate counts: within the width of the
    /// road and near its surface. Only the gate that comes next counts, and only forwards,
    /// so a vehicle that turns around, or that leaves a gate out, does not get on. A jump
    /// of more than `reach` metres between two steps is not a way that was driven, as
    /// when a vehicle is put back on the road: then nothing is passed.
    pub fn step(&self, progress: &mut Progress, station: f64, inside: bool, reach: f64) -> Passed {
        let before = progress.station.replace(station);
        let (Some(before), Some(gate)) = (before, self.stations.get(progress.next)) else {
            return Passed::Nothing;
        };
        let moved = self.forwards(before, station);
        let to_gate = self.forwards(before, *gate);
        // Forwards, no further than the reach, and the gate is on that way: after the
        // station before, and not after this one.
        let is_passed =
            inside && moved > 0.0 && moved <= reach && to_gate > 0.0 && to_gate <= moved;
        if !is_passed {
            return Passed::Nothing;
        }
        let passed = progress.next;
        progress.next += 1;
        if progress.next < self.stations.len() {
            return Passed::Gate(passed);
        }
        progress.next = 0;
        progress.laps += 1;
        Passed::Lap(progress.laps)
    }

    /// The way forwards from one station to another: around a closed road, and negative
    /// on an open one when the other is behind.
    fn forwards(&self, from: f64, to: f64) -> f64 {
        match self.around {
            Some(length) => (to - from).rem_euclid(length),
            None => to - from,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed road of 1000 m with gates at 250 m, 600 m and the start.
    fn gates() -> Gates {
        Gates::new(vec![250.0, 600.0, 1000.0], Some(1000.0))
    }

    /// Drives through the stations given, and says what the last step passed.
    fn drive(gates: &Gates, progress: &mut Progress, stations: &[f64]) -> Passed {
        let step = |_, station: &f64| gates.step(progress, *station, true, 5.0);
        stations.iter().fold(Passed::Nothing, step)
    }

    #[test]
    fn req_asset_039_a_gate_is_passed_when_the_station_goes_over_it() {
        let (gates, mut progress) = (gates(), Progress::default());
        assert_eq!(
            drive(&gates, &mut progress, &[247.0, 249.0]),
            Passed::Nothing
        );
        assert_eq!(drive(&gates, &mut progress, &[250.5]), Passed::Gate(0));
        assert_eq!(drive(&gates, &mut progress, &[252.0]), Passed::Nothing);
        assert_eq!((progress.laps, progress.next), (0, 1));
    }

    #[test]
    fn req_asset_039_a_step_that_ends_on_a_gate_passes_it_once() {
        let (gates, mut progress) = (gates(), Progress::default());
        assert_eq!(
            drive(&gates, &mut progress, &[249.0, 250.0]),
            Passed::Gate(0)
        );
        let only_start = Gates::new(vec![0.0], Some(1000.0));
        let mut progress = Progress::default();
        assert_eq!(
            drive(&only_start, &mut progress, &[999.0, 0.0]),
            Passed::Lap(1)
        );
        assert_eq!(
            drive(&only_start, &mut progress, &[1.0, 2.0]),
            Passed::Nothing
        );
    }

    #[test]
    fn req_asset_039_no_speed_is_too_high_for_a_gate() {
        let (gates, mut progress) = (gates(), Progress::default());
        // 86 m/s in steps of 1/60 s: 1.43 m a step, over the gate without a step near it.
        let stations = [248.1, 249.53, 250.97];
        assert_eq!(drive(&gates, &mut progress, &stations), Passed::Gate(0));
    }

    #[test]
    fn req_asset_039_a_lap_needs_every_gate_in_order() {
        let (gates, mut progress) = (gates(), Progress::default());
        // Over the start first: that is not the gate that comes next.
        assert_eq!(drive(&gates, &mut progress, &[998.0, 1.0]), Passed::Nothing);
        assert_eq!(
            drive(&gates, &mut progress, &[249.0, 251.0]),
            Passed::Gate(0)
        );
        assert_eq!(
            drive(&gates, &mut progress, &[599.0, 601.0]),
            Passed::Gate(1)
        );
        assert_eq!(drive(&gates, &mut progress, &[999.0, 1.0]), Passed::Lap(1));
        assert_eq!((progress.laps, progress.next), (1, 0));

        // A second lap that leaves the gate at 600 m out is no lap.
        assert_eq!(
            drive(&gates, &mut progress, &[249.0, 251.0]),
            Passed::Gate(0)
        );
        assert_eq!(drive(&gates, &mut progress, &[999.0, 1.0]), Passed::Nothing);
        assert_eq!(progress.laps, 1);
    }

    #[test]
    fn req_asset_039_backwards_beside_the_road_and_put_back_pass_nothing() {
        let (gates, mut progress) = (gates(), Progress::default());
        assert_eq!(
            drive(&gates, &mut progress, &[251.0, 249.0]),
            Passed::Nothing
        );
        // Beside the road, or high over it.
        gates.step(&mut progress, 249.0, true, 5.0);
        assert_eq!(
            gates.step(&mut progress, 251.0, false, 5.0),
            Passed::Nothing
        );
        // Put on the road 100 m before, then found 100 m further in one step.
        assert_eq!(
            drive(&gates, &mut progress, &[200.0, 300.0]),
            Passed::Nothing
        );
        assert_eq!(progress.next, 0);
    }

    #[test]
    fn req_asset_039_an_open_road_ends_its_one_lap_at_its_last_gate() {
        let gates = Gates::new(vec![100.0, 420.0], None);
        let mut progress = Progress::default();
        assert_eq!(
            drive(&gates, &mut progress, &[99.0, 101.0]),
            Passed::Gate(0)
        );
        assert_eq!(
            drive(&gates, &mut progress, &[419.0, 420.5]),
            Passed::Lap(1)
        );
        assert_eq!((gates.len(), gates.is_empty()), (2, false));
    }
}
