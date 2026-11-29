//! Plain report values shared by the Heap lab and the boundary generator.

pub mod reports;
pub mod signature;

/// Boundary descriptions for JSON reports returned to the Heap lab pages.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub const fn boundary_descriptions() -> &'static [&'static ember_boundary::Description] {
    ember_boundary::boundary_descriptions![
        signature::EqualWorkSignature,
        reports::StepFact,
        reports::LabFacts,
        reports::DrawReport,
        reports::Measurement,
        reports::SelectionReport,
        reports::InitReport,
        reports::FrameReport,
        reports::BatchReport,
        reports::ConformanceReport,
        reports::CaseResult,
        reports::SpikeReport,
        reports::NumericComparison,
        reports::ImageComparison,
    ]
}
