//! Equirectangular to cubemap conversion.
//!
//! This module provides functionality to convert equirectangular (panoramic)
//! HDR images into cubemap faces, which are more suitable for GPU environment
//! mapping and skybox rendering.

use crate::hdr::HdrImage;

/// Cubemap face indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CubeFace {
    /// Positive X (+X) face, looking right
    PosX = 0,
    /// Negative X (-X) face, looking left
    NegX = 1,
    /// Positive Y (+Y) face, looking up
    PosY = 2,
    /// Negative Y (-Y) face, looking down
    NegY = 3,
    /// Positive Z (+Z) face, looking forward
    PosZ = 4,
    /// Negative Z (-Z) face, looking backward
    NegZ = 5,
}

impl CubeFace {
    /// Returns all cube faces in order.
    #[must_use]
    pub fn all() -> [CubeFace; 6] {
        [
            CubeFace::PosX,
            CubeFace::NegX,
            CubeFace::PosY,
            CubeFace::NegY,
            CubeFace::PosZ,
            CubeFace::NegZ,
        ]
    }

    /// Returns the name of this face.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            CubeFace::PosX => "+X",
            CubeFace::NegX => "-X",
            CubeFace::PosY => "+Y",
            CubeFace::NegY => "-Y",
            CubeFace::PosZ => "+Z",
            CubeFace::NegZ => "-Z",
        }
    }
}

/// A complete cubemap with 6 faces of RGB float data.
#[derive(Debug, Clone)]
pub struct Cubemap {
    /// RGB float data for each face (`PosX`, `NegX`, `PosY`, `NegY`, `PosZ`, `NegZ`).
    /// Each face has `face_size * face_size * 3` floats.
    pub faces: [Vec<f32>; 6],

    /// Size of each face in pixels (faces are square).
    pub face_size: u32,
}

impl Cubemap {
    /// Gets the data for a specific face.
    #[must_use]
    pub fn get_face(&self, face: CubeFace) -> &[f32] {
        &self.faces[face as usize]
    }

    /// Gets mutable data for a specific face.
    pub fn get_face_mut(&mut self, face: CubeFace) -> &mut Vec<f32> {
        &mut self.faces[face as usize]
    }
}

/// Converts an equirectangular HDR image to a cubemap.
///
/// This function generates 6 cubemap faces from a panoramic equirectangular
/// image. The equirectangular image uses a cylindrical projection where:
/// - Horizontal axis maps to longitude (0 to 2*PI)
/// - Vertical axis maps to latitude (-PI/2 to PI/2)
///
/// # Arguments
///
/// * `hdr` - The source equirectangular HDR image
/// * `face_size` - The size of each cubemap face in pixels (faces are square)
///
/// # Returns
///
/// A `Cubemap` containing 6 faces of RGB float data.
///
/// # Example
///
/// ```no_run
/// use vibe_assets::hdr::HdrLoader;
/// use vibe_assets::equirect::equirect_to_cubemap;
///
/// let hdr = HdrLoader::load("environment.hdr").expect("Failed to load HDR");
/// let cubemap = equirect_to_cubemap(&hdr, 512);
///
/// // Access individual faces
/// let pos_x_face = cubemap.get_face(vibe_assets::equirect::CubeFace::PosX);
/// ```
#[must_use]
pub fn equirect_to_cubemap(hdr: &HdrImage, face_size: u32) -> Cubemap {
    let pixels_per_face = (face_size * face_size * 3) as usize;

    // Initialize all faces
    let mut faces: [Vec<f32>; 6] = [
        vec![0.0; pixels_per_face], // PosX
        vec![0.0; pixels_per_face], // NegX
        vec![0.0; pixels_per_face], // PosY
        vec![0.0; pixels_per_face], // NegY
        vec![0.0; pixels_per_face], // PosZ
        vec![0.0; pixels_per_face], // NegZ
    ];

    // Generate each face
    for face in CubeFace::all() {
        generate_face(hdr, &mut faces[face as usize], face, face_size);
    }

    Cubemap { faces, face_size }
}

