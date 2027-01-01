//! Honest requested, delivered, measured, unavailable, and replay-only page facts.

use ember_julibrot_kernels::KernelMode;
use ember_julibrot_kernels::RefinementLevel;
#[cfg(target_arch = "wasm32")]
use ember_julibrot_math::{precision_for, scaled_pixel_scale};
use ember_julibrot_present::{
    LatticePair, PresentationLedger, PresentationLedgerEntry, SampleClass, SubmissionMeasurement,
    WarpRefusalReason,
};
use std::fmt;
use std::sync::Arc;

use serde::ser::{SerializeSeq, SerializeStruct};
use serde::{Serialize, Serializer};

#[cfg(target_arch = "wasm32")]
use crate::{App, FramePolicy};
use crate::{JULIBROT_ABI_VERSION, LevelTimingLedger};

#[cfg(target_arch = "wasm32")]
const DEVICE_WALLS: &[&str] = &["WebGL2", "EXT_color_buffer_float", "RGBA32F usages"];
#[cfg(target_arch = "wasm32")]
const APP_POLICIES: &[&str] = &[
    "shallow/deep switch zoom_log2=14",
    "iteration cap=4096",
    "worker credit=250000us/s",
];

/// Shared fact text cloned without allocating during a refresh.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct String(Arc<str>);

impl Serialize for String {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

/// One planner refusal serialized as its stable human-readable fact string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpRefusalFact(WarpRefusalReason);

impl Serialize for WarpRefusalFact {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(&self.0)
    }
}

/// Borrowed oldest-to-newest view of the presenter's fixed-capacity position ledger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentationLedgerFacts<'a>(&'a PresentationLedger);

impl Serialize for PresentationLedgerFacts<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut sequence = serializer.serialize_seq(None)?;
        for entry in self.0.iter() {
            sequence.serialize_element(&PresentationLedgerEntryFacts(entry))?;
        }
        sequence.end()
    }
}

#[derive(Serialize)]
struct SampleFacts {
    generation: u32,
    centre_revision: u32,
    zoom_log2: f64,
    mode: &'static str,
    level: &'static str,
    extent: [u32; 2],
    precision_mode: &'static str,
    sampled_cap: u32,
    scene_cap: u32,
    orbit_generation: Option<u32>,
    orbit_length: Option<u32>,
    bound_length: Option<u32>,
    precision_bits: Option<u32>,
    verification: Option<&'static str>,
    consumed_word_error_ulps: Option<u32>,
    precision_escalations: Option<u32>,
}

impl From<&ember_julibrot_present::SceneSample> for SampleFacts {
    fn from(sample: &ember_julibrot_present::SceneSample) -> Self {
        Self {
            generation: sample.generation,
            centre_revision: sample.centre_revision,
            zoom_log2: sample.zoom_log2,
            mode: kernel_mode(sample.mode),
            level: refinement_level(sample.level),
            extent: sample.extent,
            precision_mode: sample.precision_mode,
            sampled_cap: sample.sampled_cap,
            scene_cap: sample.scene_cap,
            orbit_generation: sample.orbit_generation,
            orbit_length: sample.orbit_length,
            bound_length: sample.bound_length,
            precision_bits: sample.reference.map(|reference| reference.precision_bits),
            verification: sample.reference.map(|reference| reference.verification),
            consumed_word_error_ulps: sample
                .reference
                .and_then(|reference| reference.consumed_word_error_ulps),
            precision_escalations: sample
                .reference
                .map(|reference| reference.precision_escalations),
        }
    }
}

/// Convert a monotonic interval into milliseconds if both readings are usable.
pub fn observed_age_ms(since: Option<u64>, now: Option<u64>) -> Option<f64> {
    let age = now?.checked_sub(since?)?;
    // The browser clock is relative to this window's performance origin.
    #[allow(clippy::cast_precision_loss)]
    Some(age as f64 / 1000.0)
}

/// Shared serialization of one displayed or captured entry.
pub struct PresentationLedgerEntryFacts<'a>(pub &'a PresentationLedgerEntry);

