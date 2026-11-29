//! Stable data reported by the Heap/Layer equal-work comparison.

use serde::Serialize;

/// Stable equality gate required before Mode C versus layer timing is publishable.
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct EqualWorkSignature {
    /// Hash of the exact shared author kernel bytes.
    #[cfg_attr(not(target_arch = "wasm32"), boundary(wide = "exact"))]
    pub kernel_hash: u64,
    /// Hash of sampled CPU edge-pose f32 bits.
    #[cfg_attr(not(target_arch = "wasm32"), boundary(wide = "exact"))]
    pub pose_hash: u64,
    /// Hash of the common 36-index box sequence.
    #[cfg_attr(not(target_arch = "wasm32"), boundary(wide = "exact"))]
    pub index_hash: u64,
    /// Submitted edges represented by the signature.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed lattice submitted edges"
        )
    )]
    pub submitted_edges: u64,
}
