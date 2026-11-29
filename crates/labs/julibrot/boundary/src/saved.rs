//! Stored Julibrot view records shared by the app and web declaration generator.

use serde::{Deserialize, Serialize};

/// One coordinate of the authoritative centre in the form a view box stores.
///
/// The limbs are the bignum's own words. A saved view keeps them rather than the binary64 mirror
/// because a view saved past the mirror's reach would otherwise come back as a different picture,
/// which is the one thing a saved view must never do.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "both"))]
pub struct SavedCoordinate {
    /// Zero for a positive value, one for a negative one.
    pub sign: u32,
    /// Binary exponent of the lowest-order limb.
    pub exponent: i32,
    /// Little-endian magnitude words; empty is exact zero.
    pub limbs: Vec<u32>,
}
/// The authoritative centre with the precision it was captured at.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "both"))]
pub struct SavedCentre {
    /// Astro-float precision the coordinates were captured at.
    pub precision_bits: u32,
    /// The four ℝ⁴ coordinates in `(z.re, z.im, c.re, c.im)` order.
    pub coords: Vec<SavedCoordinate>,
}

/// Everything a view box holds except iteration cap and palette.
///
/// The field names are the preset row's names plus the two a preset has no opinion about, so the
/// page writes a preset and a saved view into its controls through one function.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedView {
    /// Six object angles in product order.
    pub object: [f64; 6],
    /// Absolute plane origin.
    pub origin: [f64; 4],
    /// Ten ambient-camera angles in product order.
    pub camera: [f64; 10],
    /// Five-dimensional camera translation applied before perspective.
    #[serde(default)]
    pub camera_translation: [f64; 5],
    /// Observer yaw in radians.
    pub camera_yaw: f64,
    /// Observer pitch in radians.
    pub camera_pitch: f64,
    /// Escape-height amplitude.
    pub height_scale: f64,
    /// Pole of the five-to-four perspective.
    pub distance_five: f64,
    /// Pole of the four-to-three perspective.
    pub distance_four: f64,
    /// Base-two zoom exponent, which the `scale` control carries.
    pub zoom_log2: f64,
    /// The authoritative centre in its canonical encoding.
    pub centre: SavedCentre,
    /// The zoom target in its canonical encoding, or no target for centre-anchored zoom.
    #[serde(default)]
    pub target: Option<SavedCentre>,
    /// Finite mirror of the centre, for the readout only.
    ///
    /// It is never read back: loading and morphing both decode `centre`. It exists so that a box
    /// can show where it points without the page owning bignum arithmetic, and it is written
    /// beside the encoding rather than instead of it so the two can never be confused.
    pub centre_f64: [f64; 4],
}