impl Serialize for PresentationLedgerEntryFacts<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("PresentationLedgerEntry", 39)?;
        let d = &self.0.details;
        state.serialize_field("warp_id", &d.warp_id)?;
        state.serialize_field("refresh_id", &d.refresh_id)?;
        state.serialize_field("request_revision", &d.request_revision)?;
        state.serialize_field("requested_zoom_log2", &d.requested_zoom_log2)?;
        state.serialize_field("palette_id", &d.palette_id)?;
        state.serialize_field("surface_extent", &d.surface_extent)?;
        state.serialize_field("destination_extent", &d.destination_extent)?;
        state.serialize_field("warp_policy", &d.warp_policy)?;
        state.serialize_field("source_extent", &d.source_extent)?;
        state.serialize_field("source_zoom_log2", &d.source_zoom_log2)?;
        state.serialize_field("source_policy", &d.source_policy)?;
        state.serialize_field("scene_cap", &d.scene_cap)?;
        state.serialize_field("main", &d.samples.main.as_ref().map(SampleFacts::from))?;
        state.serialize_field(
            "backdrop",
            &d.samples
                .backdrop
                .as_ref()
                .map(|(_, sample)| SampleFacts::from(sample)),
        )?;
        state.serialize_field("backdrop_scene_id", &d.samples.backdrop.map(|(id, _)| id))?;
        state.serialize_field("edge_on", &d.edge_on)?;
        state.serialize_field("source_lattice", &d.lattice.map(LatticePair::source))?;
        state.serialize_field(
            "destination_lattice",
            &d.lattice.map(LatticePair::destination),
        )?;
        state.serialize_field(
            "attempted_source",
            &d.attempt.rejected_lattice.map(LatticePair::source),
        )?;
        state.serialize_field(
            "attempted_destination",
            &d.attempt.rejected_lattice.map(LatticePair::destination),
        )?;
        state.serialize_field("exposure", &d.attempt.exposure)?;
        state.serialize_field("max_error_px", &d.attempt.max_error_px)?;
        state.serialize_field("p95_error_px", &d.attempt.p95_error_px)?;
        state.serialize_field("refusal", &d.attempt.refusal.map(WarpRefusalFact))?;
        state.serialize_field("lattice_refusal", &d.attempt.lattice_refusal)?;
        state.serialize_field("fallback", &d.attempt.fallback)?;
        state.serialize_field("hold_basis_u", &d.hold.map(|h| h.plane.basis_u))?;
        state.serialize_field("hold_basis_v", &d.hold.map(|h| h.plane.basis_v))?;
        state.serialize_field("hold_origin", &d.hold.map(|h| h.plane_origin_f64))?;
        state.serialize_field("hold_generation", &d.hold.map(|h| h.main_generation))?;
        state.serialize_field("held_since_scene_id", &d.held_since_scene_id)?;
        state.serialize_field("present_us", &d.present_us)?;
        state.serialize_field("stale_since_us", &d.stale_since_us)?;
        state.serialize_field(
            "stale_at_present_ms",
            &observed_age_ms(d.stale_since_us, d.present_us),
        )?;
        state.serialize_field("scene_id", &self.0.scene_id)?;
        state.serialize_field("level", &self.0.level.map(refinement_level))?;
        state.serialize_field("warp_kind", &self.0.warp_kind.as_str())?;
        state.serialize_field("requested_centre_px", &self.0.requested_centre_px)?;
        state.serialize_field("anchor_px", &self.0.anchor_px)?;
        state.end()
    }
}

/// Capacity term serialized with the same text as the former allocated string.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LimitingTerm {
    extent_divisor: u32,
}

impl fmt::Display for LimitingTerm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "live heap/header capacity divisor {}",
            self.extent_divisor
        )
    }
}

