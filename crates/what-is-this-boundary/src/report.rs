//! Live compiler description of the frozen v1 diagnostic report payload.
//!
//! The hosted slot remains the wire authority. The mirror carries only Serde
//! shape and boundary metadata; the round-trip test ties it to frozen values.

use ember_boundary::{Boundary, Description};
use serde::{Deserialize, Serialize};

#[must_use]
pub const fn descriptions() -> &'static [&'static Description] {
    ember_boundary::boundary_descriptions![
        DiagnosticReport,
        SummaryStats,
        ScreenFacts,
        VisibilityObservation,
        TimerFacts,
        EnvironmentFacts,
        CapabilityProbe,
        CapabilityFlags,
        FmaProbe,
        TranscendentalObservation,
        FloatBehaviorFingerprint,
        FaerWasmVerdict,
        StageStatus,
        StageReport,
        KernelStatus,
        KernelMeasurement,
    ]
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct SummaryStats {
    sample_count: u32,
    median: f64,
    p95: f64,
    min: f64,
    max: f64,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct ScreenFacts {
    width: u32,
    height: u32,
    device_pixel_ratio: f64,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct VisibilityObservation {
    elapsed_ms: f64,
    state: String,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct TimerFacts {
    resolution_ms: Option<f64>,
    zero_delta_count: u32,
    monotonicity_violations: u32,
    positive_delta_samples_ms: Vec<f64>,
    positive_delta_summary: Option<SummaryStats>,
    caveat: String,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct EnvironmentFacts {
    kernel_id: String,
    user_agent: String,
    hardware_concurrency: Option<u32>,
    device_memory_gib: Option<f64>,
    screen: ScreenFacts,
    timer: TimerFacts,
    initial_visibility: String,
    final_visibility: String,
    hidden_during_run: bool,
    visibility_observations: Vec<VisibilityObservation>,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct CapabilityProbe {
    kernel_id: String,
    available: bool,
    unavailable_reason: Option<String>,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct CapabilityFlags {
    simd128: CapabilityProbe,
    threads: CapabilityProbe,
    bulk_memory: CapabilityProbe,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct FmaProbe {
    plain_result_bits: u32,
    separated_result_bits: u32,
    fused_result_bits: u32,
    contracts_to_fma: bool,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct TranscendentalObservation {
    input_bits: u32,
    sin_reference_f64: f64,
    sin_observed_bits: u32,
    sin_ulp: u32,
    cos_reference_f64: f64,
    cos_observed_bits: u32,
    cos_ulp: u32,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct FloatBehaviorFingerprint {
    available: bool,
    unavailable_reason: Option<String>,
    fma_kernel_id: String,
    fma: Option<FmaProbe>,
    transcendental_kernel_id: String,
    transcendentals: Vec<TranscendentalObservation>,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct FaerWasmVerdict {
    version: String,
    compiled: bool,
    configuration: String,
    consequence: String,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(rename_all = "snake_case")]
pub enum StageStatus {
    Complete,
    Unavailable,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct StageReport {
    stage_id: String,
    name: String,
    status: StageStatus,
    unavailable_reason: Option<String>,
    duration_ms: f64,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(rename_all = "snake_case")]
pub enum KernelStatus {
    Complete,
    Unavailable,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct KernelMeasurement {
    kernel_id: String,
    workload: String,
    unit: String,
    warmup_runs: u16,
    status: KernelStatus,
    unavailable_reason: Option<String>,
    raw_samples: Vec<f64>,
    summary: Option<SummaryStats>,
    notes: Vec<String>,
}

#[derive(Boundary, Deserialize, Serialize)]
#[boundary(direction = "both")]
#[serde(deny_unknown_fields)]
pub struct DiagnosticReport {
    report_schema_version: u16,
    generated_at: String,
    total_run_wall_ms: f64,
    environment: EnvironmentFacts,
    capabilities: CapabilityFlags,
    float_behavior: FloatBehaviorFingerprint,
    faer_wasm: FaerWasmVerdict,
    stages: Vec<StageReport>,
    kernels: Vec<KernelMeasurement>,
}
