//! Stable name for a progressive refinement level.

use serde::Serialize;

/// Stable JSON name for a progressive-refinement level.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub enum TimingLevel {
    /// Coarse feedback level.
    Preview,
    /// Half-extent intermediate level.
    Interactive,
    /// Full delivered extent and cap.
    Final,
}