impl Serialize for LimitingTerm {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

/// Allocation-free worker overlay object with the worker JSON field order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct WorkerPageFacts {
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

/// Complete overlay snapshot. Absent delivered values serialize as `null`.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // Preserve the real published fact fields.
pub struct PageFacts<'a> {
    pub abi_version: u32,
    pub adapter_name: &'a str,
    pub backend: &'a str,
    pub rgba32f_renderable: bool,
    pub requested_width: u32,
    pub requested_height: u32,
    pub delivered_width: Option<u32>,
    pub delivered_height: Option<u32>,
    pub requested_iteration_cap: u32,
    pub delivered_iteration_cap: Option<u32>,
    pub requested_zoom_log2: f64,
    pub presented_zoom_log2: Option<f64>,
    pub reference_zoom_log2: Option<f64>,
    pub zoom_digits_f64: f64,
    pub depth_digits: u32,
    pub precision_floor_digits: Option<u32>,
    pub precision_working_digits: Option<u32>,
    pub requested_precision_bits: Option<u32>,
    pub delivered_precision_bits: Option<u32>,
    pub orbit_length: Option<u32>,
    pub orbit_generation: Option<u32>,
    pub reference_verification: Option<&'static str>,
    pub consumed_word_error_ulps: Option<u32>,
    pub reference_precision_escalations: Option<u32>,
    pub owner_epoch: u64,
    pub centre_revision: u32,
    pub centre_from_reference_px: [f64; 2],
    pub reference_shift_px: [f64; 2],
    pub scale_mantissa: Option<f32>,
    pub scale_exponent: Option<i32>,
    pub kernel_mode: Option<&'static str>,
    pub refinement_level: Option<&'static str>,
    pub refinement_pending: bool,
    /// Whether the picture on the canvas is finished AND is the picture the controls now ask for.
    ///
    /// The delivered refinement level is a property of the last completed scene and survives a
    /// control move, so a caller reading the level and the pending flags alone reads the previous
    /// picture's finished state. This is the composed answer, published once so that everyone
    /// asking "is it done" asks the same question.
    pub picture_finished: bool,
    /// The last placement matches the active request, independently of refinement.
    pub presentation_current: bool,
    /// Lower bound from the first observed stale picture, in milliseconds.
    pub stale_age_ms: Option<f64>,
    pub scene_mode: &'static str,
    pub scene_update_pending: bool,
    pub draft_skipped_count: u64,
    /// Reference requests the census candidate drove for the current accepted navigation.
    pub sampled_reference_requests: u32,
    /// Accepted census references, each of which resumed the refinement ladder once.
    pub sampled_reference_rounds: u32,
    /// Census arrivals discarded for not lengthening the accepted reference orbit.
    pub sampled_reference_discards: u32,
    /// Why the last census correction bought nothing, while the short reference still serves.
    pub sampled_reference_refusal: Option<&'static str>,
    /// Why the refinement ladder stood down without delivering the requested view.
    pub scene_refusal_reason: Option<&'static str>,
    pub last_draft_skip_reason: Option<&'static str>,
    pub extent_divisor: Option<u32>,
    pub active_pixels: Option<u32>,
    pub worst_case_pixel_iterations: Option<u64>,
    pub kernel_page_passes: Option<u32>,
    pub scratch_copy_commands: Option<u32>,
    pub scratch_copy_bytes: Option<u64>,
    pub logical_heap_bytes: Option<u64>,
    pub reserved_heap_bytes: Option<u64>,
    pub scratch_bytes: Option<u64>,
    pub hot_write_bytes: Option<u32>,
    pub scene_uniform_write_bytes: Option<u32>,
    pub texture_reallocations: Option<u32>,
    pub rebase_count_sum: &'static str,
    pub rebase_count_max: &'static str,
    pub glitch_pixel_count: Option<u32>,
    pub worker_facts: Option<WorkerPageFacts>,
    pub worker_compute_us: Option<u32>,
    pub worker_credit_us: Option<u32>,
    pub worker_overfeed_us: Option<u32>,
    pub worker_allocation_events: Option<u32>,
    pub request_buffers_owned_main: Option<u32>,
    pub orbit_buffers_owned_main: Option<u32>,
    pub worker_request_depth: u32,
    pub outstanding_reference_count: u32,
    pub outstanding_reference_generation: Option<u32>,
    pub navigation_pending_depth: u32,
    pub refresh_status: &'static str,
    pub transient_fence_refusals: u32,
    pub last_transient_refusal: Option<String>,
    pub presented_view_stale: bool,
    pub loop_stopped_reason: Option<String>,
    pub palette_id: u32,
    pub object_angles: [f64; 6],
    pub plane_theta_1: f64,
    pub plane_theta_2: f64,
    pub plane_origin: [f64; 4],
    pub target_plane: [f64; 4],
    pub view_theta_1: f64,
    pub view_theta_2: f64,
    pub camera_angles: [f64; 10],
    pub camera_translation: [f64; 5],
    pub camera_yaw: f64,
    pub camera_pitch: f64,
    pub height_scale: f64,
    pub distance_five: f64,
    pub distance_four: f64,
    /// Share of the interior footprint census the lifted mesh cannot reach after its apron.
    pub surface_uncovered_fraction: Option<f64>,
    /// Raster-selected sampling overscan request, as a multiple of the frame extent.
    pub scene_apron_scale: Option<f64>,
    /// Applied sampling overscan of the coarse backdrop; absent when none is requested or ready.
    pub scene_backdrop_scale: Option<f64>,
    /// Coarse backdrop record extent; absent when none is requested or ready.
    pub scene_backdrop_extent: Option<[u32; 2]>,
    /// Share of the bounded relief census clamped at the five-dimensional near limit.
    pub relief_clipped_fraction: Option<f64>,
    pub horizon_pixels: u64,
    pub horizon_fraction: f64,
    pub uncertain_pixels: u64,
    pub uncertain_fraction: f64,
    pub edge_on: bool,
    pub map_condition_number: f64,
    pub completed_scene_id: Option<u64>,
    pub in_flight_scene_id: Option<u64>,
    pub warp_source_scene_id: Option<u64>,
    /// The scene the image now on the canvas was warped from, as opposed to the one last submitted.
    pub presented_scene_id: Option<u64>,
    pub reprojected_per_scene: Option<u32>,
    pub relief_redraw_count: u64,
    pub warp_hold_count: u64,
    pub refreshes_without_scene: u64,
    pub chart_residual: Option<f64>,
    pub warp_max_error_px: Option<f64>,
    pub warp_p95_error_px: Option<f64>,
    pub warp_exposed_fraction: Option<f64>,
    pub warp_kind: &'static str,
    pub warp_refusal_reason: Option<WarpRefusalFact>,
    pub presentation_ledger: PresentationLedgerFacts<'a>,
    pub scene_wall_ms: Option<f64>,
    pub scene_fence_wait_ms: Option<f64>,
    pub scene_callback_observation_wall_ms: Option<f64>,
    pub scene_fence_callback_observation_wait_ms: Option<f64>,
    pub scene_polls: Option<u32>,
    /// Submission-to-completion wall for the latest warp, including callback observation delay.
    pub warp_wall_ms: Option<f64>,
    /// Portion of that wall spent from the first fence poll through callback observation.
    pub warp_fence_wait_ms: Option<f64>,
    pub warp_callback_observation_wall_ms: Option<f64>,
    pub warp_fence_callback_observation_wait_ms: Option<f64>,
    pub warp_polls: Option<u32>,
    pub warmup_label: Option<&'static str>,
    pub second_frame_policy: Option<&'static str>,
    pub timer_quantum_ms: Option<f64>,
    pub device_walls: &'static [&'static str],
    pub app_policies: &'static [&'static str],
    pub limiting_term: Option<LimitingTerm>,
    pub wasm_bundle_bytes: Option<u64>,
    pub javascript_bundle_bytes: Option<u64>,
    pub wasm_instance_count: u32,
    pub timing_status: &'static str,
    pub precision_mode: &'static str,
    pub completed_scene_precision_policy: Option<&'static str>,
    pub scene_precision_mode: Option<&'static str>,
    pub warp_precision_mode: Option<&'static str>,
    pub level_timings: &'a LevelTimingLedger,
    pub draft_pixels_discarded: Option<u32>,
    pub draft_iterations_discarded: Option<u64>,
}

