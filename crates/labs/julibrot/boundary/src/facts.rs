//! Owned descriptions of Julibrot JSON sent to browser scripts.
//! These stand in for borrowed or custom-serialized live types until the shared derive supports them.

use crate::saved::SavedCentre;
use crate::timing::TimingLevel;

/// The flat JSON emitted by `SavedView::to_page_json` and accepted by `from_page_json`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "both"))]
#[serde(deny_unknown_fields)]
pub struct PageSavedViewWire {
    origin: [f64; 4],
    camera_yaw: f64,
    camera_pitch: f64,
    height_scale: f64,
    distance_five: f64,
    distance_four: f64,
    zoom_log2: f64,
    centre: SavedCentre,
    target: Option<SavedCentre>,
    centre_f64: [f64; 4],
    o12: f64,
    o13: f64,
    o14: f64,
    o23: f64,
    o24: f64,
    o34: f64,
    q12: f64,
    q13: f64,
    q14: f64,
    q23: f64,
    q24: f64,
    q34: f64,
    q15: f64,
    q25: f64,
    q35: f64,
    q45: f64,
    t1: f64,
    t2: f64,
    t3: f64,
    t4: f64,
    t5: f64,
}
/// The JSON object returned by `app_frame_capture_json`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_field_names)] // Preserve the real JSON field names.
pub struct FrameCaptureWire {
    frame_capture_supported: bool,
    frame_capture_status: String,
    frame_capture_route: String,
    frame_capture_copy_route: Option<String>,
    /// `frame_capture_scene_id` stays a number because checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    frame_capture_scene_id: Option<u64>,
    frame_capture_pending: bool,
    frame_capture_ready: bool,
    frame_capture_width: u32,
    frame_capture_height: u32,
    frame_capture_refusal: Option<String>,
    frame_capture_presentation: Option<PresentationLedgerEntryWire>,
    frame_capture_current: Option<bool>,
}

/// Owned wire description for the serialized `WorkerPageFacts` shape.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
#[serde(deny_unknown_fields)]
pub struct WorkerPageFactsWire {
    /// `epoch` stays a number because one browser-session event per increment; 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
        )
    )]
    epoch: u64,
    last_applied_generation: u32,
    last_ack_generation: u32,
    orbit_queue_depth: u32,
    shutdown_queue_depth: u32,
    credit_us: u32,
    last_compute_us: u32,
    last_overfeed_us: u32,
    applied_count: u32,
    stale_count: u32,
    cancelled_count: u32,
    allocation_events: u32,
    request_buffers_owned_main: u32,
    orbit_buffers_owned_main: u32,
    mode: u32,
}

/// Dispatch that supplied a grid in the presented scene.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
#[serde(deny_unknown_fields)]
pub struct SceneSampleWire {
    generation: u32,
    centre_revision: u32,
    zoom_log2: f64,
    mode: String,
    level: String,
    extent: [u32; 2],
    precision_mode: String,
    sampled_cap: u32,
    scene_cap: u32,
    orbit_generation: Option<u32>,
    orbit_length: Option<u32>,
    bound_length: Option<u32>,
    precision_bits: Option<u32>,
    verification: Option<String>,
    consumed_word_error_ulps: Option<u32>,
    precision_escalations: Option<u32>,
}

