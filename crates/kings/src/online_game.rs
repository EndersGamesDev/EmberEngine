//! The online mode's `EmberGame`: pump the socket, keep the lobby state,
//! drain the page's commands through the selection machine, render.
//!
//! Lobby browsing is not here. The page opens its own short-lived socket to
//! list lobbies, as the arena and fire pages do, and then calls
//! `start_online` with the one the player picked.

use ember_engine::{EmberGame, Frame, InputState};
use kings_core::board::Tile;
use kings_core::proto::{C2S, S2C};

use crate::game::{
    self, Cursor, CursorCmd, CursorKeys, HudState, Meshes, Mode, Screen, SeatCamera, UiCmd, View,
    fill_board, set_hud,
};
use crate::net::{Inbox, Net, Status};
use crate::online::Online;
use crate::ui::{Ui, UiOut};

/// What the page hands to `start_online`.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    /// The server's WebSocket URL.
    pub ws: String,
    /// Display name.
    pub handle: String,
    /// Lobby name.
    pub lobby: String,
    /// Lobby password, if any.
    pub password: Option<String>,
    /// Create the lobby rather than join an existing one.
    pub create: bool,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("create", &self.create)
            .finish_non_exhaustive()
    }
}

impl Config {
    /// Parsed by hand rather than with serde: the shape is three strings and
    /// two flags, and this keeps the page's JSON contract visible in one
    /// place instead of spread across derive attributes.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not JSON or has no WebSocket URL.
    pub fn from_json(s: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let get = |key: &str| v.get(key).and_then(serde_json::Value::as_str).unwrap_or("");
        let ws = get("ws").to_string();
        if ws.is_empty() {
            return Err("config has no ws url".into());
        }
        let password = v
            .get("password")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .filter(|value| !value.is_empty());
        let handle = get("handle");
        let lobby = get("lobby");
        Ok(Self {
            ws,
            handle: if handle.is_empty() {
                "player".into()
            } else {
                handle.to_string()
            },
            lobby: if lobby.is_empty() {
                "court".into()
            } else {
                lobby.to_string()
            },
            password,
            create: v
                .get("create")
                .is_some_and(|value| value.as_bool() == Some(true)),
        })
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn publish_connecting() {
    let mut hud = HudState::new(Mode::Online);
    hud.screen = Screen::Browsing;
    hud.connected = false;
    set_hud(hud);
}

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn queue_cancel() {
    let hud = game::hud();
    if hud.mode == Mode::Online && hud.screen == Screen::Browsing && hud.notice.is_none() {
        game::push_cmd(UiCmd::CancelOnline);
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn queue_retry(json: &str) -> Result<bool, String> {
    let hud = game::hud();
    if hud.mode != Mode::Online || hud.connected || hud.notice.is_none() {
        return Ok(false);
    }
    game::push_cmd(UiCmd::RetryOnline(Config::from_json(json)?));
    // Close the double-submit window before the next animation frame.
    publish_connecting();
    Ok(true)
}

/// One running game can host successive web connections. Hello and Ping
/// belong to the socket, independently of the game's animation frames.
pub struct OnlineGame {
    net: Option<Net>,
    inbox: Inbox,
    online: Online,
    ui: Ui,
    cursor: Cursor,
    cam: SeatCamera,
    meshes: Meshes,
    cfg: Config,
    /// One-shot milestone: the create/join has been sent.
    request_sent: bool,
    /// Persistent explanation until an explicit new choice.
    stopped: Option<String>,
}

impl OnlineGame {
    /// Connect the online game to its configured server. The socket greets
    /// the server with the configured handle as soon as it opens.
    ///
    /// # Errors
    ///
    /// Returns an error if the networking backend cannot start the connection.
    pub fn connect(cfg: Config, meshes: Meshes) -> Result<Self, String> {
        let net = Net::connect(&cfg.ws, &cfg.handle)?;
        Ok(Self::new(cfg, meshes, Some(net)))
    }

    fn new(cfg: Config, meshes: Meshes, net: Option<Net>) -> Self {
        Self {
            net,
            inbox: Inbox::default(),
            online: Online::new(),
            ui: Ui::default(),
            cursor: Cursor::new(0),
            cam: SeatCamera::new(0),
            meshes,
            cfg,
            request_sent: false,
            stopped: None,
        }
    }

    /// The frame the page lays the board out in: our seat, or seat 0 until
    /// the roster says.
    fn local_seat(&self) -> u8 {
        self.online.my_seat.unwrap_or(0)
    }

    fn send_ui(&mut self, out: UiOut) {
        let msg = match out {
            UiOut::Move { turn, from, to } => C2S::Move {
                turn,
                fx: from.x,
                fy: from.y,
                tx: to.x,
                ty: to.y,
            },
            UiOut::SetFormation(formation) => C2S::SetFormation { formation },
        };
        if let Some(net) = &self.net {
            net.send(&msg);
            self.online.notice = None;
            self.online.pending = true;
        }
    }

    fn click(&mut self, tile: Tile) {
        let out = {
            // No seat yet (the roster has not arrived) means no click: the
            // machine's `None` is the hotseat convention, acting for the
            // seat to move, which is somebody else's piece here.
            let (Some(state), Some(me)) = (self.online.state.as_ref(), self.online.my_seat) else {
                return;
            };
            self.ui.click(state, Some(me), self.online.phase, tile)
        };
        if let Some(out) = out {
            self.send_ui(out);
        }
    }

    fn view(&self) -> View {
        View {
            sel: self.ui.selected(),
            targets: self.ui.targets.clone(),
            cursor: Some(self.cursor.tile),
        }
    }

    fn publish(&self, connected: bool) {
        let o = &self.online;
        let mut hud = HudState::new(Mode::Online);
        let active = self.stopped.is_none();
        hud.connected = active && connected;
        hud.screen = o.screen;
        hud.phase = o.phase;
        hud.winner = o.winner;
        hud.end = o.end;
        hud.me = o.my_seat;
        hud.creator = o.creator.unwrap_or(0);
        hud.is_creator = o.is_creator;
        hud.can_start = active && o.can_start && o.state.is_some();
        hud.my_turn = active && o.my_turn();
        hud.left_ms = o.left_ms;
        hud.roster.clone_from(&o.roster);
        hud.pending = o.pending;
        hud.notice = self.stopped.clone().or_else(|| o.notice.clone());
        if let (Some(board), Some(state)) = (&o.board, &o.state) {
            fill_board(&mut hud, board, state, &self.view());
        }
        set_hud(hud);
    }

    fn stop(&mut self, message: String) {
        // Dropping the web channel also detaches callbacks and its interval.
        // The native reader keeps its existing lifetime.
        #[cfg(target_arch = "wasm32")]
        drop(self.net.take());
        self.inbox.0.clear();
        self.cfg.password = None;
        self.ui.settle();
        self.online.pending = false;
        self.stopped = Some(message);
    }

    fn unconfirmed(&self) -> String {
        let mut message =
            "Entry was not confirmed. Check the tables before trying again.".to_owned();
        if self.request_sent && self.cfg.create {
            message.push_str(" Your table may already be listed and its name taken. Wait and refresh, or use another name.");
        }
        message
    }

    fn refusal(&self, reason: &str) -> String {
        let reason = match reason.trim() {
            "" => "entry refused",
            text => text,
        };
        let stop = if reason.ends_with(['.', '!', '?']) {
            ""
        } else {
            "."
        };
        if !self.request_sent {
            return format!("Couldn’t connect: {reason}{stop}");
        }
        let verb = if self.cfg.create { "create" } else { "join" };
        format!("Couldn’t {verb} ‘{}’: {reason}{stop}", self.cfg.lobby)
    }

    // Consume every reply preceding a close. A Joined settles membership
    // even if neither the roster nor the first board has arrived yet.
    fn admission(&mut self, status: &Status, cancel: bool) -> Option<C2S> {
        let mut refusal = None;
        while let Some(message) = self.inbox.pop() {
            if let S2C::Rejected { reason } = &message
                && self.online.screen == Screen::Browsing
            {
                refusal = Some(self.refusal(reason));
            }
            if matches!(message, S2C::State { .. } | S2C::Rejected { .. }) {
                self.ui.settle();
            }
            self.online.apply(message);
        }
        if self.online.screen == Screen::Lobby {
            if let Status::Closed(reason) = status {
                let ended = match self.online.phase {
                    kings_core::proto::Phase::Waiting => "Connection to the table ended.",
                    kings_core::proto::Phase::Playing => {
                        "Connection lost. This seat cannot be resumed."
                    }
                    kings_core::proto::Phase::Finished => "Connection ended after the game.",
                };
                self.stop(format!("{reason} {ended}").trim().to_owned());
            }
            return None;
        }
        if let Some(reason) = refusal {
            self.stop(reason);
        } else if let Status::Closed(reason) = status {
            self.stop(format!("{reason} {}", self.unconfirmed()).trim().to_owned());
        } else if cancel {
            self.stop(self.unconfirmed());
        } else if *status == Status::Open && !self.request_sent && self.online.welcomed {
            self.request_sent = true;
            let name = self.cfg.lobby.clone();
            let password = self.cfg.password.take();
            return Some(if self.cfg.create {
                C2S::CreateLobby { name, password }
            } else {
                C2S::JoinLobby { name, password }
            });
        }
        None
    }

    fn retry(&mut self, commands: Vec<UiCmd>) {
        if self.net.is_some() {
            return;
        }
        let mut commands = commands.into_iter();
        let Some(UiCmd::RetryOnline(config)) =
            commands.find(|cmd| matches!(cmd, UiCmd::RetryOnline(_)))
        else {
            return;
        };
        if commands.any(|cmd| cmd == UiCmd::CancelOnline) {
            *self = Self::new(config, self.meshes, None);
            self.stop(self.unconfirmed());
            return;
        }
        // Keep only the mesh ids. An opening error belongs to the new
        // Browsing attempt, even if the previous one ended in a game.
        let meshes = self.meshes;
        *self = Self::connect(config.clone(), meshes).unwrap_or_else(|_| {
            let mut next = Self::new(config, meshes, None);
            next.stop("Could not open a connection. Refresh the tables and try again.".into());
            next
        });
    }

    fn table_input(&mut self, commands: Vec<UiCmd>, keys: CursorKeys) {
        for cmd in commands {
            match cmd {
                UiCmd::Click(x, y) => {
                    if let Some(t) = Tile::new(x, y) {
                        self.click(t);
                    }
                }
                UiCmd::Start if self.online.can_start => {
                    if let Some(net) = &self.net {
                        self.online.notice = None;
                        net.send(&C2S::Start);
                    }
                }
                UiCmd::Clear => self.ui.clear(),
                UiCmd::Start | UiCmd::CancelOnline | UiCmd::RetryOnline(_) => {}
            }
        }
        match self.cursor.step(keys, self.local_seat()) {
            Some(CursorCmd::Click(t)) => self.click(t),
            Some(CursorCmd::Clear) => self.ui.clear(),
            None => {}
        }
    }

    fn advance(&mut self, status: &Status, commands: Vec<UiCmd>, keys: CursorKeys, dt: f32) {
        let ready = self.online.screen == Screen::Lobby
            && self.online.my_seat.is_some()
            && self.online.state.is_some();
        let cancel = commands.contains(&UiCmd::CancelOnline);
        if let Some(request) = self.admission(status, cancel)
            && let Some(net) = &self.net
        {
            net.send(&request);
        }
        if self.stopped.is_some() {
            return;
        }
        self.online.tick(dt);
        // Input queued before Joined (or the initial roster/state pair)
        // cannot become a table action in the frame that admits us.
        if ready && self.online.my_seat.is_some() && *status == Status::Open {
            self.table_input(commands, keys);
        } else {
            self.cursor.sync(keys);
        }
    }
}

impl EmberGame for OnlineGame {
    fn update(&mut self, input: &InputState, dt: f32) -> Frame {
        let dt = dt.clamp(0.0, 0.1);
        let commands = game::drain_cmds();
        let keys = CursorKeys::read(input);
        let mut connected = false;
        if self.stopped.is_some() {
            self.retry(commands);
            self.cursor.sync(keys);
        } else if let Some(net) = &mut self.net {
            // The native reader may post a reply then close between these
            // calls. Sampling first prevents the close overtaking its reply.
            let status = net.status();
            self.inbox.pump(net);
            self.advance(&status, commands, keys, dt);
            connected = status == Status::Open;
        }

        self.cam.retarget(self.local_seat());
        let camera = self.cam.tick(dt);
        self.publish(connected);
        let empty = game::empty_state();
        let state = self.online.state.as_ref().unwrap_or(&empty);
        game::scene(state, &self.meshes, &self.view(), camera)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kings_core::board::{setup, to_state};
    use kings_core::proto::{Formation, Phase, PlayerMeta};

    const CONFIG: &str =
        r#"{"ws":"ws://example.invalid","lobby":"court","password":"private","create":true}"#;

    fn attempt() -> OnlineGame {
        let (_, meshes) = game::build_meshes();
        OnlineGame::new(Config::from_json(CONFIG).unwrap(), meshes, None)
    }

    fn joined() -> S2C {
        S2C::Joined {
            id: 1,
            lobby: "court".into(),
        }
    }

    fn rejected() -> S2C {
        S2C::Rejected {
            reason: "try another".into(),
        }
    }

    fn closed() -> Status {
        Status::Closed("Server stopped responding.".into())
    }

    #[test]
    fn admission_sends_once_and_a_refusal_beats_cancel_and_close() {
        let mut game = attempt();
        assert_eq!(game.admission(&Status::Open, false), None);
        game.online.welcomed = true;
        assert_eq!(
            game.admission(&Status::Open, false),
            Some(C2S::CreateLobby {
                name: "court".into(),
                password: Some("private".into())
            })
        );
        assert!(game.cfg.password.is_none());
        assert_eq!(game.admission(&Status::Open, false), None);
        game.inbox.0.push_back(rejected());
        assert_eq!(game.admission(&closed(), true), None);
        game.publish(false);
        let hud = game::hud();
        assert_eq!(hud.screen, Screen::Browsing);
        assert_eq!(
            hud.notice.as_deref(),
            Some("Couldn’t create ‘court’: try another.")
        );
        assert!(!hud.connected);
        assert!(!game::state_json().contains("private"));
    }

    #[test]
    fn before_send_a_rejection_is_a_setup_error_and_cancel_prevents_sending() {
        let mut game = attempt();
        game.inbox.0.push_back(rejected());
        assert_eq!(game.admission(&Status::Open, false), None);
        assert_eq!(
            game.stopped.as_deref(),
            Some("Couldn’t connect: try another.")
        );
        let mut game = attempt();
        game.advance(
            &Status::Connecting,
            vec![UiCmd::Start, UiCmd::CancelOnline],
            CursorKeys::default(),
            0.0,
        );
        assert!(!game.request_sent);
        assert!(game.cfg.password.is_none());
        assert!(game.stopped.unwrap().starts_with("Entry was not confirmed"));
    }

    #[test]
    fn join_refusals_keep_the_reason_and_one_sentence_ending() {
        let mut game = attempt();
        assert_eq!(game.refusal(""), "Couldn’t connect: entry refused.");
        game.cfg.create = false;
        game.request_sent = true;
        for reason in ["wrong password", " wrong password. "] {
            assert_eq!(
                game.refusal(reason),
                "Couldn’t join ‘court’: wrong password."
            );
        }
        assert_eq!(game.refusal(" "), "Couldn’t join ‘court’: entry refused.");
    }

    #[test]
    fn unanswered_creation_may_still_occupy_its_name() {
        for status in [Status::Open, closed()] {
            let mut game = attempt();
            game.online.welcomed = true;
            assert!(game.admission(&Status::Open, false).is_some());
            game.inbox.0.push_back(S2C::Pong { nonce: 1 });
            assert!(game.admission(&status, status == Status::Open).is_none());
            let note = game.stopped.unwrap();
            assert!(note.contains("name taken"));
            assert_eq!(note.contains("stopped responding"), status != Status::Open);
        }
    }

    #[test]
    fn joined_before_loss_is_a_lost_table_even_without_a_roster() {
        let mut game = attempt();
        game.request_sent = true;
        game.inbox.0.push_back(joined());
        assert!(game.admission(&closed(), true).is_none());
        game.publish(false);
        let hud = game::hud();
        assert_eq!(hud.screen, Screen::Lobby);
        assert_eq!(hud.me, None);
        assert!(hud.notice.unwrap().contains("table ended"));
        assert!(!hud.connected && !hud.can_start);
    }

    #[test]
    fn admission_discards_browsing_input_and_loss_disables_a_pending_turn() {
        let mut game = attempt();
        game.cfg.create = false;
        game.online.welcomed = true;
        assert!(matches!(
            game.admission(&Status::Open, false),
            Some(C2S::JoinLobby { .. })
        ));
        game.inbox.0.extend([
            joined(),
            S2C::Roster {
                creator: 1,
                roster: vec![PlayerMeta {
                    id: 1,
                    seat: 0,
                    handle: "player".into(),
                }],
            },
            S2C::State {
                board: to_state(&setup([true; 4], [Formation::DEFAULT; 4])),
            },
            S2C::Phase {
                phase: Phase::Playing,
                winner: None,
                end: None,
            },
        ]);
        let held = CursorKeys {
            click: true,
            ..CursorKeys::default()
        };
        game.advance(
            &Status::Open,
            vec![UiCmd::CancelOnline, UiCmd::Start, UiCmd::Click(3, 3)],
            held,
            0.0,
        );
        game.advance(&Status::Open, vec![], held, 0.0);
        assert!(game.stopped.is_none() && game.ui.selected().is_none());
        game.click(Tile::at(3, 3));
        assert!(game.ui.selected().is_some());
        game.online.pending = true;
        game.inbox.0.push_back(rejected());
        game.advance(&Status::Open, vec![], CursorKeys::default(), 0.0);
        game.publish(true);
        let hud = game::hud();
        assert!(hud.connected && !hud.pending && hud.my_turn);
        assert_eq!(hud.notice.as_deref(), Some("try another"));
        assert!(hud.sel.is_none());
        game.online.pending = true;
        game.online.can_start = true;
        game.advance(
            &closed(),
            vec![UiCmd::Click(3, 3)],
            CursorKeys::default(),
            0.1,
        );
        game.publish(false);
        let lost = game::hud();
        assert!(!lost.connected && !lost.my_turn && !lost.pending && !lost.can_start);
        assert_eq!(lost.left_ms, hud.left_ms);
        assert_eq!(lost.pieces, hud.pieces);
        assert!(lost.notice.unwrap().contains("cannot be resumed"));
    }

    #[test]
    fn a_retry_replaces_the_snapshot_before_update_and_can_itself_be_cancelled() {
        let mut game = attempt();
        publish_connecting();
        assert!(!queue_retry(CONFIG).unwrap());
        game.online.apply(joined());
        game.stop("ended".into());
        game.publish(false);
        assert!(queue_retry("{}").is_err());
        assert_eq!(game::hud().notice.as_deref(), Some("ended"));
        game::push_cmd(UiCmd::Click(3, 3));
        assert!(queue_retry(CONFIG).unwrap());
        assert!(!queue_retry(CONFIG).unwrap());
        let hud = game::hud();
        assert_eq!(hud.screen, Screen::Browsing);
        assert!(!hud.connected && hud.notice.is_none());
        queue_cancel();
        let commands = game::drain_cmds();
        assert_eq!(commands.len(), 3);
        assert!(!format!("{commands:?}").contains("private"));
        game.retry(commands);
        assert_eq!(game.online.screen, Screen::Browsing);
        assert!(game.stopped.unwrap().contains("not confirmed"));
        assert!(game.cfg.password.is_none());
    }

    #[test]
    fn config_parses_the_pages_json() {
        let c = Config::from_json(
            r#"{"ws":"ws://x:1","handle":"ender","lobby":"court","password":"p","create":true}"#,
        )
        .unwrap();
        assert_eq!(c.ws, "ws://x:1");
        assert_eq!(c.handle, "ender");
        assert_eq!(c.lobby, "court");
        assert_eq!(c.password.as_deref(), Some("p"));
        assert!(c.create);
    }

    #[test]
    fn config_fills_in_sensible_defaults() {
        let c = Config::from_json(r#"{"ws":"ws://x:1"}"#).unwrap();
        assert_eq!(c.handle, "player");
        assert_eq!(c.lobby, "court");
        assert!(
            c.password.is_none(),
            "an absent password must not become Some(\"\")"
        );
        assert!(!c.create);
    }

    /// An empty password string from a form field is "no password", not a
    /// password that happens to be empty; otherwise every join to an open
    /// lobby carries a credential the server then compares against None.
    #[test]
    fn an_empty_password_field_means_no_password() {
        let c = Config::from_json(r#"{"ws":"ws://x:1","password":""}"#).unwrap();
        assert!(c.password.is_none());
    }

    #[test]
    fn a_config_without_a_url_is_refused() {
        assert!(Config::from_json(r#"{"handle":"x"}"#).is_err());
        assert!(Config::from_json("not json").is_err());
    }
}