#[cfg(target_arch = "wasm32")]
impl<'a> PageFacts<'a> {
    /// Builds a snapshot without inventing any delivered or browser measurement.
    #[must_use]
    pub fn snapshot(app: &'a App) -> Self {
        let requested = app.viewer().requested();
        let viewer = app.viewer().owner().snapshot();
        let device = app.runtime().facts();
        let precision =
            precision_for(requested.zoom_log2, device.width, requested.iteration_cap).ok();
        let scale = scaled_pixel_scale(requested.zoom_log2, device.width).ok();
        let zoom_digits_f64 = requested.zoom_log2 * core::f64::consts::LOG10_2;
        let depth_digits = ceil_nonnegative_to_u32(zoom_digits_f64);
        let footprint = app
            .viewer()
            .scene_footprint([device.width, device.height])
            .ok();
        let loop_facts = app.frame_loop();
        let present = loop_facts.present_facts_ref();
        let dispatch = loop_facts.dispatch_facts();
        let worker = loop_facts.worker_facts();
        let plan = loop_facts.plan();
        let backdrop = loop_facts.backdrop_facts(app.viewer());
        let placed = present.presentation_ledger.iter().last();
        let presentation_current = loop_facts.presentation_current(app.viewer());
        let stale_age_ms = loop_facts.stale_age_ms(app.viewer());
        Self {
            abi_version: JULIBROT_ABI_VERSION,
            adapter_name: &device.adapter_name,
            backend: &device.backend,
            rgba32f_renderable: device.rgba32f_renderable,
            requested_width: device.width,
            requested_height: device.height,
            delivered_width: nonzero(present.delivered_width),
            delivered_height: nonzero(present.delivered_height),
            requested_iteration_cap: requested.iteration_cap,
            delivered_iteration_cap: present.iteration_cap,
            requested_zoom_log2: requested.zoom_log2,
            presented_zoom_log2: loop_facts.last_presented_zoom_log2(),
            reference_zoom_log2: loop_facts.accepted_reference_zoom_log2(),
            zoom_digits_f64,
            depth_digits,
            precision_floor_digits: precision.map(|plan| plan.floor_digits),
            precision_working_digits: precision.map(|plan| plan.working_digits),
            requested_precision_bits: precision.map(|plan| plan.requested_bits),
            delivered_precision_bits: nonzero(viewer.main.precision_bits),
            orbit_length: nonzero(viewer.main.orbit_length),
            orbit_generation: nonzero(viewer.main.generation_applied),
            reference_verification: loop_facts.accepted_reference_verification(),
            consumed_word_error_ulps: loop_facts.accepted_reference_consumed_word_error_ulps(),
            reference_precision_escalations: loop_facts.accepted_reference_precision_escalations(),
            owner_epoch: viewer.epoch,
            centre_revision: viewer.main.centre_revision,
            centre_from_reference_px: viewer.hot.centre_from_reference_px,
            reference_shift_px: viewer.main.reference_shift_px,
            scale_mantissa: scale.map(|value| value.mantissa),
            scale_exponent: scale.map(|value| value.exponent),
            kernel_mode: dispatch.map(|facts| kernel_mode(facts.mode)),
            refinement_level: present.delivered_level.map(refinement_level),
            refinement_pending: loop_facts.refinement_pending(),
            presentation_current,
            stale_age_ms,
            picture_finished: crate::PictureState {
                refinement_pending: loop_facts.refinement_pending(),
                scene_update_pending: loop_facts.scene_update_pending(),
                scene_in_flight: present.in_flight_scene_id.is_some(),
                presented_view_stale: !presentation_current,
                presented_scene_is_completed: present.completed_scene_id.is_some()
                    && loop_facts.presented_scene_id() == present.completed_scene_id,
                warp_holds_stale: matches!(
                    placed.map(|entry| entry.warp_kind),
                    Some(ember_julibrot_present::WarpKind::HoldStale)
                ),
            }
            .finished(),
            scene_mode: loop_facts.scene_mode().as_str(),
            scene_update_pending: loop_facts.scene_update_pending(),
            draft_skipped_count: loop_facts.draft_skipped_count(),
            sampled_reference_requests: loop_facts.sampled_reference_requests(),
            sampled_reference_rounds: loop_facts.sampled_reference_rounds(),
            sampled_reference_discards: loop_facts.sampled_reference_discards(),
            sampled_reference_refusal: loop_facts.sampled_reference_refusal(),
            scene_refusal_reason: loop_facts.scene_refusal_reason(),
            last_draft_skip_reason: loop_facts.last_draft_skip_reason(),
            extent_divisor: Some(plan.extent_divisor),
            active_pixels: dispatch.map(|facts| facts.active_pixels),
            worst_case_pixel_iterations: dispatch.map(|facts| facts.worst_case_pixel_iterations),
            kernel_page_passes: dispatch.map(|facts| facts.page_passes),
            scratch_copy_commands: dispatch.map(|facts| facts.copy_commands),
            scratch_copy_bytes: dispatch.map(|facts| facts.gpu_copy_bytes),
            logical_heap_bytes: dispatch.map(|facts| facts.logical_heap_bytes),
            reserved_heap_bytes: dispatch.map(|facts| facts.reserved_heap_bytes),
            scratch_bytes: dispatch.map(|facts| facts.scratch_bytes),
            hot_write_bytes: Some(ember_julibrot_present::HOT_PAYLOAD_BYTES),
            scene_uniform_write_bytes: Some(ember_julibrot_present::SCENE_PAYLOAD_BYTES),
            texture_reallocations: Some(present.texture_reallocations),
            rebase_count_sum: "unavailable",
            rebase_count_max: "unavailable",
            glitch_pixel_count: present.glitch_pixel_count,
            worker_facts: Some(worker_page_facts(worker)),
            worker_compute_us: nonzero(worker.last_compute_us),
            worker_credit_us: Some(worker.credit_us),
            worker_overfeed_us: Some(worker.last_overfeed_us),
            worker_allocation_events: Some(worker.allocation_events),
            request_buffers_owned_main: Some(worker.request_buffers_owned_main),
            orbit_buffers_owned_main: Some(worker.orbit_buffers_owned_main),
            worker_request_depth: loop_facts.worker_request_depth(),
            outstanding_reference_count: loop_facts.outstanding_reference_count(),
            outstanding_reference_generation: loop_facts.outstanding_reference_generation(),
            navigation_pending_depth: app.viewer().owner().navigation_pending_depth(),
            refresh_status: loop_facts.last_status().name(),
            transient_fence_refusals: loop_facts.transient_refusals(),
            last_transient_refusal: loop_facts.last_transient_text().map(String),
            presented_view_stale: loop_facts.presented_view_is_stale(app.viewer()),
            loop_stopped_reason: loop_facts.stopped_text().map(String),
            palette_id: requested.palette as u32,
            object_angles: requested.object_angles.as_array(),
            plane_theta_1: requested.object_angles.rho_13,
            plane_theta_2: requested.object_angles.rho_24,
            plane_origin: requested.plane_origin,
            target_plane: app.viewer().navigation_centre_f64(),
            view_theta_1: requested.view.camera[0],
            view_theta_2: requested.view.camera[8],
            camera_angles: requested.view.camera,
            camera_translation: requested.view.camera_translation,
            camera_yaw: requested.view.camera_yaw,
            camera_pitch: requested.view.camera_pitch,
            height_scale: requested.view.height_scale,
            distance_five: requested.view.distance_five,
            distance_four: requested.view.distance_four,
            surface_uncovered_fraction: footprint.map(|value| value.uncovered_fraction),
            scene_apron_scale: footprint.map(|value| value.apron_scale),
            scene_backdrop_scale: backdrop.map(|value| value.0),
            scene_backdrop_extent: backdrop.map(|value| value.1),
            relief_clipped_fraction: footprint.map(|value| value.relief_clipped_fraction),
            horizon_pixels: loop_facts.horizon_pixels(),
            horizon_fraction: loop_facts.horizon_fraction(),
            uncertain_pixels: loop_facts.uncertain_pixels(),
            uncertain_fraction: loop_facts.uncertain_fraction(),
            edge_on: loop_facts.edge_on(),
            map_condition_number: loop_facts.map_condition_number(),
            completed_scene_id: present.completed_scene_id,
            in_flight_scene_id: present.in_flight_scene_id,
            warp_source_scene_id: loop_facts.last_warp_source(),
            presented_scene_id: loop_facts.presented_scene_id(),
            reprojected_per_scene: present.reprojected_per_scene,
            relief_redraw_count: present.relief_redraw_count,
            warp_hold_count: present.warp_hold_count,
            refreshes_without_scene: present.refreshes_without_scene,
            chart_residual: present.chart_residual,
            warp_max_error_px: present.warp_max_error_px,
            warp_p95_error_px: present.warp_p95_error_px,
            warp_exposed_fraction: present.warp_exposed_fraction,
            warp_kind: present.warp_kind.as_str(),
            warp_refusal_reason: present.warp_refusal_reason.map(WarpRefusalFact),
            presentation_ledger: PresentationLedgerFacts(&present.presentation_ledger),
            scene_wall_ms: None,
            scene_fence_wait_ms: None,
            scene_callback_observation_wall_ms: present.last_scene.map(|sample| sample.wall_ms),
            scene_fence_callback_observation_wait_ms: present
                .last_scene
                .map(|sample| sample.fence_wait_ms),
            scene_polls: present.last_scene.map(|sample| sample.polls),
            warp_wall_ms: present.last_warp.map(|sample| sample.wall_ms),
            warp_fence_wait_ms: present.last_warp.map(|sample| sample.fence_wait_ms),
            warp_callback_observation_wall_ms: present.last_warp.map(|sample| sample.wall_ms),
            warp_fence_callback_observation_wait_ms: present
                .last_warp
                .map(|sample| sample.fence_wait_ms),
            warp_polls: present.last_warp.map(|sample| sample.polls),
            warmup_label: newest_measurement(present.last_scene, present.last_warp)
                .map(|sample| sample_class(sample.sample_class)),
            second_frame_policy: frame_policy(loop_facts.frame_policy()),
            timer_quantum_ms: None,
            device_walls: DEVICE_WALLS,
            app_policies: APP_POLICIES,
            limiting_term: (plan.extent_divisor > 1).then_some(LimitingTerm {
                extent_divisor: plan.extent_divisor,
            }),
            wasm_bundle_bytes: None,
            javascript_bundle_bytes: None,
            wasm_instance_count: 2,
            timing_status: "requires visible replay",
            precision_mode: requested.precision_mode.as_str(),
            completed_scene_precision_policy: present
                .last_scene
                .map(|sample| sample.precision_mode),
            scene_precision_mode: present.last_scene.map(|sample| sample.precision_mode),
            warp_precision_mode: present.last_warp.map(|sample| sample.precision_mode),
            level_timings: loop_facts.level_timings(),
            draft_pixels_discarded: dispatch.map(|facts| facts.draft_pixels_discarded),
            draft_iterations_discarded: dispatch.map(|facts| facts.draft_iterations_discarded),
        }
    }
}

