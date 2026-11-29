//! The online game renders authoritative snapshots and sends commands.
//!
//! It pumps the socket and keeps the last snapshot. The page opens its own
//! short-lived socket to list lobbies, then calls
//! `start_online` with the one the player picked.

use ember_engine::{EmberGame, Frame, InputState};
use league_core::proto::{C2S, Cmd, Phase, S2C};

use crate::game::{Prev, read_input, ui_command, uiq};
use crate::net::{Inbox, Net, Status};
use crate::world::{World, feed_line};

/// What the page hands to `start_online`.
#[derive(Debug, Clone)]
pub struct Config {
    pub ws: String,
    pub handle: String,
    pub lobby: String,
    pub password: Option<String>,
    pub create: bool,
    pub mode: u8,
}

impl Config {
    /// Parsed by hand: the shape is strings and flags, and this keeps the
    /// page's JSON contract visible in one place.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not JSON or has no WebSocket URL.
    pub fn from_json(s: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let string = |key| {
            v.get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        };
        let input = league_bridge::OnlineConfig {
            ws: string("ws").unwrap_or_default(),
            handle: string("handle"),
            lobby: string("lobby"),
            password: string("password"),
            create: v.get("create").and_then(serde_json::Value::as_bool),
            mode: v
                .get("mode")
                .and_then(serde_json::Value::as_u64)
                .and_then(|mode| u8::try_from(mode).ok()),
        };
        if input.ws.is_empty() {
            return Err("config has no ws url".into());
        }
        Ok(Self {
            ws: input.ws,
            handle: input
                .handle
                .filter(|handle| !handle.is_empty())
                .unwrap_or_else(|| "player".into()),
            lobby: input
                .lobby
                .filter(|lobby| !lobby.is_empty())
                .unwrap_or_else(|| "lane".into()),
            password: input.password.filter(|password| !password.is_empty()),
            create: input.create == Some(true),
            mode: if input.mode == Some(1) { 1 } else { 3 },
        })
    }
}

pub struct OnlineGame {
    net: Net,
    inbox: Inbox,
    cfg: Config,
    pub world: World,
    prev: Prev,
    entered: bool,
    welcomed: bool,
    lost: Option<String>,
}

impl OnlineGame {
    /// Connect the online game to its configured server.
    ///
    /// # Errors
    ///
    /// Returns an error if the networking backend cannot start the connection.
    pub fn connect(cfg: Config) -> Result<Self, String> {
        let net = Net::connect(&cfg.ws, &cfg.handle)?;
        let mut world = World::new(cfg.mode);
        world.phase = Phase::Select;
        Ok(Self {
            net,
            inbox: Inbox::default(),
            cfg,
            world,
            prev: Prev::default(),
            entered: false,
            welcomed: false,
            lost: None,
        })
    }

