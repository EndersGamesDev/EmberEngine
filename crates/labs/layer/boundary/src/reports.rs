//! JSON report values returned by the layer lab's browser functions.

use serde::Serialize;

use crate::capability::{CapabilityFacts, Grid1DLimit};

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct DemoFacts {
    pub adapter: String,
    pub backend: String,
    pub vertices: u32,
    pub edges: u32,
    pub derived_edge_length: f64,
    pub cap_circumradius: f64,
    pub base_vertex_grid: (u32, u32),
    pub base_edge_grid: (u32, u32),
    pub pose_limit: Grid1DLimit,
    pub steps: Vec<StepCapacity>,
    pub per_frame_cpu_to_gpu_bytes_when_delivered: u32,
    pub hue_mapping: &'static str,
    pub projection_validity: &'static str,
    pub completion: &'static str,
    pub capabilities: CapabilityFacts,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Clone, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct StepCapacity {
    pub step: u32,
    pub axes: [u32; 5],
    /// The fixed lattice ladder ends below the JavaScript safe integer ceiling.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed-ladder copies"
        )
    )]
    pub copies: u64,
    /// At most 3,000 edges per copy on the fixed 47-by-45-by-45-by-45-by-45 ladder.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed-ladder edges"
        )
    )]
    pub requested_edges: u64,
    /// The square side is no larger than the requested edge count.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed-ladder side"
        )
    )]
    pub output_side: u64,
    /// Two 16-byte slots for the fixed ladder remain below the safe integer ceiling.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed-ladder bytes"
        )
    )]
    pub output_bytes: u64,
    pub fifth_range: f64,
    pub arithmetically_deliverable: bool,
    pub refusal: Option<String>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct StepReport {
    pub requested_step: u32,
    pub requested_axes: [u32; 5],
    /// Requested edges use the same fixed lattice ladder as `StepCapacity`.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed-ladder edges"
        )
    )]
    pub requested_edges: u64,
    /// Delivered edges cannot exceed requested edges.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed-ladder edges"
        )
    )]
    pub delivered_edges: u64,
    pub shown_step: u32,
    pub shown_axes: [u32; 5],
    /// Shown edges are bounded by the device's u32 edge address space.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(wide = "precise", bound = "0..=4,294,967,295 shown edges")
    )]
    pub shown_edges: u64,
    /// Each submitted edge produces one instance, within the u32 address space.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(wide = "precise", bound = "0..=4,294,967,295 instances")
    )]
    pub instances: u64,
    pub draw_calls: u32,
    pub compute_passes: u32,
    pub per_frame_cpu_to_gpu_bytes: u32,
    pub output_grid: Option<(u32, u32)>,
    /// Two 16-byte slots for the fixed ladder remain below the safe integer ceiling.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 fixed-ladder bytes"
        )
    )]
    pub output_bytes: u64,
    pub visible: &'static str,
    pub refusal: Option<String>,
}