const fn kernel_mode(mode: KernelMode) -> &'static str {
    match mode {
        KernelMode::Shallow => "Shallow",
        KernelMode::Perturbation => "Perturbation",
    }
}

const fn refinement_level(level: RefinementLevel) -> &'static str {
    match level {
        RefinementLevel::Preview => "Preview",
        RefinementLevel::Interactive => "Interactive",
        RefinementLevel::Final => "Final",
    }
}

#[cfg(target_arch = "wasm32")]
const fn sample_class(class: SampleClass) -> &'static str {
    match class {
        SampleClass::ColdWarmUp => "ColdWarmUp",
        SampleClass::PolicyProbe => "PolicyProbe",
        SampleClass::Measured => "Measured",
    }
}

const fn newest_measurement(
    scene: Option<SubmissionMeasurement>,
    warp: Option<SubmissionMeasurement>,
) -> Option<SubmissionMeasurement> {
    match (scene, warp) {
        (Some(scene), Some(warp)) => {
            Some(if scene.completion_sequence >= warp.completion_sequence {
                scene
            } else {
                warp
            })
        }
        (Some(scene), None) => Some(scene),
        (None, Some(warp)) => Some(warp),
        (None, None) => None,
    }
}

#[cfg(target_arch = "wasm32")]
const fn worker_page_facts(facts: ember_julibrot_worker::WorkerFacts) -> WorkerPageFacts {
    WorkerPageFacts {
        epoch: facts.epoch,
        last_applied_generation: facts.last_applied_generation,
        last_ack_generation: facts.last_ack_generation,
        orbit_queue_depth: facts.orbit_queue_depth,
        shutdown_queue_depth: facts.shutdown_queue_depth,
        credit_us: facts.credit_us,
        last_compute_us: facts.last_compute_us,
        last_overfeed_us: facts.last_overfeed_us,
        applied_count: facts.applied_count,
        stale_count: facts.stale_count,
        cancelled_count: facts.cancelled_count,
        allocation_events: facts.allocation_events,
        request_buffers_owned_main: facts.request_buffers_owned_main,
        orbit_buffers_owned_main: facts.orbit_buffers_owned_main,
        mode: facts.mode,
    }
}