    fn apply(&mut self, msg: S2C) {
        match msg {
            S2C::Welcome { .. } => self.welcomed = true,
            S2C::Rejected { reason } => self.world.notice = Some(reason),
            S2C::Joined {
                lobby,
                id,
                mode,
                roster,
            } => {
                self.world.my_slot = id;
                self.world.mode = mode;
                self.world.roster = roster;
                self.world.notice = None;
                self.world.cam = (if id < mode { -40.0 } else { 40.0 }, 0.0);
                tracing::info!(lobby, id, "joined lobby");
            }
            S2C::Roster { roster } => {
                self.world.roster = roster;
                self.world.notice = None;
            }
            S2C::PlayerJoined { slot } => {
                if let Some(i) = self.world.roster.iter().position(|r| r.slot == slot.slot) {
                    self.world.roster[i] = slot;
                }
            }
            S2C::PlayerLeft { slot } => {
                if let Some(i) = self.world.roster.iter().position(|r| r.slot == slot) {
                    self.world.roster[i].connected = false;
                    self.world.roster[i].bot = true;
                }
            }
            S2C::Phase { phase, left } => {
                if phase == Phase::Select && self.world.phase != Phase::Select {
                    self.world.units.clear();
                    self.world.champs.clear();
                    self.world.buffs.clear();
                    self.world.fx.clear();
                    self.world.zones.clear();
                    self.world.projs.clear();
                    self.world.feed.clear();
                    self.world.shop_open = false;
                    self.world.winner = 0;
                    self.world.feedback.reset();
                    self.prev = Prev::default();
                }
                self.world.phase = phase;
                self.world.left = left;
            }
            S2C::State {
                tick,
                secs,
                units,
                champs,
                buffs,
                kills,
                boon,
                boon_left,
                court_respawn,
                fx,
                log,
                projs,
                zones,
            } => {
                self.world.tick = tick;
                self.world.secs = secs;
                self.world.set_units(&units);
                self.world.champs = champs;
                self.world.buffs = buffs;
                self.world.kills = kills;
                self.world.boon = boon;
                self.world.boon_left = boon_left;
                self.world.court_respawn = court_respawn;
                self.world.projs = projs;
                self.world.set_zones(&zones);
                for f in fx {
                    self.world.push_fx(f.into());
                }
                for ev in log {
                    if let Some(text) = feed_line(&self.world, &ev) {
                        if self.world.feed.len() > 8 {
                            self.world.feed.remove(0);
                        }
                        self.world
                            .feed
                            .push(crate::world::FeedLine { text, left: 7.0 });
                    }
                }
            }
            S2C::Result { winner, kills, .. } => {
                self.world.winner = winner;
                self.world.kills = kills;
                self.world.phase = Phase::Over;
            }
            S2C::Lobbies { .. } | S2C::Pong { .. } => {}
        }
    }

    #[allow(
        clippy::cast_possible_truncation,
        reason = "Preserve the existing byte-valued pick bridge; the authoritative server validates champion, spell, and rune ids"
    )]
    fn drain_ui(&mut self) {
        for queued in uiq::drain() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&queued.json) else {
                continue;
            };
            if let Some(p) = v.get("pick") {
                let mut runes = [u8::MAX; 3];
                if let Some(a) = p.get("runes").and_then(serde_json::Value::as_array) {
                    for (i, r) in a.iter().take(3).enumerate() {
                        runes[i] = r.as_u64().unwrap_or(0) as u8;
                    }
                }
                let msg = C2S::Pick {
                    champ: p
                        .get("champ")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0) as u8,
                    d: p.get("d").and_then(serde_json::Value::as_u64).unwrap_or(0) as u8,
                    f: p.get("f").and_then(serde_json::Value::as_u64).unwrap_or(1) as u8,
                    runes,
                };
                self.net.send(&msg);
            }
            if v.get("start").and_then(serde_json::Value::as_bool) == Some(true) {
                self.net.send(&C2S::StartMatch);
            }
            if let Some(open) = v.get("shop").and_then(serde_json::Value::as_bool) {
                self.world.shop_open = open;
            }
            if queued.gameplay_allowed()
                && let Some(cmd) = ui_command(&v, &self.world)
            {
                self.send_cmd(cmd);
            }
        }
    }

    fn send_cmd(&mut self, cmd: Cmd) {
        if self.world.connected && self.world.phase == Phase::Live {
            self.world.note_command(&cmd);
            self.net.send(&C2S::Cmd(cmd));
        }
    }
}

