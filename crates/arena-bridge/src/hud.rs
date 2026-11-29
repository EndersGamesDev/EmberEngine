use serde::Serialize;

#[derive(Debug, Serialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(ember_boundary::Boundary))]
#[cfg_attr(not(target_arch = "wasm32"), boundary(direction = "output"))]
pub struct Snapshot {
    pub visible: bool,
    pub alive: bool,
    pub hp: u8,
    pub max_hp: u8,
    pub weapon: u8,
    pub magazine: u8,
    pub reserve: Option<u8>,
    pub reload_remaining: f32,
    pub reload_duration: f32,
    pub slots: [u8; 9],
    pub selected_slot: u8,
}

#[cfg(test)]
mod tests {
    use super::Snapshot;

    #[test]
    fn serialized_snapshot_keeps_page_keys() {
        let snapshot = Snapshot {
            visible: true,
            alive: false,
            hp: 0,
            max_hp: 100,
            weapon: 1,
            magazine: 0,
            reserve: None,
            reload_remaining: 0.0,
            reload_duration: 1.5,
            slots: [0; 9],
            selected_slot: 1,
        };
        assert_eq!(
            serde_json::to_value(snapshot).expect("snapshot serializes"),
            serde_json::json!({
                "visible": true, "alive": false, "hp": 0, "max_hp": 100,
                "weapon": 1, "magazine": 0, "reserve": null,
                "reload_remaining": 0.0, "reload_duration": 1.5,
                "slots": [0, 0, 0, 0, 0, 0, 0, 0, 0], "selected_slot": 1
            })
        );
    }
}