/// Generates a single cubemap face from an equirectangular image.
#[allow(clippy::many_single_char_names)]
#[allow(clippy::cast_precision_loss)] // Face sizes are small enough that f32 is sufficient
fn generate_face(hdr: &HdrImage, face_data: &mut [f32], face: CubeFace, face_size: u32) {
    let face_size_f = face_size as f32;

    for y in 0..face_size {
        for x in 0..face_size {
            // Convert pixel coordinates to normalized coordinates [-1, 1]
            let u = (2.0 * x as f32 + 1.0) / face_size_f - 1.0;
            let v = (2.0 * y as f32 + 1.0) / face_size_f - 1.0;

            // Get 3D direction vector for this pixel on the cube face
            let dir = face_to_direction(face, u, v);

            // Convert direction to equirectangular UV coordinates
            let (eq_u, eq_v) = direction_to_equirect(dir);

            // Sample the HDR image
            let (r, g, b) = hdr.sample(eq_u, eq_v);

            // Store in face data
            let idx = ((y * face_size + x) * 3) as usize;
            face_data[idx] = r;
            face_data[idx + 1] = g;
            face_data[idx + 2] = b;
        }
    }
}

/// Converts a cubemap face coordinate to a 3D direction vector.
///
/// # Arguments
///
/// * `face` - The cubemap face
/// * `u` - Horizontal coordinate on the face [-1, 1]
/// * `v` - Vertical coordinate on the face [-1, 1]
///
/// # Returns
///
/// A normalized 3D direction vector (x, y, z).
fn face_to_direction(face: CubeFace, u: f32, v: f32) -> (f32, f32, f32) {
    // Note: v is negated because texture coordinates typically have Y pointing down
    // while our coordinate system has Y pointing up
    let dir = match face {
        CubeFace::PosX => (1.0, -v, -u),  // +X: looking right
        CubeFace::NegX => (-1.0, -v, u),  // -X: looking left
        CubeFace::PosY => (u, 1.0, v),    // +Y: looking up
        CubeFace::NegY => (u, -1.0, -v),  // -Y: looking down
        CubeFace::PosZ => (u, -v, 1.0),   // +Z: looking forward
        CubeFace::NegZ => (-u, -v, -1.0), // -Z: looking backward
    };

    // Normalize the direction vector
    let len = (dir.0 * dir.0 + dir.1 * dir.1 + dir.2 * dir.2).sqrt();
    (dir.0 / len, dir.1 / len, dir.2 / len)
}

/// Converts a 3D direction vector to equirectangular UV coordinates.
///
/// # Arguments
///
/// * `dir` - A 3D direction vector (x, y, z), assumed to be normalized
///
/// # Returns
///
/// UV coordinates (u, v) in the range [0, 1].
#[allow(clippy::many_single_char_names)]
fn direction_to_equirect(dir: (f32, f32, f32)) -> (f32, f32) {
    let (x, y, z) = dir;

    // Calculate spherical coordinates
    // phi: azimuthal angle (longitude), 0 to 2*PI
    // theta: polar angle (latitude), 0 to PI
    let phi = z.atan2(x);
    let theta = y.asin();

    // Convert to UV coordinates
    // U: 0.0 = left edge (-PI), 1.0 = right edge (PI)
    // V: 0.0 = top (PI/2), 1.0 = bottom (-PI/2)
    let u = 0.5 + phi / (2.0 * std::f32::consts::PI);
    let v = 0.5 - theta / std::f32::consts::PI;

    (u, v)
}

