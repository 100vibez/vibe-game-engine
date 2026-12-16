//! How fast a number field changes while it is dragged (REQ-EDITOR-272, ADR-0128): by a
//! share of the size of its value, so that a fog density of 0.01 and an illuminance of
//! 100 000 lux both change by about one percent per point; by a fixed amount for an angle,
//! a logarithmic unit and a part of a range; ten times faster with Ctrl (⌘ on macOS) and ten
//! times slower with Shift.

use std::ops::RangeInclusive;

/// The share of its size by which a drag of one point changes a number: a hundredth.
pub(super) const SHARE: f64 = 0.01;
/// The size under which a real number drags as if it were this big, unless it started a
/// drag smaller or its type's default is smaller: one of its unit.
pub(super) const LEAST: f64 = 1.0;
/// The size under which a whole number drags as if it were this big: a quarter per point.
const LEAST_WHOLE: f64 = 25.0;
/// The change of an angle in degrees per point.
pub(super) const DEGREES_PER_POINT: f64 = 0.5;
/// The change of an exposure value per point: a stop in 20 points.
const EV_PER_POINT: f64 = 0.05;
/// How much faster a drag is with Ctrl (⌘ on macOS) and slower with Shift.
pub(super) const MODIFIER: f64 = 10.0;

/// The units that the component types give (ADR-0040) whose fields drag at a fixed rate.
const DEGREES: &str = "°";
const RADIANS: &str = "rad";
const EV100: &str = "EV100";

/// How a drag changes a number field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rate {
    /// A real number: [`SHARE`] of its size per point. Its size is taken as `least` at
    /// least when a drag starts at zero, and as the size at the start otherwise, but never
    /// above [`LEAST`].
    Real { least: f64 },
    /// A whole number: [`SHARE`] of its size per point, and a quarter at least.
    Whole,
    /// The same change per point at every value.
    Fixed(f64),
}

impl Rate {
    /// A real number whose type says nothing of its size.
    pub(super) const REAL: Self = Self::Real { least: LEAST };
    /// An angle in degrees.
    pub(super) const DEGREES: Self = Self::Fixed(DEGREES_PER_POINT);

    /// A number that can be set from the start to the end of `range`: a hundredth of the
    /// range per point, so that the whole range is a drag of 100 points.
    pub(super) fn across(range: &RangeInclusive<f64>) -> Self {
        Self::Fixed((range.end() - range.start()) * SHARE)
    }

    /// The rate of a field of a component by what its type gives: the `unit` of the field
    /// and the size of its `default` (the largest of a vector's).
    pub(super) fn of_field(unit: Option<&str>, default: Option<f64>, whole: bool) -> Self {
        match unit {
            Some(DEGREES) => Self::DEGREES,
            Some(RADIANS) => Self::Fixed(DEGREES_PER_POINT.to_radians()),
            Some(EV100) => Self::Fixed(EV_PER_POINT),
            _ if whole => Self::Whole,
            _ => {
                let least = default
                    .map(f64::abs)
                    .filter(|size| size.is_finite() && *size > 0.0)
                    .map_or(LEAST, |size| size.min(LEAST));
                Self::Real { least }
            }
        }
    }

    /// The least size of a drag that starts at `size`.
    pub(super) fn least(self, size: f64) -> f64 {
        match self {
            Self::Real { .. } if size.is_finite() && size != 0.0 => size.abs().min(LEAST),
            Self::Real { least } => least,
            Self::Whole => LEAST_WHOLE,
            Self::Fixed(_) => 0.0,
        }
    }

    /// The change per point of a drag, without modifiers, of a number of `size` in a drag
    /// whose least size is `least`.
    pub(super) fn per_point(self, size: f64, least: f64) -> f64 {
        match self {
            Self::Fixed(speed) => speed,
            Self::Real { .. } | Self::Whole => {
                let size = if size.is_finite() { size.abs() } else { 0.0 };
                SHARE * size.max(least)
            }
        }
    }
}

/// Whether a drag goes [`MODIFIER`] times faster: Ctrl (⌘ on macOS) alone is held.
pub(super) fn is_fast(modifiers: egui::Modifiers) -> bool {
    modifiers.command && !modifiers.shift
}

