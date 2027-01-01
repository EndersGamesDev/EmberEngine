//! The online mode's `EmberGame`: pump the socket, predict, render.
//!
//! Lobby *browsing* is not here. The page opens its own short-lived socket to
//! list lobbies — exactly as the arena page does — and then calls
//! `start_online` with the one the player picked. That keeps the engine loop
//! out of the menu business and means the browser works from a frozen page
//! even when this build's protocol has moved on.

use std::cell::{Cell, RefCell};

use ember_engine::{EmberGame, Frame, InputState, KeyCode, PadButton};
use fire_core::car::CarInput;
use fire_core::proto::{C2S, Phase, PlayerMeta, S2C};
use fire_core::sim::FixedStep;

use crate::game::{self, Chase, Hud, Meshes};
use crate::net::{Inbox, Net, Status};
use crate::online::Online;

thread_local! {
    static ONLINE_STATUS: RefCell<String> = const { RefCell::new(String::new()) };
    static ONLINE_VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    static READY_REQUEST: Cell<bool> = const { Cell::new(false) };
}

/// Local page state. Keep the roster out of the copyable driving telemetry.
#[derive(serde::Serialize)]
#[serde(tag = "phase", rename_all = "lowercase")]
enum View {
    Joining,
    Waiting {
        lobby: String,
        slot: u8,
        creator: bool,
        roster: Vec<PlayerMeta>,
        action: Option<&'static str>,
    },
    Countdown,
    Racing {
        live_start: bool,
    },
    Finished,
    Failed,
}

pub(crate) fn reset_view() {
    READY_REQUEST.set(false);
    ONLINE_VIEW.set(None);
    ONLINE_STATUS.set(String::new());
}

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn view_json() -> String {
    ONLINE_VIEW.with_borrow(|v| {
        serde_json::to_string(v).unwrap_or_else(|_| r#"{"phase":"failed"}"#.into())
    })
}

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn request_ready() {
    ONLINE_VIEW.with_borrow(|view| {
        if matches!(
            view,
            Some(View::Waiting {
                action: Some(_),
                ..
            })
        ) {
            READY_REQUEST.set(true);
        }
    });
}

/// Actionable connection state for the page; empty while racing normally.
#[must_use]
pub fn status() -> String {
    ONLINE_STATUS.with(|value| value.borrow().clone())
}

/// What the page hands to `start_online`.
#[derive(Debug, Clone)]
pub struct Config {
    pub ws: String,
    pub handle: String,
    pub lobby: String,
    pub password: Option<String>,
    /// Create the lobby rather than join an existing one.
    pub create: bool,
    /// Garage vehicle profile, validated before being sent to the server.
    pub vehicle: u8,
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
                "driver".into()
            } else {
                handle.to_string()
            },
            lobby: if lobby.is_empty() {
                "castle".into()
            } else {
                lobby.to_string()
            },
            password,
            vehicle: v
                .get("vehicle")
                .and_then(serde_json::Value::as_u64)
                .filter(|value| *value < 3)
                .map_or(0, |value| u8::try_from(value).unwrap_or(0)),
            create: v
                .get("create")
                .is_some_and(|value| value.as_bool() == Some(true)),
        })
    }
}

/// Edge state and an unconsumed press across render frames without sim ticks.
#[derive(Default)]
struct PressLatch {
    was_down: bool,
    pending: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vote {
    Selecting,
    Selected,
    Queued,
}

struct Grid {
    creator: bool,
    vehicle: u8,
    vote: Vote,
    overflows: u64,
}

impl Grid {
    const fn new(creator: bool, vehicle: u8) -> Self {
        Self {
            creator,
            vehicle,
            vote: Vote::Selecting,
            overflows: 0,
        }
    }

    fn offers_start(&self, state: &Online) -> bool {
        self.creator && self.vote == Vote::Selected && state.waiting()
    }

