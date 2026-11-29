//! Shared input records for the League browser client.

/// Input accepted by `league::online_game::Config::from_json` before defaults
/// and normalization. The client reader also tolerates wrong-type values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "input"))]
pub struct OnlineConfig {
    pub ws: String,
    #[cfg_attr(not(target_arch = "wasm32"), boundary(omit_none))]
    pub handle: Option<String>,
    #[cfg_attr(not(target_arch = "wasm32"), boundary(omit_none))]
    pub lobby: Option<String>,
    #[cfg_attr(not(target_arch = "wasm32"), boundary(omit_none))]
    pub password: Option<String>,
    #[cfg_attr(not(target_arch = "wasm32"), boundary(omit_none))]
    pub create: Option<bool>,
    #[cfg_attr(not(target_arch = "wasm32"), boundary(omit_none))]
    pub mode: Option<u8>,
}

/// The input shape consumed by the League client.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub const fn boundary_descriptions() -> &'static [&'static ember_boundary::Description] {
    ember_boundary::boundary_descriptions![OnlineConfig]
}
