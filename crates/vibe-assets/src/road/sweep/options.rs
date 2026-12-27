//! How a section is swept along a road (REQ-ASSET-040).

/// How a section is swept along a road: how far apart its rows are, how long a picture is
/// along the road, and how wide its lanes are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweepOptions {
    /// How far apart the rows of what is drawn are, in metres.
    pub drawn_spacing: f64,
    /// How far apart the rows of the ground are, in metres. The same on every machine.
    pub ground_spacing: f64,
    /// The metres of road that one repeat of a picture covers.
    pub picture_length: f64,
    /// The most that a lane is wide, in metres. `None`: a band has no lanes, and one quad
    /// goes from each of its points to the next.
    pub lane_width: Option<f64>,
}

impl SweepOptions {
    /// The width of a lane when nothing else is asked, in metres.
    pub const LANE: f64 = 1.0;

    /// Rows at these spacings, a picture that lies on the road in metres, and lanes of a
    /// metre.
    #[must_use]
    pub fn new(drawn_spacing: f64, ground_spacing: f64) -> Self {
        Self {
            drawn_spacing,
            ground_spacing,
            picture_length: 1.0,
            lane_width: Some(Self::LANE),
        }
    }

    /// The same, with lanes no wider than `width` metres. About as wide as the rows of the
    /// ground are long is a good width: narrower lanes cost triangles and gain little.
    #[must_use]
    pub fn with_lanes(mut self, width: f64) -> Self {
        self.lane_width = Some(width);
        self
    }

    /// The same, without lanes. For a road that is straight and whose bank does not change:
    /// there a quad from edge to edge is flat, and lanes only cost triangles.
    #[must_use]
    pub fn without_lanes(mut self) -> Self {
        self.lane_width = None;
        self
    }

    /// The same, with a picture that repeats every `metres` of road.
    /// [`Road::picture_length_near`](super::super::Road::picture_length_near) gives a length
    /// that fits a closed road a whole number of times.
    #[must_use]
    pub fn with_picture_every(mut self, metres: f64) -> Self {
        self.picture_length = metres;
        self
    }
}