    fn view(&self, state: &Online) -> View {
        if state.notice.is_some() {
            return View::Failed;
        }
        let Some(slot) = state.my_slot else {
            return View::Joining;
        };
        if state.local_finished() {
            return View::Finished;
        }
        match state.phase {
            Phase::Waiting if state.waiting() => View::Waiting {
                lobby: state.lobby_name.clone().unwrap_or_default(),
                slot,
                creator: self.creator,
                roster: state.roster.clone(),
                action: self.offers_start(state).then_some("start"),
            },
            Phase::Waiting => View::Joining,
            Phase::Countdown => View::Countdown,
            Phase::Racing => View::Racing {
                live_start: state.live_start(),
            },
            Phase::Finished => View::Finished,
        }
    }

    // Consume a press only if the same admission still offers the action
    // after draining. A successful send means queued, never acknowledged.
    fn update<T>(
        &mut self,
        state: &mut Online,
        inbox: &mut Inbox,
        (status, overflows): (Status, u64),
        pressed: bool,
        connection: &mut Option<T>,
        mut send: impl FnMut(&T, &C2S) -> bool,
    ) {
        let Some(net) = connection.as_ref() else {
            return;
        };
        let mut start = pressed && self.offers_start(state);
        while let Some(message) = inbox.pop() {
            if matches!(message, S2C::Joined { .. }) {
                self.vote = Vote::Selecting;
                start = false;
            }
            state.apply(message);
        }
        if overflows > self.overflows {
            state.silence_start();
            self.overflows = overflows;
        }
        match status {
            Status::Closed(reason) => state.notice = Some(format!("Connection lost: {reason}")),
            Status::Open if state.waiting() => self.queue(state, start, |msg| send(net, msg)),
            Status::Connecting | Status::Open => {}
        }
        if state.notice.is_some() {
            // Stop keepalives too, so a failed grid send cannot hold a seat.
            *connection = None;
        }
    }

    fn queue(&mut self, state: &mut Online, start: bool, mut send: impl FnMut(&C2S) -> bool) {
        if self.vote == Vote::Selecting {
            if !send(&C2S::SelectVehicle {
                vehicle: self.vehicle,
            }) {
                state.notice = Some("Connection lost while selecting the car.".into());
                return;
            }
            self.vote = Vote::Selected;
        }
        if self.vote == Vote::Selected && (!self.creator || start) {
            if send(&C2S::Ready { ready: true }) {
                self.vote = Vote::Queued;
            } else {
                state.notice = Some("Connection lost while sending Ready.".into());
            }
        }
    }
}

#[derive(Default)]
struct DrivingInputs {
    boost: PressLatch,
    item: PressLatch,
    recover_was_down: bool,
    clock: FixedStep,
}

pub struct OnlineGame {
    net: Option<Net>,
    inbox: Inbox,
    state: Online,
    ids: Meshes,
    chase: Chase,
    inputs: DrivingInputs,
    grid: Grid,
    enter_was_down: bool,
}

impl OnlineGame {
    /// Connect the online game to its configured server.
    ///
    /// # Errors
    ///
    /// Returns an error if the networking backend cannot start the connection.
    pub fn connect(cfg: &Config, ids: Meshes) -> Result<Self, String> {
        reset_view();
        ONLINE_STATUS.set("Connecting to race server...".into());
        ONLINE_VIEW.set(Some(View::Joining));
        let net = Net::connect_session(
            &cfg.ws,
            &cfg.handle,
            &cfg.lobby,
            cfg.password.clone(),
            cfg.create,
        )?;
        let state = Online::new();
        let chase = Chase::new(&state.race.racers[0].car);
        Ok(Self {
            net: Some(net),
            inbox: Inbox::default(),
            state,
            ids,
            chase,
            inputs: DrivingInputs::default(),
            grid: Grid::new(cfg.create, cfg.vehicle),
            enter_was_down: false,
        })
    }

