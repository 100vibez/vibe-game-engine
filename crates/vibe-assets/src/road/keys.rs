//! A number that changes along a road, given at some stations (REQ-ASSET-037).

/// A number along a road, as the bank or the width: given at some stations, and between
/// two of them on the straight line from one value to the other.
///
/// Before the first key and after the last one an open road has the value of that key. A
/// closed road goes on from its last key to its first one, around the start.
#[derive(Debug, Clone, PartialEq)]
pub struct Keys {
    /// Station and value, by station.
    keys: Vec<(f64, f64)>,
}

impl Keys {
    /// The same value at every station.
    #[must_use]
    pub fn constant(value: f64) -> Self {
        Self {
            keys: vec![(0.0, value)],
        }
    }

    /// The values at the stations given. `None` without a key, and for a station or a
    /// value that is not a number.
    #[must_use]
    pub fn new(mut keys: Vec<(f64, f64)>) -> Option<Self> {
        let is_number = |key: &(f64, f64)| key.0.is_finite() && key.1.is_finite();
        if keys.is_empty() || !keys.iter().all(is_number) {
            return None;
        }
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some(Self { keys })
    }

    /// The value at a station of an open road.
    #[must_use]
    pub fn at(&self, station: f64) -> f64 {
        let after = self.keys.partition_point(|key| key.0 <= station);
        let last = self.keys.len() - 1;
        if after == 0 {
            return self.keys[0].1;
        }
        if after > last {
            return self.keys[last].1;
        }
        between(self.keys[after - 1], self.keys[after], station)
    }

    /// The value at a station of a closed road of a length. The station is taken around
    /// the road into that length first.
    #[must_use]
    pub fn around(&self, station: f64, length: f64) -> f64 {
        let station = station.rem_euclid(length);
        let after = self.keys.partition_point(|key| key.0 <= station);
        let last = self.keys.len() - 1;
        let (first, end) = (self.keys[0], self.keys[last]);
        if after == 0 {
            return between((end.0 - length, end.1), first, station);
        }
        if after > last {
            return between(end, (first.0 + length, first.1), station);
        }
        between(self.keys[after - 1], self.keys[after], station)
    }
}

/// The value at a station on the straight line between two keys.
fn between(from: (f64, f64), to: (f64, f64), station: f64) -> f64 {
    let way = to.0 - from.0;
    if way <= 0.0 {
        return from.1;
    }
    from.1 + (to.1 - from.1) * ((station - from.0) / way)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Keys {
        Keys::new(vec![(30.0, 5.0), (10.0, 1.0), (20.0, 3.0)]).expect("three keys")
    }

    #[test]
    fn req_asset_037_between_two_keys_the_value_is_on_their_line() {
        let keys = keys();
        assert_eq!(keys.at(10.0), 1.0);
        assert_eq!(keys.at(15.0), 2.0);
        assert_eq!(keys.at(27.5), 4.5);
    }

    #[test]
    fn req_asset_037_an_open_road_keeps_the_value_of_its_end_keys() {
        let keys = keys();
        assert_eq!(keys.at(-4.0), 1.0);
        assert_eq!(keys.at(99.0), 5.0);
        assert_eq!(Keys::constant(7.0).at(123.0), 7.0);
    }

    #[test]
    fn req_asset_037_a_closed_road_goes_from_its_last_key_to_its_first() {
        let keys = keys();
        // 100 m around: from 5 at 30 m to 1 at 110 m, 80 m further.
        assert_eq!(keys.around(70.0, 100.0), 3.0);
        assert_eq!(keys.around(0.0, 100.0), 1.5);
        assert_eq!(keys.around(115.0, 100.0), 2.0);
        assert_eq!(keys.around(-85.0, 100.0), 2.0);
    }

    #[test]
    fn req_asset_037_keys_need_numbers() {
        assert_eq!(Keys::new(Vec::new()), None);
        assert_eq!(Keys::new(vec![(0.0, f64::NAN)]), None);
    }
}
