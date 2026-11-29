//! Plain data describing the layer's device capabilities and allocation ceiling.

use serde::Serialize;

/// Facts proved before any user kernel is accepted.
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct CapabilityFacts {
    /// Stable format used by every slot.
    pub slot_format: &'static str,
    /// Exposed MRT attachment count.
    pub max_color_attachments: u32,
    /// Exposed sampled-texture count per shader stage.
    pub vertex_texture_units: u32,
    /// Exposed two-dimensional texture limit.
    pub max_texture_dimension_2d: u32,
    /// Configured device buffer limit, also used as the layer's aggregate texture budget.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 device bytes"
        )
    )]
    pub max_buffer_size: u64,
    /// Whether RGBA32F advertises both rendering and sampling.
    pub rgba32f_render_and_sample: bool,
    /// Golden output checksum after rendering and mapping.
    pub golden_checksum: Option<f64>,
}

/// Runtime ceiling for one square-packed `Grid1D` allocation.
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct Grid1DLimit {
    /// Number of RGBA32F slots in the allocation.
    pub slot_count: u32,
    /// Bytes occupied by one logical element across every slot.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 configured slot bytes"
        )
    )]
    pub bytes_per_element: u64,
    /// Maximum logical elements permitted by the texture dimension.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 dimension elements"
        )
    )]
    pub dimension_elements: u64,
    /// Maximum logical elements permitted by the layer's square-padded byte budget.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 layer budget elements"
        )
    )]
    pub byte_budget_elements: u64,
    /// Maximum logical elements addressable by the dialect's `u32` index.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(wide = "precise", bound = "0..=4,294,967,295 address elements")
    )]
    pub address_elements: u64,
    /// Tightest of the dimension, byte-budget, and address ceilings.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(wide = "precise", bound = "0..=4,294,967,295 admitted elements")
    )]
    pub max_elements: u64,
    /// Aggregate byte ceiling used for this allocation class.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        boundary(
            wide = "precise",
            bound = "0..=9,007,199,254,740,991 WebGL2 device bytes"
        )
    )]
    pub aggregate_byte_ceiling: u64,
}

impl Grid1DLimit {
    /// Exact square-padded allocation bytes for a logical element count.
    #[must_use]
    pub fn required_bytes(&self, elements: u64) -> Option<u64> {
        let side = if elements == 0 {
            0
        } else {
            elements.saturating_sub(1).isqrt().saturating_add(1)
        };
        side.checked_mul(side)?.checked_mul(self.bytes_per_element)
    }
}