    fn publish_hud(&self, lights: f32) {
        let view = self.grid.view(&self.state);
        let message = match &view {
            View::Failed => self.state.notice.clone().unwrap_or_default(),
            View::Joining => "Joining the grid…".into(),
            View::Waiting {
                action: Some(_), ..
            } if !cfg!(target_arch = "wasm32") => "Press Enter when ready to start.".into(),
            View::Waiting { .. } => "Waiting for the race to start.".into(),
            _ => String::new(),
        };
        ONLINE_STATUS.set(message);
        ONLINE_VIEW.set(Some(view));
        let me = usize::from(self.state.my_slot.unwrap_or(0));
        let racer = self.state.race.racers.get(me);
        let place = self
            .state
            .results
            .as_ref()
            .and_then(|o| o.iter().position(|&i| usize::from(i) == me))
            .map_or_else(
                || {
                    self.state
                        .race
                        .standings()
                        .iter()
                        .position(|&i| i == me)
                        .unwrap_or(0)
                        + 1
                },
                |position| position + 1,
            );
        game::set_hud(Hud {
            speed_kmh: racer.map_or(0.0, |r| r.car.speed() * 3.6),
            lap: racer.map_or(0, |r| r.lap.lap.min(self.state.race.laps_to_win)),
            laps_total: self.state.race.laps_to_win,
            place,
            // Cars on the grid, not humans in the roster. The server fills
            // every unclaimed slot with an AI, so a lobby of one still races
            // a field of eight — and "P8 of 1" is not a position.
            racers: self.state.race.racers.len(),
            boost_charges: racer.map_or(0, |r| r.car.boost_charges),
            boosting: racer.is_some_and(|r| r.car.boosting()),
            drifting: racer.is_some_and(|r| r.car.drift > 0.25),
            countdown: lights,
            finished: self.state.local_finished(),
            item: racer.map_or(0, |r| r.car.item),
            vehicle: racer.map_or(self.grid.vehicle, |r| r.car.vehicle),
            gear: racer.map_or(0, |r| game::display_gear(&r.car)),
            race_time: racer
                .and_then(|r| r.finish_time)
                .unwrap_or(self.state.race.elapsed),
            drift_charge: racer.map_or(0.0, |r| r.car.drift_charge),
            shield: racer.map_or(0.0, |r| r.car.shield_left),
            grip: racer.map_or(0.0, |r| r.car.grip_left),
            hit: racer.map_or(0.0, |r| r.car.hit_left),
        });
    }
}

impl EmberGame for OnlineGame {
    fn update(&mut self, input: &InputState, dt: f32) -> Frame {
        let dt = dt.clamp(0.0, 0.05);

        let enter = !cfg!(target_arch = "wasm32") && input.down(KeyCode::Enter);
        let pressed = READY_REQUEST.take() || (enter && !self.enter_was_down);
        self.enter_was_down = enter;
        if let Some(net) = &mut self.net {
            self.inbox.pump(net);
            self.grid.update(
                &mut self.state,
                &mut self.inbox,
                (net.status(), net.diagnostics().transport.inbox_overflows),
                pressed,
                &mut self.net,
                Net::try_send,
            );
        }

        if let Some(net) = &self.net {
            self.inputs
                .step_frame(&mut self.state, input, dt, |msg| net.send(msg));
        }

        let me = usize::from(self.state.my_slot.unwrap_or(0));
        let camera = self.chase.update(&self.state.race.racers[me].car, dt);
        let lights = self.state.lights();
        self.publish_hud(lights);
        game::scene_with_lights(&self.state.race, &self.ids, camera, lights)
    }
}

impl DrivingInputs {
    fn step_frame(
        &mut self,
        state: &mut Online,
        input: &InputState,
        dt: f32,
        mut send: impl FnMut(&C2S),
    ) {
        let recover_down =
            input.down(KeyCode::KeyR) || input.pad().is_some_and(|pad| pad.down(PadButton::North));
        if recover_down && !self.recover_was_down && state.driving() {
            send(&C2S::Recover);
        }
        self.recover_was_down = recover_down;

        let mut mine = game::read_input(input, &mut self.boost.was_down, &mut self.item.was_down);
        self.boost.pending |= mine.boost;
        self.item.pending |= mine.use_item;
        let ticks = self.clock.ticks(dt);
        if state.my_slot.is_some() && state.phase == Phase::Racing {
            // Keep one input per tick even after our finish. Prediction and
            // replay coast our car on idle input while the other cars race.
            // Recording once per render frame would change the replay length.
            for _ in 0..ticks {
                // A press survives a zero-tick render frame and is consumed
                // only once when a later frame catches up multiple ticks.
                mine.boost = std::mem::take(&mut self.boost.pending);
                mine.use_item = std::mem::take(&mut self.item.pending);
                send(&state.make_input(mine));
                state.predict_tick(mine);
            }
        } else {
            self.boost.pending = false;
            self.item.pending = false;
            // Still keep the connection alive while waiting on the grid.
            send(&state.make_input(CarInput::default()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fire_core::proto::CarState;

    fn admission() -> S2C {
        S2C::Joined {
            lobby: "a \"quoted\" lobby".into(),
            id: 1,
            slot: 1,
            laps: 3,
            roster: vec![PlayerMeta {
                id: 1,
                slot: 1,
                handle: "<driver>".into(),
            }],
        }
    }

    const fn phase(phase: Phase, countdown: f32) -> S2C {
        S2C::Phase { phase, countdown }
    }

    fn grid_frame(
        grid: &mut Grid,
        state: &mut Online,
        messages: Vec<S2C>,
        press: bool,
    ) -> Vec<C2S> {
        let mut sent = Vec::new();
        grid.update(
            state,
            &mut Inbox(messages.into()),
            (Status::Open, 0),
            press,
            &mut Some(()),
            |(), m| {
                sent.push(m.clone());
                true
            },
        );
        sent
    }

    #[test]
    fn finished_car_keeps_one_input_per_tick_and_predicts_remote_motion() {
        use fire_core::car::DT;

        let mut state = Online::new();
        state.apply(admission());
        state.apply(phase(Phase::Racing, 0.0));
        state.apply(S2C::State {
            tick: 600,
            elapsed: 10.0,
            cars: vec![
                CarState {
                    id: 1,
                    finish_tick: Some(600),
                    ..CarState::default()
                },
                CarState {
                    id: 0,
                    vx: 30.0,
                    ..CarState::default()
                },
            ],
            pickups: vec![],
            projectiles: vec![],
            hazards: vec![],
        });
        assert!(state.local_finished());
        assert!(!state.driving());
        let keys = [KeyCode::KeyW, KeyCode::KeyR];
        let input = InputState::from_parts(&keys, &[], (0.0, 0.0), None);
        let mut inputs = DrivingInputs::default();
        // Two frames at 120 Hz, then one at 30 Hz, with no new snapshot.
        let half = 0.5 * DT;
        let frames = [(half, 0, 0.0), (half, 1, 0.5), (2.0 * DT, 2, 1.5)];
        for (dt, ticks, x) in frames {
            let mut sent = 0;
            inputs.step_frame(&mut state, &input, dt, |msg| {
                assert!(matches!(msg, C2S::Input { .. }));
                sent += 1;
            });
            assert_eq!(sent, ticks);
            assert_eq!(state.race.racers[0].car.pos.x, x);
            assert_eq!(state.my_car().unwrap().speed(), 0.0);
        }
    }

    #[test]
    fn grid_selects_once_and_only_the_creator_must_press() {
        for creator in [true, false] {
            reset_view();
            let mut grid = Grid::new(creator, 2);
            let mut state = Online::new();
            request_ready();
            assert!(!READY_REQUEST.take());
            assert!(grid_frame(&mut grid, &mut state, vec![admission()], true).is_empty());
            assert!(matches!(grid.view(&state), View::Joining));
            let waiting = vec![phase(Phase::Waiting, 3.0)];
            let sent = grid_frame(&mut grid, &mut state, waiting, true);
            assert_eq!(state.lights(), 0.0);
            assert!(matches!(sent[0], C2S::SelectVehicle { vehicle: 2 }));
            if creator {
                assert_eq!(sent.len(), 1);
            } else {
                assert!(matches!(&sent[1..], [C2S::Ready { ready: true }]));
            }
            assert!(grid_frame(&mut grid, &mut state, vec![], false).is_empty());
            ONLINE_VIEW.set(Some(grid.view(&state)));
            let view: serde_json::Value = serde_json::from_str(&view_json()).unwrap();
            assert_eq!(view["lobby"], "a \"quoted\" lobby");
            assert_eq!(view["roster"][0]["handle"], "<driver>");
            request_ready();
            request_ready();
            let pressed = READY_REQUEST.take();
            assert_eq!(pressed, creator);
            assert!(!READY_REQUEST.take());
            let sent = grid_frame(&mut grid, &mut state, vec![], pressed);
            if creator {
                assert!(matches!(&sent[..], [C2S::Ready { ready: true }]));
            } else {
                assert!(sent.is_empty());
            }
            assert!(grid_frame(&mut grid, &mut state, vec![], true).is_empty());
            assert!(!grid.offers_start(&state));
            reset_view();
            assert_eq!(view_json(), "null");
        }
    }

    #[test]
    fn grid_discards_a_press_on_readmission_or_phase_change() {
        let mut grid = Grid::new(true, 0);
        let mut state = Online::new();
        for _ in 0..2 {
            let join = vec![admission(), phase(Phase::Waiting, 3.0)];
            let sent = grid_frame(&mut grid, &mut state, join, true);
            assert!(matches!(&sent[..], [C2S::SelectVehicle { .. }]));
        }
        for (seconds, lights) in [(2.8, 3.0), (1.8, 2.0), (0.8, 1.0)] {
            let update = vec![phase(Phase::Countdown, seconds)];
            assert!(grid_frame(&mut grid, &mut state, update, true).is_empty());
            assert_eq!(state.lights(), lights);
        }
        let go = vec![phase(Phase::Racing, 0.0)];
        assert!(grid_frame(&mut grid, &mut state, go, true).is_empty());
        assert!(state.live_start());
        assert_eq!(state.lights(), 0.0);
        for late in [Phase::Countdown, Phase::Racing, Phase::Finished] {
            let join = vec![admission(), phase(late, 0.0)];
            assert!(grid_frame(&mut grid, &mut state, join, true).is_empty());
            assert!(!state.live_start());
        }
    }

    #[test]
    fn grid_failure_ends_sends_and_hides_the_action() {
        for fail_at in [1, 2] {
            let mut grid = Grid::new(false, 0);
            let mut state = Online::new();
            let mut calls = 0;
            let mut inbox = Inbox([admission(), phase(Phase::Waiting, 3.0)].into());
            let mut connection = Some(());
            for _ in 0..2 {
                grid.update(
                    &mut state,
                    &mut inbox,
                    (Status::Open, 0),
                    false,
                    &mut connection,
                    |(), _| {
                        calls += 1;
                        calls != fail_at
                    },
                );
                assert!(connection.is_none());
            }
            assert_eq!(calls, fail_at);
            let action = if fail_at == 1 { "selecting" } else { "Ready" };
            assert!(state.notice.as_ref().unwrap().contains(action));
            assert!(matches!(grid.view(&state), View::Failed));
            assert!(grid_frame(&mut grid, &mut state, vec![], true).is_empty());
        }
        let mut grid = Grid::new(true, 0);
        let mut state = Online::new();
        let refused = S2C::Rejected {
            reason: "closed".into(),
        };
        assert!(grid_frame(&mut grid, &mut state, vec![refused], true).is_empty());
        assert!(matches!(grid.view(&state), View::Failed));
    }

    #[test]
    fn grid_only_cues_a_start_seen_in_a_fresh_batch() {
        let mut grid = Grid::new(true, 0);
        let mut state = Online::new();
        let mut connection = Some(());
        for drops in [0, 1, 1] {
            let mut inbox = Inbox(
                [
                    admission(),
                    phase(Phase::Countdown, 0.1),
                    phase(Phase::Racing, 0.0),
                ]
                .into(),
            );
            let fresh = drops == grid.overflows;
            grid.update(
                &mut state,
                &mut inbox,
                (Status::Open, drops),
                false,
                &mut connection,
                |(), _| panic!(),
            );
            assert!(state.driving());
            assert_eq!(state.live_start(), fresh);
            assert_eq!(state.lights(), 0.0);
        }
    }

    #[test]
    fn grid_overflow_silences_old_cues_and_close_beats_recovery() {
        let mut grid = Grid::new(false, 0);
        for status in [Status::Open, Status::Closed("gone".into())] {
            let mut state = Online::new();
            let mut inbox = Inbox([admission(), phase(Phase::Countdown, 2.8)].into());
            let drops = grid.overflows + 1;
            let mut connection = Some(());
            grid.update(
                &mut state,
                &mut inbox,
                (Status::Open, drops),
                false,
                &mut connection,
                |(), _| panic!(),
            );
            assert_eq!(state.lights(), 0.0);
            inbox.0.push_back(S2C::State {
                tick: 800,
                elapsed: 0.1,
                cars: vec![CarState {
                    id: 1,
                    ..CarState::default()
                }],
                pickups: vec![],
                projectiles: vec![],
                hazards: vec![],
            });
            let open = status == Status::Open;
            grid.update(
                &mut state,
                &mut inbox,
                (status, drops),
                true,
                &mut connection,
                |(), _| panic!(),
            );
            assert_eq!(connection.is_some(), open);
            assert_eq!(state.driving(), open);
            assert_eq!(matches!(grid.view(&state), View::Failed), !open);
            assert!(!state.live_start());
        }
    }

    #[test]
    fn config_parses_the_pages_json() {
        let c = Config::from_json(
            r#"{"ws":"ws://x:1","handle":"ender","lobby":"castle","password":"p","create":true}"#,
        )
        .unwrap();
        assert_eq!(c.ws, "ws://x:1");
        assert_eq!(c.handle, "ender");
        assert_eq!(c.lobby, "castle");
        assert_eq!(c.password.as_deref(), Some("p"));
        assert!(c.create);
        assert_eq!(c.vehicle, 0);
    }

    #[test]
    fn config_fills_in_sensible_defaults() {
        let c = Config::from_json(r#"{"ws":"ws://x:1"}"#).unwrap();
        assert_eq!(c.handle, "driver");
        assert_eq!(c.lobby, "castle");
        assert!(
            c.password.is_none(),
            "an absent password must not become Some(\"\")"
        );
        assert!(!c.create);
    }

    /// An empty password string from a form field is "no password", not a
    /// password that happens to be empty — otherwise every join to an open
    /// lobby carries a credential the server then compares against None.
    #[test]
    fn an_empty_password_field_means_no_password() {
        let c = Config::from_json(r#"{"ws":"ws://x:1","password":""}"#).unwrap();
        assert!(c.password.is_none());
    }

    #[test]
    fn config_validates_vehicle_selection() {
        assert_eq!(
            Config::from_json(r#"{"ws":"ws://x","vehicle":2}"#)
                .unwrap()
                .vehicle,
            2
        );
        assert_eq!(
            Config::from_json(r#"{"ws":"ws://x","vehicle":3}"#)
                .unwrap()
                .vehicle,
            0
        );
        assert_eq!(
            Config::from_json(r#"{"ws":"ws://x","vehicle":-1}"#)
                .unwrap()
                .vehicle,
            0
        );
    }

    #[test]
    fn a_config_without_a_url_is_refused() {
        assert!(Config::from_json(r#"{"handle":"x"}"#).is_err());
        assert!(Config::from_json("not json").is_err());
    }
}
