use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "input"))]
pub struct OnlineConfig {
    pub url: String,
    /// "create" or "join"
    pub action: String,
    pub lobby: String,
    #[serde(default)]
    pub password: Option<String>,
    pub handle: String,
    /// The level a `create` asks for, by name (`MAP_FREIGHT_YARD` or
    /// `MAP_TRENCH_CITY`); empty is the server's default. Ignored on a
    /// `join`, where the lobby already has one.
    #[serde(default)]
    pub map: String,
    /// The `GameMode` a `create` asks for, by name (`GameMode::name`);
    /// empty is free for all. Ignored on a `join`, like `map`.
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub loadout: String,
    #[serde(default)]
    pub starting_weapon: u8,
}

#[cfg(test)]
mod tests {
    use super::OnlineConfig;

    #[test]
    fn absent_optional_fields_keep_client_defaults() {
        let config: OnlineConfig = serde_json::from_str(
            r#"{"url":"ws://localhost","action":"join","lobby":"one","handle":"p"}"#,
        )
        .expect("valid minimal online configuration");
        assert_eq!(config.password, None);
        assert_eq!(config.map, "");
        assert_eq!(config.mode, "");
        assert_eq!(config.loadout, "");
        assert_eq!(config.starting_weapon, 0);
    }
}
