//! Shared Arena page records without client runtime dependencies.

pub mod hud;
pub mod online;

pub use hud::Snapshot;
pub use online::OnlineConfig;

/// Browser-facing start configuration and HUD snapshot declarations.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub const fn boundary_descriptions() -> &'static [&'static ember_boundary::Description] {
    ember_boundary::boundary_descriptions![OnlineConfig, Snapshot]
}
