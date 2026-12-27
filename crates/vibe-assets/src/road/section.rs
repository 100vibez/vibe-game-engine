//! The section of a road: what a cut across it looks like (REQ-ASSET-038).

/// What a point of a section is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The centre line.
    Centre,
    /// The left edge of the paved width.
    LeftEdge,
    /// The right edge of the paved width.
    RightEdge,
}

/// A point of a section. It moves with the width of the road when it is measured from an
/// edge: a rail stays at the edge where the road gets wider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionPoint {
    /// What it is measured from.
    pub anchor: Anchor,
    /// How far out from there, in metres, along the surface of the road: away from the
    /// centre for an edge, to the right for the centre.
    pub out: f64,
    /// How far over the surface of the road, in metres.
    pub up: f64,
}

impl SectionPoint {
    /// A point measured from the centre line: `right` metres to its right.
    #[must_use]
    pub fn centre(right: f64, up: f64) -> Self {
        Self {
            anchor: Anchor::Centre,
            out: right,
            up,
        }
    }

    /// A point measured from the left edge: `out` metres further to the left.
    #[must_use]
    pub fn left(out: f64, up: f64) -> Self {
        Self {
            anchor: Anchor::LeftEdge,
            out,
            up,
        }
    }

    /// A point measured from the right edge: `out` metres further to the right.
    #[must_use]
    pub fn right(out: f64, up: f64) -> Self {
        Self {
            anchor: Anchor::RightEdge,
            out,
            up,
        }
    }

    /// Where the point is across a road of a width: to the right of the centre, and up.
    #[must_use]
    pub fn across(&self, width: f64) -> (f64, f64) {
        let right = match self.anchor {
            Anchor::Centre => self.out,
            Anchor::LeftEdge => -width * 0.5 - self.out,
            Anchor::RightEdge => width * 0.5 + self.out,
        };
        (right, self.up)
    }
}

/// One band of a section: the deck, a strip of grass beside it, a rail.
///
/// Its points are joined by straight lines and swept along the road into a surface. The
/// surface faces up where its points go from left to right, as seen along the road. So a
/// wall at the right edge that faces the road goes from its foot to its top, and one at the
/// left edge from its top to its foot.
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    /// The points across the road, two or more.
    pub points: Vec<SectionPoint>,
    /// The kind of surface, for what stands or drives on it (`SurfaceKind` of the
    /// physics).
    pub surface: u8,
    /// Which material of the road it is drawn with.
    pub material: u8,
    /// Whether it is drawn.
    pub drawn: bool,
    /// Whether bodies and wheels meet it.
    pub collides: bool,
    /// The part of a picture that lies across it: where on the picture its first point is
    /// and where its last one, from 0 at one side of the picture to 1 at the other.
    /// `None`: the picture lies on it in metres.
    pub picture: Option<(f64, f64)>,
}

impl Band {
    /// A band through points, of surface kind 0 and material 0, that is drawn and
    /// collides.
    #[must_use]
    pub fn new(points: Vec<SectionPoint>) -> Self {
        Self {
            points,
            surface: 0,
            material: 0,
            drawn: true,
            collides: true,
            picture: None,
        }
    }

    /// The same band with a kind of surface and a material.
    #[must_use]
    pub fn of(mut self, surface: u8, material: u8) -> Self {
        self.surface = surface;
        self.material = material;
        self
    }

    /// The same band with a part of a picture across it: its first point is at `from` and
    /// its last one at `to`, and the points between them by their way across the band. So
    /// two bands can share a picture, each with its own part, and a band that gets wider
    /// stretches its part and shows no more of the picture.
    #[must_use]
    pub fn textured(mut self, from: f64, to: f64) -> Self {
        self.picture = Some((from, to));
        self
    }

    /// The same band, not drawn: something else is drawn where it is, as the folds of a
    /// cloth over a smooth ground.
    #[must_use]
    pub fn unseen(mut self) -> Self {
        self.drawn = false;
        self
    }

    /// The same band, without collision: it is only drawn.
    #[must_use]
    pub fn untouched(mut self) -> Self {
        self.collides = false;
        self
    }
}

/// What a cut across a road looks like: its bands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Section {
    /// The bands, in any order.
    pub bands: Vec<Band>,
}

impl Section {
    /// A flat deck from edge to edge, of surface kind 0 and material 0.
    #[must_use]
    pub fn deck() -> Self {
        let points = vec![SectionPoint::left(0.0, 0.0), SectionPoint::right(0.0, 0.0)];
        Self {
            bands: vec![Band::new(points)],
        }
    }

    /// The same section with one more band.
    #[must_use]
    pub fn with(mut self, band: Band) -> Self {
        self.bands.push(band);
        self
    }
}
