# Arena bridge source

`online.rs` defines the shared start configuration and `hud.rs` defines the serialized HUD snapshot. `lib.rs` registers both records for host-side boundary generation. Client policy, match-state projection and DOM publication stay in `crates/arena`.