/// Converts a 3D direction vector to equirectangular UV coordinates.
///
/// This is a public helper function for external use.
///
/// # Arguments
///
/// * `x` - X component of the direction vector
/// * `y` - Y component of the direction vector
/// * `z` - Z component of the direction vector
///
/// # Returns
///
/// UV coordinates (u, v) in the range [0, 1].
#[must_use]
pub fn direction_to_uv(x: f32, y: f32, z: f32) -> (f32, f32) {
    // Normalize
    let len = (x * x + y * y + z * z).sqrt();
    let dir = (x / len, y / len, z / len);
    direction_to_equirect(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cube_face_all() {
        let faces = CubeFace::all();
        assert_eq!(faces.len(), 6);
        assert_eq!(faces[0], CubeFace::PosX);
        assert_eq!(faces[5], CubeFace::NegZ);
    }

    #[test]
    fn test_cube_face_name() {
        assert_eq!(CubeFace::PosX.name(), "+X");
        assert_eq!(CubeFace::NegX.name(), "-X");
        assert_eq!(CubeFace::PosY.name(), "+Y");
        assert_eq!(CubeFace::NegY.name(), "-Y");
        assert_eq!(CubeFace::PosZ.name(), "+Z");
        assert_eq!(CubeFace::NegZ.name(), "-Z");
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn test_face_to_direction_normalized() {
        // All directions should be normalized (length = 1)
        for face in CubeFace::all() {
            for u in [-1.0, 0.0, 1.0] {
                for v in [-1.0, 0.0, 1.0] {
                    let (x, y, z) = face_to_direction(face, u, v);
                    let len = (x * x + y * y + z * z).sqrt();
                    assert!(
                        (len - 1.0).abs() < 0.0001,
                        "Direction for {face:?} at ({u}, {v}) is not normalized: len = {len}",
                    );
                }
            }
        }
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn test_face_to_direction_centers() {
        // Test center of each face (u=0, v=0)
        let eps = 0.0001;

        let (x, y, z) = face_to_direction(CubeFace::PosX, 0.0, 0.0);
        assert!((x - 1.0).abs() < eps && y.abs() < eps && z.abs() < eps);

        let (x, y, z) = face_to_direction(CubeFace::NegX, 0.0, 0.0);
        assert!((x + 1.0).abs() < eps && y.abs() < eps && z.abs() < eps);

        let (x, y, z) = face_to_direction(CubeFace::PosY, 0.0, 0.0);
        assert!(x.abs() < eps && (y - 1.0).abs() < eps && z.abs() < eps);

        let (x, y, z) = face_to_direction(CubeFace::NegY, 0.0, 0.0);
        assert!(x.abs() < eps && (y + 1.0).abs() < eps && z.abs() < eps);

        let (x, y, z) = face_to_direction(CubeFace::PosZ, 0.0, 0.0);
        assert!(x.abs() < eps && y.abs() < eps && (z - 1.0).abs() < eps);

        let (x, y, z) = face_to_direction(CubeFace::NegZ, 0.0, 0.0);
        assert!(x.abs() < eps && y.abs() < eps && (z + 1.0).abs() < eps);
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn test_direction_to_equirect() {
        // Test cardinal directions
        // The mapping uses: u = 0.5 + atan2(z, x) / (2*PI)
        //                   v = 0.5 - asin(y) / PI
        let eps = 0.01;

        // Looking at +X (right): atan2(0, 1) = 0, so u = 0.5
        let (u, _) = direction_to_equirect((1.0, 0.0, 0.0));
        assert!(
            (u - 0.5).abs() < eps,
            "Looking +X: u = {u} (expected ~0.5)",
        );

        // Looking at -X (left): atan2(0, -1) = PI, so u = 0.5 + 0.5 = 1.0 (or 0.0)
        let (u, _) = direction_to_equirect((-1.0, 0.0, 0.0));
        // u will be either close to 0 or 1 (wrapping)
        assert!(
            u < eps || (u - 1.0).abs() < eps,
            "Looking -X: u = {u} (expected ~0 or ~1)",
        );

        // Looking at +Z (forward): atan2(1, 0) = PI/2, so u = 0.5 + 0.25 = 0.75
        let (u, _) = direction_to_equirect((0.0, 0.0, 1.0));
        assert!(
            (u - 0.75).abs() < eps,
            "Looking +Z: u = {u} (expected ~0.75)",
        );

        // Looking at -Z (backward): atan2(-1, 0) = -PI/2, so u = 0.5 - 0.25 = 0.25
        let (u, _) = direction_to_equirect((0.0, 0.0, -1.0));
        assert!(
            (u - 0.25).abs() < eps,
            "Looking -Z: u = {u} (expected ~0.25)",
        );

        // Looking up (+Y): asin(1) = PI/2, so v = 0.5 - 0.5 = 0
        let (_, v) = direction_to_equirect((0.0, 1.0, 0.0));
        assert!(v < eps, "Looking +Y: v = {v} (expected ~0)");

        // Looking down (-Y): asin(-1) = -PI/2, so v = 0.5 + 0.5 = 1
        let (_, v) = direction_to_equirect((0.0, -1.0, 0.0));
        assert!((v - 1.0).abs() < eps, "Looking -Y: v = {v} (expected ~1)");

        // Looking at horizon: v should be around 0.5
        let (_, v) = direction_to_equirect((1.0, 0.0, 0.0));
        assert!((v - 0.5).abs() < eps, "Horizon: v = {v} (expected ~0.5)");
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn test_direction_to_uv() {
        // Test the public helper
        // Looking at +X: atan2(0, 1) = 0, so u = 0.5
        let (u, v) = direction_to_uv(1.0, 0.0, 0.0);
        assert!((u - 0.5).abs() < 0.01);
        assert!((v - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_equirect_to_cubemap_dimensions() {
        // Create a small test HDR image
        let width = 4;
        let height = 2;
        let data = vec![0.5; (width * height * 3) as usize];
        let hdr = HdrImage::new(width, height, data);

        let face_size = 4;
        let cubemap = equirect_to_cubemap(&hdr, face_size);

        assert_eq!(cubemap.face_size, face_size);
        assert_eq!(cubemap.faces.len(), 6);

        for (i, face) in cubemap.faces.iter().enumerate() {
            let expected_len = (face_size * face_size * 3) as usize;
            assert_eq!(
                face.len(),
                expected_len,
                "Face {i} has wrong size: {} (expected {expected_len})",
                face.len(),
            );
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn test_cubemap_get_face() {
        let faces = [
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
            vec![1.0, 1.0, 0.0],
            vec![0.0, 1.0, 1.0],
            vec![1.0, 0.0, 1.0],
        ];

        let cubemap = Cubemap {
            faces,
            face_size: 1,
        };

        assert_eq!(cubemap.get_face(CubeFace::PosX)[0], 1.0);
        assert_eq!(cubemap.get_face(CubeFace::NegX)[1], 1.0);
        assert_eq!(cubemap.get_face(CubeFace::PosY)[2], 1.0);
    }

    #[test]
    fn test_equirect_to_cubemap_solid_color() {
        // Create a solid color HDR image
        let width = 8;
        let height = 4;
        let data = vec![0.7; (width * height * 3) as usize];
        let hdr = HdrImage::new(width, height, data);

        let face_size = 2;
        let cubemap = equirect_to_cubemap(&hdr, face_size);

        // All pixels should be approximately the same color
        for face in CubeFace::all() {
            let face_data = cubemap.get_face(face);
            for chunk in face_data.chunks(3) {
                assert!(
                    (chunk[0] - 0.7).abs() < 0.1,
                    "Face {face:?} R channel off: {}",
                    chunk[0]
                );
                assert!(
                    (chunk[1] - 0.7).abs() < 0.1,
                    "Face {face:?} G channel off: {}",
                    chunk[1]
                );
                assert!(
                    (chunk[2] - 0.7).abs() < 0.1,
                    "Face {face:?} B channel off: {}",
                    chunk[2]
                );
            }
        }
    }
}
