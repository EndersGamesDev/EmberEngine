//! Plain report values shared by the layer lab and the boundary generator.

pub mod capability;
pub mod reports;

/// Boundary descriptions for JSON reports returned to the layer lab page.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub const fn boundary_descriptions() -> &'static [&'static ember_boundary::Description] {
    ember_boundary::boundary_descriptions![
        capability::CapabilityFacts,
        capability::Grid1DLimit,
        reports::DemoFacts,
        reports::StepCapacity,
        reports::StepReport,
    ]
}
