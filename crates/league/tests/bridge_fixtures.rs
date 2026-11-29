use std::{fs, path::PathBuf};

use league::{bindings, hud, world};
use league_core::proto::{ChampView, Cmd, LobbyInfo, Phase, SlotInfo};

fn populated_world() -> world::World {
    let mut state = world::World::new(1);
    state.roster.push(SlotInfo {
        slot: 0,
        team: 0,
        handle: "fixture player".to_string(),
        bot: false,
        champ: 0,
        picked: false,
        d: 0,
        f: 1,
        runes: [0, 1, 2],
        connected: true,
    });
    state.champs.push(ChampView {
        slot: 0,
        team: 0,
        alive: true,
        resp: 0.0,
        level: 1,
        points: 0,
        ranks: [1, 0, 0, 0],
        cds: [0.0; 4],
        scds: [0.0; 2],
        gold: 500,
        items: [0; 6],
        charges: [0; 6],
        d: 0,
        f: 1,
    });
    let champion = world::UnitLite {
        id: 17,
        k: 0,
        t: 0,
        slot: 0,
        def: 0,
        x: -40.0,
        z: 0.0,
        fa: 0.0,
        hp: 470.0,
        mh: 500.0,
        mn: 200.0,
        mm: 200.0,
        dead: false,
        colour: [0.2, 0.8, 0.3],
    };
    let core = world::UnitLite {
        id: 18,
        k: 6,
        t: 1,
        slot: u8::MAX,
        x: -35.0,
        z: 0.0,
        ..champion
    };
    state.units.extend([champion, core]);
    state.feedback.damage(&champion, 30.0, 1, true);
    state.feedback.command(
        &Cmd::Attack { target: core.id },
        Some((core.x, core.z)),
        Some("Target out of range".to_string()),
    );
    state
}

#[test]
fn rust_writers_supply_page_bridge_fixtures() {
    let mut state = populated_world();
    let select = state.state_json();
    state.phase = Phase::Live;
    let live = state.state_json();
    state.phase = Phase::Over;
    let over = state.state_json();

    let lobby = LobbyInfo {
        name: "fixture lobby".to_string(),
        host: "fixture host".to_string(),
        has_password: false,
        players: 1,
        cap: 2,
        mode: 1,
        racing: false,
    };
    let fixture = serde_json::json!({
        "data": serde_json::from_str::<serde_json::Value>(&world::data_json()).unwrap(),
        "select": serde_json::from_str::<serde_json::Value>(&select).unwrap(),
        "live": serde_json::from_str::<serde_json::Value>(&live).unwrap(),
        "over": serde_json::from_str::<serde_json::Value>(&over).unwrap(),
        "placeholder": serde_json::from_str::<serde_json::Value>(&hud::get()).unwrap(),
        "bindings": serde_json::from_str::<serde_json::Value>(&bindings::json()).unwrap(),
        "bindingOptions": serde_json::from_str::<serde_json::Value>(&bindings::options_json()).unwrap(),
        "lobby": lobby,
    });
    assert_eq!(fixture["select"]["phase"], "select");
    assert_eq!(fixture["live"]["phase"], "live");
    assert_eq!(fixture["over"]["phase"], "over");
    assert_eq!(fixture["placeholder"]["me"], 0);
    assert!(fixture["live"]["me"].is_object());
    assert_eq!(fixture["live"]["units"].as_array().unwrap().len(), 2);
    assert_eq!(fixture["live"]["cores"].as_array().unwrap().len(), 1);
    assert_eq!(
        fixture["live"]["feedback"]["events"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(fixture["live"]["feedback"]["unavailable"].is_object());
    assert!(fixture["live"]["feedback"]["target"].is_object());
    assert!(fixture["live"]["feedback"]["order"].is_object());

    let destination = std::env::var_os("EMBER_LEAGUE_BRIDGE_FIXTURE_PATH").map_or_else(
        || std::env::temp_dir().join(format!("league-bridge-{}.json", std::process::id())),
        PathBuf::from,
    );
    fs::write(&destination, serde_json::to_vec(&fixture).unwrap()).unwrap();
    if std::env::var_os("EMBER_LEAGUE_BRIDGE_FIXTURE_PATH").is_none() {
        fs::remove_file(destination).unwrap();
    }
}