/// Owned wire description for the serialized `PresentationLedgerEntry` shape.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
#[serde(deny_unknown_fields)]
pub struct PresentationLedgerEntryWire {
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    warp_id: u64,
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    refresh_id: u64,
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    request_revision: Option<u64>,
    requested_zoom_log2: f64,
    palette_id: u32,
    surface_extent: [u32; 2],
    destination_extent: [u32; 2],
    warp_policy: String,
    source_extent: Option<[u32; 2]>,
    source_zoom_log2: Option<f64>,
    source_policy: Option<String>,
    scene_cap: Option<u32>,
    main: Option<SceneSampleWire>,
    backdrop: Option<SceneSampleWire>,
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    backdrop_scene_id: Option<u64>,
    edge_on: bool,
    source_lattice: Option<[u32; 2]>,
    destination_lattice: Option<[u32; 2]>,
    attempted_source: Option<[u32; 2]>,
    attempted_destination: Option<[u32; 2]>,
    exposure: Option<f64>,
    max_error_px: Option<f64>,
    p95_error_px: Option<f64>,
    refusal: Option<String>,
    lattice_refusal: Option<String>,
    fallback: Option<String>,
    hold_basis_u: Option<[f32; 4]>,
    hold_basis_v: Option<[f32; 4]>,
    hold_origin: Option<[f64; 4]>,
    hold_generation: Option<u32>,
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    held_since_scene_id: Option<u64>,
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "relative monotonic clock, 2^53 microseconds exceeds 285 years"
        )
    )]
    present_us: Option<u64>,
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "relative monotonic clock, 2^53 microseconds exceeds 285 years"
        )
    )]
    stale_since_us: Option<u64>,
    stale_at_present_ms: Option<f64>,
    /// `scene_id` stays a number because checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    scene_id: Option<u64>,
    level: Option<String>,
    warp_kind: String,
    requested_centre_px: Option<[f64; 2]>,
    anchor_px: Option<[f64; 2]>,
}

/// Owned wire description for the serialized `LevelTimingRecord` shape.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
#[serde(deny_unknown_fields)]
pub struct LevelTimingRecordWire {
    edit: u32,
    level: TimingLevel,
    /// `dispatch_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    dispatch_us: Option<u64>,
    /// `scene_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    scene_us: Option<u64>,
    /// `warp_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    warp_us: Option<u64>,
    /// `scene_callback_observation_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    scene_callback_observation_us: Option<u64>,
    /// `warp_callback_observation_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    warp_callback_observation_us: Option<u64>,
    /// `worker_reference_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    worker_reference_us: Option<u64>,
    /// `worker_generation_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    worker_generation_us: Option<u64>,
    /// `credit_wait_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    credit_wait_us: Option<u64>,
    /// `request_transfer_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    request_transfer_us: Option<u64>,
    /// `worker_round_trip_callback_observation_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    worker_round_trip_callback_observation_us: Option<u64>,
    /// `acceptance_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    acceptance_us: Option<u64>,
    /// `reference_upload_us` stays a number because one measured interval; 2^53 microseconds exceeds 285 years.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one measured interval; 2^53 microseconds exceeds 285 years"
        )
    )]
    reference_upload_us: Option<u64>,
    discarded: bool,
}

