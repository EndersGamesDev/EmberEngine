//! JSON report values returned by the Heap browser lab.

use serde::Serialize;

use crate::signature::EqualWorkSignature;

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct StepFact {
    pub requested_draws: u32,
    pub delivered_draws: u32,
    pub requested_distinct_resources: u32,
    pub delivered_distinct_resources: u32,
    pub repeated_resource_draws: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub traditional_frame_bytes: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub heap_frame_bytes: u64,
    pub arithmetic: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct LabFacts {
    pub adapter_name: String,
    pub backend: String,
    pub max_texture_dimension_2d: u32,
    pub max_texture_array_layers: u32,
    pub max_uniform_buffer_binding_size: u32,
    pub rgba32f_usages: String,
    pub timestamp_query_exposed: bool,
    pub timestamp_query_used: bool,
    pub heap_side: u16,
    pub heap_layers: u16,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub data_heap_bytes: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub image_heap_bytes: u64,
    pub descriptor_capacity: u32,
    pub permanently_missing_descriptors: u32,
    pub benchmark_a_data_descriptors: u32,
    pub delivered_material_capacity: u32,
    pub max_draws_per_instance_buffer: u32,
    pub free_descriptor_count: u32,
    pub data_free_buddy_blocks: u32,
    pub image_free_buddy_blocks: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub scene_setup_cpu_to_gpu_bytes: u64,
    pub benchmark_a_workload: String,
    pub benchmark_b_workload: String,
    pub completion: &'static str,
    pub generation_validation: &'static str,
    pub steps: Vec<StepFact>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct DrawReport {
    /// browser-session generation stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
        )
    )]
    pub generation: u64,
    pub mode: &'static str,
    pub requested_draws: u32,
    pub delivered_draws: u32,
    pub requested_distinct_resources: u32,
    pub delivered_distinct_resources: u32,
    pub repeated_resource_draws: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub per_frame_cpu_to_gpu_bytes: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub scene_setup_cpu_to_gpu_bytes: u64,
    pub wall_arithmetic: String,
    pub timing_status: &'static str,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct Measurement {
    /// browser-session generation stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
        )
    )]
    pub generation: u64,
    pub benchmark: &'static str,
    pub mode: &'static str,
    pub repeats: u32,
    pub elapsed_ms: f64,
    pub normalized_ms: f64,
    pub per_draw_microseconds: Option<f64>,
    pub requested_draws: Option<u32>,
    pub delivered_draws: Option<u32>,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub per_frame_cpu_to_gpu_bytes: u64,
    pub timing_method: &'static str,
    pub gpu_timestamp_ms: Option<f64>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Clone, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct SelectionReport {
    /// browser-session generation stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
        )
    )]
    pub generation: u64,
    pub mode: &'static str,
    pub requested_step: u32,
    pub requested_axes: [u32; 5],
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub requested_copies: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub requested_edges: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub delivered_copies: u64,
    pub delivered_edges: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub submitted_indices: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub ideal_vertex_invocations: u64,
    pub compute_passes: u32,
    pub copy_commands: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub gpu_copy_bytes: u64,
    pub per_frame_cpu_to_gpu_bytes: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub logical_output_bytes: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub reserved_output_bytes: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub scratch_bytes: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub layer_slot_bytes: u64,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub layer_allocation_bytes: u64,
    pub policy: u32,
    pub limiting_term: String,
    pub wall_arithmetic: String,
    pub equal_work_signature: Option<EqualWorkSignature>,
    pub timing_status: &'static str,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct InitReport {
    pub adapter: String,
    pub backend: String,
    pub webgl_only: bool,
    pub heap_side: u16,
    pub heap_layers: u16,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub heap_bytes: u64,
    pub scratch_layers: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub scratch_bytes: u64,
    pub descriptor_capacity: u32,
    pub span_capacity: u32,
    pub handle_capacity: u32,
    pub header_stride: u32,
    pub max_texture_dimension_2d: u32,
    pub max_texture_array_layers: u32,
    pub max_uniform_buffer_binding_size: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub configured_layer_byte_budget: u64,
    pub timestamp_query_exposed: bool,
    pub timestamp_query_used: bool,
    pub completion_poll_limit: u32,
    pub output_path: &'static str,
    pub completion: &'static str,
    pub initial: SelectionReport,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct FrameReport {
    /// browser-session generation stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
        )
    )]
    pub generation: u64,
    pub mode: &'static str,
    pub delivered_edges: u32,
    pub per_frame_cpu_to_gpu_bytes: u32,
    pub compute_passes: u32,
    pub copy_commands: u32,
    /// WebGL2 bounded workload stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
        )
    )]
    pub gpu_copy_bytes: u64,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct BatchReport {
    /// browser-session generation stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
        )
    )]
    pub generation: u64,
    pub mode: &'static str,
    pub repeats: u32,
    pub elapsed_ms: f64,
    pub normalized_ms: f64,
    pub fence_polls: u32,
    pub fence_wait_ms: f64,
    pub microseconds_per_edge: Option<f64>,
    pub delivered_edges: u32,
    pub per_frame_cpu_to_gpu_bytes: u32,
    pub timing_method: &'static str,
    pub gpu_timestamp_ms: Option<f64>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct ConformanceReport {
    /// browser-session generation stays below 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
        )
    )]
    pub generation: u64,
    pub requested_step: u32,
    pub requested_axes: [u32; 5],
    pub policy: u32,
    pub mode_c_delivered_edges: u32,
    pub layer_delivered_edges: u32,
    pub counts_match: bool,
    pub signatures_match: bool,
    pub numeric: NumericComparison,
    pub image_step: u32,
    pub image_edges: u32,
    pub image: ImageComparison,
    pub status: &'static str,
    pub timing_qualified: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Debug, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct CaseResult {
    pub name: &'static str,
    pub status: &'static str,
    pub detail: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct SpikeReport {
    pub adapter: String,
    pub backend: String,
    pub header_stride: u32,
    pub source: [u32; 3],
    pub destination: [u32; 3],
    pub expected: [f32; 4],
    pub cases: Vec<CaseResult>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct NumericComparison {
    pub sampled_indices: Vec<u32>,
    pub compared_records: u32,
    pub compared_components: u32,
    pub exact_components: u32,
    pub mismatched_components: u32,
    pub tolerance: f32,
    pub max_abs_error: f32,
    pub pass: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct ImageComparison {
    pub width: u32,
    pub height: u32,
    pub compared_pixels: u32,
    pub mismatched_pixels: u32,
    pub mode_c_checksum: String,
    pub layer_checksum: String,
    pub pass: bool,
}