impl EmberGame for OnlineGame {
    fn update(&mut self, input: &InputState, dt: f32) -> Frame {
        let dt = dt.clamp(0.0, 0.1);
        self.world.view_aspect = input.aspect();
        let status = self.net.status();
        if let Status::Closed(why) = &status
            && self.lost.is_none()
        {
            self.lost = Some(format!("connection lost: {why}"));
        }
        self.inbox.pump(&self.net);
        while let Some(m) = self.inbox.pop() {
            self.apply(m);
        }
        // Wait for Welcome before create/join: both are version-gated, and
        // the gate reads a protocol number that the socket's Hello sets.
        if !self.entered && self.welcomed {
            self.entered = true;
            let msg = if self.cfg.create {
                C2S::CreateLobby {
                    name: self.cfg.lobby.clone(),
                    password: self.cfg.password.clone(),
                    mode: self.cfg.mode,
                }
            } else {
                C2S::JoinLobby {
                    name: self.cfg.lobby.clone(),
                    password: self.cfg.password.clone(),
                }
            };
            self.net.send(&msg);
        }
        self.world.connected = status == Status::Open;
        self.world.notice = self.lost.clone().or_else(|| self.world.notice.take());

        self.drain_ui();
        let my_alive = self.world.connected
            && self
                .world
                .champs
                .iter()
                .any(|c| c.slot == self.world.my_slot && c.alive);
        // Track releases in every phase so held controls cannot leak from
        // draft or the result screen into the next match.
        for cmd in read_input(input, &mut self.prev, &self.world, input.aspect(), my_alive) {
            self.send_cmd(cmd);
        }
        self.world.tick_clocks(dt);
        self.world.follow(dt);
        crate::hud::set(&self.world.state_json());

        let camera = crate::scene::camera_for(self.world.cam);
        self.world
            .decorate_frame(crate::scene::scene_with(&crate::scene::SceneInput {
                units: &self.world.units,
                zones: &self.world.zones,
                fx: &self.world.fx,
                buffs: &self.world.buffs,
                projs: &self.world.projs,
                time: self.world.secs,
                camera,
                my_slot: Some(self.world.my_slot),
            }))
    }
}

#[cfg(test)]
mod config_tests {
    use super::Config;
    use ember_boundary::Shape;

    #[test]
    fn boundary_input_keys_reach_the_permissive_client_reader() {
        let [description] = league_bridge::boundary_descriptions() else {
            panic!("one online input description is required");
        };
        let Shape::Object(fields) = description.shape else {
            panic!("online input must be an object");
        };
        assert_eq!(description.name, "OnlineConfig");
        assert_eq!(fields.len(), 6);
        let mut input = serde_json::Map::new();
        for field in fields {
            let value = match field.name {
                "ws" => serde_json::json!("wss://example.test"),
                "handle" => serde_json::json!("player-2"),
                "lobby" => serde_json::json!("room-2"),
                "password" => serde_json::json!("secret-2"),
                "create" => serde_json::json!(true),
                "mode" => serde_json::json!(1),
                name => panic!("unread online input field: {name}"),
            };
            input.insert(field.name.into(), value);
        }
        let parsed = Config::from_json(&serde_json::Value::Object(input).to_string())
            .expect("described online input parses");
        assert_eq!(parsed.ws, "wss://example.test");
        assert_eq!(parsed.handle, "player-2");
        assert_eq!(parsed.lobby, "room-2");
        assert_eq!(parsed.password.as_deref(), Some("secret-2"));
        assert!(parsed.create);
        assert_eq!(parsed.mode, 1);
    }

    #[test]
    fn permissive_input_reader_keeps_legacy_defaults_and_normalization() {
        let minimal = Config::from_json(r#"{"ws":"wss://example.test"}"#)
            .expect("minimal configuration parses");
        assert_eq!(minimal.handle, "player");
        assert_eq!(minimal.lobby, "lane");
        assert_eq!(minimal.password, None);
        assert!(!minimal.create);
        assert_eq!(minimal.mode, 3);

        let loose = Config::from_json(
            r#"{"ws":"wss://example.test","handle":7,"lobby":"","password":"","create":"true","mode":257}"#,
        )
        .expect("wrong-type optional values remain permissive");
        assert_eq!(loose.handle, "player");
        assert_eq!(loose.lobby, "lane");
        assert_eq!(loose.password, None);
        assert!(!loose.create);
        assert_eq!(loose.mode, 3);

        let complete = Config::from_json(
            r#"{"ws":"wss://example.test","handle":"a","lobby":"b","password":"p","create":true,"mode":1}"#,
        )
        .expect("complete configuration parses");
        assert_eq!(complete.handle, "a");
        assert_eq!(complete.lobby, "b");
        assert_eq!(complete.password.as_deref(), Some("p"));
        assert!(complete.create);
        assert_eq!(complete.mode, 1);
        assert_eq!(Config::from_json("{}").unwrap_err(), "config has no ws url");
    }
}