#[cfg(target_arch = "wasm32")]
const fn frame_policy(policy: FramePolicy) -> Option<&'static str> {
    match policy {
        FramePolicy::Undecided => None,
        FramePolicy::SingleFrameOnDemand => Some("SingleFrameOnDemand"),
        FramePolicy::Continuous => Some("Continuous"),
    }
}

#[cfg(target_arch = "wasm32")]
fn nonzero(value: u32) -> Option<u32> {
    (value != 0).then_some(value)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[cfg(target_arch = "wasm32")]
fn ceil_nonnegative_to_u32(value: f64) -> u32 {
    value.max(0.0).ceil().min(f64::from(u32::MAX)) as u32
}

#[cfg(test)]
mod tests {
    use ember_julibrot_present::{SubmissionKind, WarpKind};

    use super::*;

    #[test]
    #[allow(clippy::too_many_lines)] // The literal covers every published fact field.
    fn page_facts_description_round_trips_the_real_serializer() {
        let ledger = PresentationLedger::default();
        let levels = LevelTimingLedger::default();
        let actual = PageFacts {
            abi_version: JULIBROT_ABI_VERSION,
            adapter_name: "sample",
            backend: "sample",
            rgba32f_renderable: false,
            requested_width: 0,
            requested_height: 0,
            delivered_width: None,
            delivered_height: None,
            requested_iteration_cap: 0,
            delivered_iteration_cap: None,
            requested_zoom_log2: 0.0,
            presented_zoom_log2: None,
            reference_zoom_log2: None,
            zoom_digits_f64: 0.0,
            depth_digits: 0,
            precision_floor_digits: None,
            precision_working_digits: None,
            requested_precision_bits: None,
            delivered_precision_bits: None,
            orbit_length: None,
            orbit_generation: None,
            reference_verification: None,
            consumed_word_error_ulps: None,
            reference_precision_escalations: None,
            owner_epoch: 0,
            centre_revision: 0,
            centre_from_reference_px: [0.0; 2],
            reference_shift_px: [0.0; 2],
            scale_mantissa: None,
            scale_exponent: None,
            kernel_mode: None,
            refinement_level: None,
            refinement_pending: false,
            picture_finished: false,
            presentation_current: false,
            stale_age_ms: None,
            scene_mode: "sample",
            scene_update_pending: false,
            draft_skipped_count: 0,
            sampled_reference_requests: 0,
            sampled_reference_rounds: 0,
            sampled_reference_discards: 0,
            sampled_reference_refusal: None,
            scene_refusal_reason: None,
            last_draft_skip_reason: None,
            extent_divisor: None,
            active_pixels: None,
            worst_case_pixel_iterations: None,
            kernel_page_passes: None,
            scratch_copy_commands: None,
            scratch_copy_bytes: None,
            logical_heap_bytes: None,
            reserved_heap_bytes: None,
            scratch_bytes: None,
            hot_write_bytes: None,
            scene_uniform_write_bytes: None,
            texture_reallocations: None,
            rebase_count_sum: "sample",
            rebase_count_max: "sample",
            glitch_pixel_count: None,
            worker_facts: Some(WorkerPageFacts {
                epoch: 0,
                last_applied_generation: 0,
                last_ack_generation: 0,
                orbit_queue_depth: 0,
                shutdown_queue_depth: 0,
                credit_us: 0,
                last_compute_us: 0,
                last_overfeed_us: 0,
                applied_count: 0,
                stale_count: 0,
                cancelled_count: 0,
                allocation_events: 0,
                request_buffers_owned_main: 0,
                orbit_buffers_owned_main: 0,
                mode: 0,
            }),
            worker_compute_us: None,
            worker_credit_us: None,
            worker_overfeed_us: None,
            worker_allocation_events: None,
            request_buffers_owned_main: None,
            orbit_buffers_owned_main: None,
            worker_request_depth: 0,
            outstanding_reference_count: 0,
            outstanding_reference_generation: None,
            navigation_pending_depth: 0,
            refresh_status: "sample",
            transient_fence_refusals: 0,
            last_transient_refusal: None,
            presented_view_stale: false,
            loop_stopped_reason: None,
            palette_id: 0,
            object_angles: [0.0; 6],
            plane_theta_1: 0.0,
            plane_theta_2: 0.0,
            plane_origin: [0.0; 4],
            target_plane: [0.0; 4],
            view_theta_1: 0.0,
            view_theta_2: 0.0,
            camera_angles: [0.0; 10],
            camera_translation: [0.0; 5],
            camera_yaw: 0.0,
            camera_pitch: 0.0,
            height_scale: 0.0,
            distance_five: 0.0,
            distance_four: 0.0,
            surface_uncovered_fraction: None,
            scene_apron_scale: None,
            scene_backdrop_scale: None,
            scene_backdrop_extent: None,
            relief_clipped_fraction: None,
            horizon_pixels: 0,
            horizon_fraction: 0.0,
            uncertain_pixels: 0,
            uncertain_fraction: 0.0,
            edge_on: false,
            map_condition_number: 0.0,
            completed_scene_id: Some(42),
            in_flight_scene_id: None,
            warp_source_scene_id: None,
            presented_scene_id: None,
            reprojected_per_scene: None,
            relief_redraw_count: 0,
            warp_hold_count: 0,
            refreshes_without_scene: 0,
            chart_residual: None,
            warp_max_error_px: None,
            warp_p95_error_px: None,
            warp_exposed_fraction: None,
            warp_kind: "sample",
            warp_refusal_reason: None,
            presentation_ledger: PresentationLedgerFacts(&ledger),
            scene_wall_ms: None,
            scene_fence_wait_ms: None,
            scene_callback_observation_wall_ms: None,
            scene_fence_callback_observation_wait_ms: None,
            scene_polls: None,
            warp_wall_ms: None,
            warp_fence_wait_ms: None,
            warp_callback_observation_wall_ms: None,
            warp_fence_callback_observation_wait_ms: None,
            warp_polls: None,
            warmup_label: None,
            second_frame_policy: None,
            timer_quantum_ms: None,
            device_walls: &[],
            app_policies: &[],
            limiting_term: None,
            wasm_bundle_bytes: None,
            javascript_bundle_bytes: None,
            wasm_instance_count: 0,
            timing_status: "sample",
            precision_mode: "sample",
            completed_scene_precision_policy: None,
            scene_precision_mode: None,
            warp_precision_mode: None,
            level_timings: &levels,
            draft_pixels_discarded: None,
            draft_iterations_discarded: None,
        };
        let real = serde_json::to_value(&actual).expect("the real facts serialize");
        let described: crate::facts_wire::PageFactsWire = serde_json::from_value(real.clone())
            .expect("the strict owned description accepts every real facts field");
        assert_eq!(
            serde_json::to_value(described).expect("the description serializes"),
            real,
        );
    }
    #[test]
    fn warmup_label_uses_cross_kind_completion_order_instead_of_duration() {
        let scene = SubmissionMeasurement {
            kind: SubmissionKind::Scene,
            id: 8,
            completion_sequence: 12,
            source_scene_id: None,
            sample_class: SampleClass::PolicyProbe,
            precision_mode: "PictureFast",
            wall_ms: 120.0,
            fence_wait_ms: 119.0,
            polls: 4,
        };
        let warp = SubmissionMeasurement {
            kind: SubmissionKind::Warp,
            id: 3,
            completion_sequence: 13,
            source_scene_id: Some(8),
            sample_class: SampleClass::Measured,
            precision_mode: "PictureFast",
            wall_ms: 4.0,
            fence_wait_ms: 3.0,
            polls: 2,
        };

        // This regression fails on main: the longer, earlier scene is mistaken for the newer one.
        assert_eq!(
            newest_measurement(Some(scene), Some(warp)).map(|sample| sample.sample_class),
            Some(SampleClass::Measured)
        );
    }

    #[test]
    fn warp_refusal_is_one_string_with_its_measured_errors() {
        let fact = WarpRefusalFact(WarpRefusalReason::ErrorCeiling {
            max_px: 392.085_472_392,
            p95_px: 240.877_878_211,
        });
        assert_eq!(
            serde_json::to_string(&fact).expect("the refusal fact serializes"),
            "\"ErrorCeiling(max_px=392.09,p95_px=240.88)\""
        );
    }

    #[test]
    fn relief_exposure_refusal_serializes_its_prediction_and_limit() {
        let fact = WarpRefusalFact(WarpRefusalReason::ReliefExposure {
            predicted_fraction: 0.125,
            limit: 0.08,
        });
        assert_eq!(
            serde_json::to_string(&fact).expect("the relief refusal fact serializes"),
            "\"ReliefExposure(predicted_fraction=0.1250,limit=0.0800)\""
        );
    }

    #[test]
    fn presentation_distinguishes_held_samples_from_a_clear() {
        use ember_julibrot_present::{
            FramePartition, PresentationDetails, ReferenceSample, SceneSample, SceneSamples,
        };
        let sample = SceneSample {
            generation: 8,
            centre_revision: 7,
            zoom_log2: 23.0,
            mode: KernelMode::Perturbation,
            level: RefinementLevel::Preview,
            extent: [120, 68],
            precision_mode: "PictureFast",
            sampled_cap: 32,
            scene_cap: 512,
            orbit_generation: Some(6),
            orbit_length: Some(512),
            bound_length: Some(32),
            reference: Some(ReferenceSample {
                precision_bits: 128,
                verification: "Deferred",
                consumed_word_error_ulps: None,
                precision_escalations: 0,
            }),
        };
        let held = PresentationLedgerEntry {
            scene_id: Some(37),
            level: Some(RefinementLevel::Preview),
            warp_kind: WarpKind::HoldStale,
            requested_centre_px: None,
            anchor_px: None,
            details: PresentationDetails {
                samples: SceneSamples {
                    main: Some(sample),
                    backdrop: Some((
                        35,
                        SceneSample {
                            level: RefinementLevel::Final,
                            ..sample
                        },
                    )),
                },
                hold: Some(FramePartition {
                    plane: ember_julibrot_math::Plane {
                        basis_u: [1.0, 0.0, 0.0, 0.0],
                        basis_v: [0.0, 1.0, 0.0, 0.0],
                    },
                    plane_origin_f64: [0.0; 4],
                    iteration_cap: 512,
                    precision_mode: "PictureFast",
                    main_generation: 8,
                }),
                source_policy: Some("PictureFast"),
                scene_cap: Some(512),
                held_since_scene_id: Some(37),
                stale_since_us: Some(1000),
                present_us: Some(85000),
                ..PresentationDetails::default()
            },
        };
        let clear = PresentationLedgerEntry {
            scene_id: None,
            level: None,
            warp_kind: WarpKind::ClearOnly,
            details: PresentationDetails::default(),
            ..held
        };
        for entry in [&held, &clear] {
            let value = serde_json::to_value(PresentationLedgerEntryFacts(entry)).unwrap();
            let wire: crate::facts_wire::PresentationLedgerEntryWire =
                serde_json::from_value(value.clone()).unwrap();
            assert_eq!(serde_json::to_value(wire).unwrap(), value);
            if entry.scene_id.is_none() {
                assert!(value["main"].is_null());
                assert!(value["stale_at_present_ms"].is_null());
            } else {
                assert_eq!(value["stale_at_present_ms"], 84.0);
                assert_eq!(value["main"]["sampled_cap"], 32);
                assert_eq!(value["main"]["scene_cap"], 512);
                assert_eq!(value["main"]["verification"], "Deferred");
                assert_eq!(value["backdrop"]["level"], "Final");
                assert_eq!(value["hold_generation"], 8);
            }
        }
        assert_eq!(observed_age_ms(Some(400), Some(399)), None);
        assert_eq!(observed_age_ms(Some(100), None), None);
    }

    #[test]
    fn presentation_entry_serializes_the_driver_facing_shape() {
        let entry = PresentationLedgerEntry {
            details: ember_julibrot_present::PresentationDetails::default(),
            scene_id: Some(17),
            level: Some(RefinementLevel::Preview),
            warp_kind: WarpKind::AnchorHomography,
            requested_centre_px: Some([480.0, 270.0]),
            anchor_px: Some([0.0, 0.0]),
        };
        let value = serde_json::to_value(PresentationLedgerEntryFacts(&entry))
            .expect("the presentation ledger entry serializes");
        assert_eq!(value["scene_id"], 17);
        assert_eq!(value["level"], "Preview");
        assert_eq!(value["warp_kind"], "AnchorHomography");
        assert_eq!(
            value["requested_centre_px"],
            serde_json::json!([480.0, 270.0])
        );
        assert_eq!(value["anchor_px"], serde_json::json!([0.0, 0.0]));
        let described: crate::facts_wire::PresentationLedgerEntryWire =
            serde_json::from_value(value.clone())
                .expect("the strict ledger entry description accepts every real field");
        assert_eq!(
            serde_json::to_value(described).expect("the description serializes"),
            value,
        );

        let empty = PresentationLedger::default();
        assert_eq!(
            serde_json::to_string(&PresentationLedgerFacts(&empty))
                .expect("the empty ledger serializes"),
            "[]"
        );
    }
}