/// What a drag's change per point is multiplied by with `modifiers`: [`MODIFIER`] with Ctrl
/// (⌘ on macOS), its inverse with Shift alone, as egui's number field does, and one with
/// neither or both.
pub(super) fn factor(modifiers: egui::Modifiers) -> f64 {
    if modifiers.shift_only() {
        1.0 / MODIFIER
    } else if is_fast(modifiers) {
        MODIFIER
    } else {
        1.0
    }
}

/// The change per point, without modifiers, of the field `id` whose number has `size` this
/// frame, `dragged` or not. The least size of a drag is kept from its first frame, so that
/// a number that passes zero keeps the speed with which the drag started.
pub(super) fn per_point(ui: &egui::Ui, id: egui::Id, rate: Rate, size: f64, dragged: bool) -> f64 {
    let key = id.with("least size of the drag");
    let kept: Option<f64> = ui.data(|data| data.get_temp(key));
    let least = match (dragged, kept) {
        (true, Some(least)) => least,
        (true, None) => {
            let least = rate.least(size);
            ui.data_mut(|data| data.insert_temp(key, least));
            least
        }
        (false, kept) => {
            if kept.is_some() {
                ui.data_mut(|data| data.remove::<f64>(key));
            }
            rate.least(size)
        }
    };
    rate.per_point(size, least)
}

#[cfg(test)]
mod tests {
    use super::{factor, Rate, LEAST, MODIFIER};

    fn speed(rate: Rate, size: f64) -> f64 {
        rate.per_point(size, rate.least(size))
    }

    #[test]
    fn req_editor_272_a_real_number_drags_by_a_share_of_its_size() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(close(speed(Rate::REAL, 100_000.0), 1000.0));
        assert!(close(speed(Rate::REAL, -250.0), 2.5));
        // A small number drags as finely as its size.
        assert!(close(speed(Rate::REAL, 0.01), 0.0001));
        // Zero drags as at one of its unit, or at its type's default when that is smaller.
        assert!(close(speed(Rate::REAL, 0.0), 0.01));
        let fog = Rate::of_field(Some("/m"), Some(0.01), false);
        assert!(close(speed(fog, 0.0), 0.0001));
        let sun = Rate::of_field(Some("lux"), Some(100_000.0), false);
        assert!(close(speed(sun, 0.0), 0.01));
        // Passing zero, a drag keeps its least size: that of its start, at most one.
        assert!(close(
            Rate::REAL.per_point(0.0, Rate::REAL.least(0.3)),
            0.003
        ));
        assert!(close(
            Rate::REAL.per_point(0.0, Rate::REAL.least(50.0)),
            0.01
        ));
        assert!(close(speed(Rate::REAL, f64::NAN), LEAST / 100.0));
    }

    #[test]
    fn req_editor_272_whole_numbers_angles_and_ranges() {
        assert_eq!(speed(Rate::Whole, 3.0), 0.25);
        assert_eq!(speed(Rate::Whole, 10_000.0), 100.0);
        assert_eq!(
            speed(Rate::of_field(Some("°"), Some(0.0), false), 360.0),
            0.5
        );
        let radians = speed(Rate::of_field(Some("rad"), None, false), 3.0);
        assert!((radians - 0.5_f64.to_radians()).abs() < 1e-12);
        assert_eq!(
            speed(Rate::of_field(Some("EV100"), None, false), 15.0),
            0.05
        );
        assert_eq!(speed(Rate::across(&(0.0..=1.0)), 0.5), 0.01);
        assert_eq!(Rate::of_field(None, None, true), Rate::Whole);
    }

    #[test]
    fn req_editor_272_modifiers() {
        let shift = egui::Modifiers::SHIFT;
        let command = egui::Modifiers::COMMAND;
        assert_eq!(factor(egui::Modifiers::NONE), 1.0);
        assert_eq!(factor(shift), 1.0 / MODIFIER);
        assert_eq!(factor(command), MODIFIER);
        assert_eq!(factor(shift | command), 1.0);
        assert_eq!(factor(egui::Modifiers::ALT), 1.0);
    }
}