/// Owned wire description for the serialized `PageFacts` shape.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)] // Preserve the real JSON field names and representations.
pub struct PageFactsWire {
    abi_version: u32,
    adapter_name: String,
    backend: String,
    rgba32f_renderable: bool,
    requested_width: u32,
    requested_height: u32,
    delivered_width: Option<u32>,
    delivered_height: Option<u32>,
    requested_iteration_cap: u32,
    delivered_iteration_cap: Option<u32>,
    requested_zoom_log2: f64,
    presented_zoom_log2: Option<f64>,
    reference_zoom_log2: Option<f64>,
    zoom_digits_f64: f64,
    depth_digits: u32,
    precision_floor_digits: Option<u32>,
    precision_working_digits: Option<u32>,
    requested_precision_bits: Option<u32>,
    delivered_precision_bits: Option<u32>,
    orbit_length: Option<u32>,
    orbit_generation: Option<u32>,
    reference_verification: Option<String>,
    consumed_word_error_ulps: Option<u32>,
    reference_precision_escalations: Option<u32>,
    /// `owner_epoch` stays a number because one browser-session event per increment; 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
        )
    )]
    owner_epoch: u64,
    centre_revision: u32,
    centre_from_reference_px: [f64; 2],
    reference_shift_px: [f64; 2],
    scale_mantissa: Option<f32>,
    scale_exponent: Option<i32>,
    kernel_mode: Option<String>,
    refinement_level: Option<String>,
    refinement_pending: bool,
    picture_finished: bool,
    presentation_current: bool,
    stale_age_ms: Option<f64>,
    scene_mode: String,
    scene_update_pending: bool,
    /// `draft_skipped_count` stays a number because one browser-session event per increment; 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
        )
    )]
    draft_skipped_count: u64,
    sampled_reference_requests: u32,
    sampled_reference_rounds: u32,
    sampled_reference_discards: u32,
    sampled_reference_refusal: Option<String>,
    scene_refusal_reason: Option<String>,
    last_draft_skip_reason: Option<String>,
    extent_divisor: Option<u32>,
    active_pixels: Option<u32>,
    /// `worst_case_pixel_iterations` stays a number because u32 active pixels times the page cap of 4096, below 2^44.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "u32 active pixels times the page cap of 4096, below 2^44"
        )
    )]
    worst_case_pixel_iterations: Option<u64>,
    kernel_page_passes: Option<u32>,
    scratch_copy_commands: Option<u32>,
    /// `scratch_copy_bytes` stays a number because u32 grid records times 16 bytes per record, below 2^36.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "u32 grid records times 16 bytes per record, below 2^36"
        )
    )]
    scratch_copy_bytes: Option<u64>,
    /// `logical_heap_bytes` stays a number because u32 grid records times 16 bytes per record, below 2^36.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "u32 grid records times 16 bytes per record, below 2^36"
        )
    )]
    logical_heap_bytes: Option<u64>,
    /// `reserved_heap_bytes` stays a number because u32 grid records times 16 bytes per record, below 2^36.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "u32 grid records times 16 bytes per record, below 2^36"
        )
    )]
    reserved_heap_bytes: Option<u64>,
    /// `scratch_bytes` stays a number because one GPU buffer constrained by the device buffer limit, below 2^53 bytes.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one GPU buffer constrained by the device buffer limit, below 2^53 bytes"
        )
    )]
    scratch_bytes: Option<u64>,
    hot_write_bytes: Option<u32>,
    scene_uniform_write_bytes: Option<u32>,
    texture_reallocations: Option<u32>,
    rebase_count_sum: String,
    rebase_count_max: String,
    glitch_pixel_count: Option<u32>,
    worker_facts: Option<WorkerPageFactsWire>,
    worker_compute_us: Option<u32>,
    worker_credit_us: Option<u32>,
    worker_overfeed_us: Option<u32>,
    worker_allocation_events: Option<u32>,
    request_buffers_owned_main: Option<u32>,
    orbit_buffers_owned_main: Option<u32>,
    worker_request_depth: u32,
    outstanding_reference_count: u32,
    outstanding_reference_generation: Option<u32>,
    navigation_pending_depth: u32,
    refresh_status: String,
    transient_fence_refusals: u32,
    last_transient_refusal: Option<String>,
    presented_view_stale: bool,
    loop_stopped_reason: Option<String>,
    palette_id: u32,
    object_angles: [f64; 6],
    plane_theta_1: f64,
    plane_theta_2: f64,
    plane_origin: [f64; 4],
    target_plane: [f64; 4],
    view_theta_1: f64,
    view_theta_2: f64,
    camera_angles: [f64; 10],
    camera_translation: [f64; 5],
    camera_yaw: f64,
    camera_pitch: f64,
    height_scale: f64,
    distance_five: f64,
    distance_four: f64,
    surface_uncovered_fraction: Option<f64>,
    scene_apron_scale: Option<f64>,
    scene_backdrop_scale: Option<f64>,
    scene_backdrop_extent: Option<[u32; 2]>,
    relief_clipped_fraction: Option<f64>,
    /// `horizon_pixels` stays a number because one active grid with a u32 pixel count, below 2^32.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one active grid with a u32 pixel count, below 2^32"
        )
    )]
    horizon_pixels: u64,
    horizon_fraction: f64,
    /// `uncertain_pixels` stays a number because one active grid with a u32 pixel count, below 2^32.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one active grid with a u32 pixel count, below 2^32"
        )
    )]
    uncertain_pixels: u64,
    uncertain_fraction: f64,
    edge_on: bool,
    map_condition_number: f64,
    /// `completed_scene_id` stays a number because checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    completed_scene_id: Option<u64>,
    /// `in_flight_scene_id` stays a number because checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    in_flight_scene_id: Option<u64>,
    /// `warp_source_scene_id` stays a number because checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    warp_source_scene_id: Option<u64>,
    /// `presented_scene_id` stays a number because checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
        )
    )]
    presented_scene_id: Option<u64>,
    reprojected_per_scene: Option<u32>,
    /// `relief_redraw_count` stays a number because one browser-session event per increment; 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
        )
    )]
    relief_redraw_count: u64,
    /// `warp_hold_count` stays a number because one browser-session event per increment; 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
        )
    )]
    warp_hold_count: u64,
    /// `refreshes_without_scene` stays a number because one browser-session event per increment; 1000 per second need 285000 years to reach 2^53.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
        )
    )]
    refreshes_without_scene: u64,
    chart_residual: Option<f64>,
    warp_max_error_px: Option<f64>,
    warp_p95_error_px: Option<f64>,
    warp_exposed_fraction: Option<f64>,
    warp_kind: String,
    warp_refusal_reason: Option<String>,
    presentation_ledger: Vec<PresentationLedgerEntryWire>,
    scene_wall_ms: Option<f64>,
    scene_fence_wait_ms: Option<f64>,
    scene_callback_observation_wall_ms: Option<f64>,
    scene_fence_callback_observation_wait_ms: Option<f64>,
    scene_polls: Option<u32>,
    warp_wall_ms: Option<f64>,
    warp_fence_wait_ms: Option<f64>,
    warp_callback_observation_wall_ms: Option<f64>,
    warp_fence_callback_observation_wait_ms: Option<f64>,
    warp_polls: Option<u32>,
    warmup_label: Option<String>,
    second_frame_policy: Option<String>,
    timer_quantum_ms: Option<f64>,
    device_walls: Vec<String>,
    app_policies: Vec<String>,
    limiting_term: Option<String>,
    /// `wasm_bundle_bytes` stays a number because one published bundle artifact, below the browser safe resource length of 2^53 bytes.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one published bundle artifact, below the browser safe resource length of 2^53 bytes"
        )
    )]
    wasm_bundle_bytes: Option<u64>,
    /// `javascript_bundle_bytes` stays a number because one published bundle artifact, below the browser safe resource length of 2^53 bytes.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "one published bundle artifact, below the browser safe resource length of 2^53 bytes"
        )
    )]
    javascript_bundle_bytes: Option<u64>,
    wasm_instance_count: u32,
    timing_status: String,
    precision_mode: String,
    completed_scene_precision_policy: Option<String>,
    scene_precision_mode: Option<String>,
    warp_precision_mode: Option<String>,
    level_timings: Vec<LevelTimingRecordWire>,
    draft_pixels_discarded: Option<u32>,
    /// `draft_iterations_discarded` stays a number because u32 active pixels times the page cap of 4096, below 2^44.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "u32 active pixels times the page cap of 4096, below 2^44"
        )
    )]
    draft_iterations_discarded: Option<u64>,
}

/// Boundary descriptions consumed by the web generator.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub const fn boundary_descriptions() -> &'static [&'static ember_boundary::Description] {
    ember_boundary::boundary_descriptions![
        PageSavedViewWire,
        FrameCaptureWire,
        WorkerPageFactsWire,
        SceneSampleWire,
        PresentationLedgerEntryWire,
        LevelTimingRecordWire,
        PageFactsWire,
        SavedCentre,
        crate::saved::SavedCoordinate,
        TimingLevel,
    ]
}
