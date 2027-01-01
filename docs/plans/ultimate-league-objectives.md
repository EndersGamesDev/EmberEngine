# UltimateLegue — reading the Courts and the bases

The first improvement to Crystalforge should help a player decide when to leave the lane, when to push with a wave and how far to retreat. Those decisions matter with every champion in practice and online. Today a player who missed the capture message can see a boon ticking without knowing which team has it. At home the player can stand inside the painted circle and miss the fountain's recovery bonus. At the other end of the lane the enemy core can open fire two units before the player reaches the circle.

Give each Court a permanent place on the live match display and draw the two different boundaries on the ground. The working assumption is that both teams can read the objective information already delivered to their clients. Keep the existing combat, rewards, bot choices, camera controls and whole-map visibility. The clocks can follow revised durations while each boon expires before its Court returns. Changes to rewards would also need a review of the guide and display text.

Source locations refer to `cebb5ce6302d10fcbb04652099dd3fd7e34d5992`. The [catalog](../../web/games.json) at lines 368–409 and the [League release entry](../../CHANGELOG.md#ultimatelegue-league) at lines 660–666 identify live slot `v4`, game version `2.1.0` and protocol 2. The story landing's Play links (`web/games/league/index.html:21,35,261`) still lead to this slot. Short page paths below are relative to `web/games/league/v4/`. Short Rust paths are relative to `src/` in the named crate.

## Court availability and team boons

Read across a row to learn what the Court gives, whether to go there now and who benefits from the last capture. These are sample readings just after Red takes North for the first time.

|Court on screen|Reward|Availability|Active boon|
|---|---|---|---|
|South · upper|+15 haste, +15% gold|Available|No boon|
|North · lower|+12% damage|Returns 2:30|Red boon 1:40|

Keep the rows in that spatial order even for Red. In `league-core`, `Match::spawn_armies` puts North at (0, +16) and South at (0, −16) using `data::COURT_POS` (`crates/league-core/src/data.rs:12–13`, `crates/league-core/src/sim.rs:544–585`). In `league`, `scene::camera_for` looks toward negative Z and `ground_point_inverts_project` checks the screen direction (`crates/league/src/scene.rs:74–97,2654–2675`). The page's `drawMini` also maps increasing Z downward (`ui.ts.j2:1476–1497`). Swapping the landmarks to fit compass intuition would put the label on the wrong reward.

**Availability belongs to the Court.** Read the seconds remaining from `court` in the same snapshot as its unit. Identify each landmark by `league-core`'s `Kind::code` (`sim.rs:44–54,711–715`). Both are neutral (team 2) and the unit list can change order.

|Court|Unit kind in `units`|Index in `court`|Value to find in `boon`|
|---|---|---|---|
|North|4|0|1|
|South|5|1|2|

**The boon belongs to a team.** For team index 0 (Blue) and 1 (Red), look up the Court named by `boon[team]` and attach `boonLeft[team]` to that Court's row. Zero means no boon. Print the team name even if only one has a boon. The existing `render` joins two optional symbols and trims the result, so the same lone sword can mean either team (`ui.ts.j2:1390–1401`). The capture feed names the team for only seven seconds (`crates/league/src/world.rs:408–445`, `game.rs:453–461`, `online_game.rs:179–188`).

**Why two clocks matter.** Suppose Red takes South with 130 seconds left on North's respawn. South shows “Returns 2:30” and “Red boon 1:40”. North still shows “Returns 2:10” but now says “No boon”. If Blue took South instead, Red would still have about 1:20 of North. With no replacement, a boon expires about 50 seconds before its Court returns. Capturing a Court confers no permanent ownership. Derive both rows from each accepted snapshot so late entry, skipped frames and replacements need no capture history.

The rules are in `league-core`. `Match::on_death` sets the Court's 150-second clock and overwrites just the winning team's 100-second boon. `Match::step` decrements the arrays independently and `respawn_court` restores the existing unit (`crates/league-core/src/data.rs:21–24`, `sim.rs:950–968,2157–2197,2319–2326`). `deal_damage` applies North's multiplier. `boon_haste`, `boon_gold` and `cast` give South its haste points and gold bonus (`sim.rs:1172–1179,1876–1878,2232–2237`, `kits.rs:90–95`).

**One holder per Court fits the current rules.** The row relies on `data::BOON_SECS < data::COURT_RESPAWN` (`data.rs:23–24`). By the time the opposing team can capture the Court, the previous boon has expired or been replaced. Reserving space for a second holder would crowd the narrow display for a case that cannot occur today. If a boon ever outlasts the respawn, each team could hold that boon with a different time left. In that case show both team names and times on the row and revisit its width and duplicate check.

Share the two short reward strings with `renderGuide` (`ui.ts.j2:1021–1024`). Keep the common payout in the guide to save space. Each living teammate gets 150 base gold before bonuses and 220 XP subject to the level cap (`league-core`, `Match::on_death` and `gain_xp`, `sim.rs:2186–2197,2252–2269`). Retain the guide's advice to right-click a Court explicitly. Attack-move skips it (`index.html:169–171`, `Match::attack_move_target`, `sim.rs:1230–1245`).

### From the snapshot to the page

1. Reuse `league-core`'s `Match::snapshot` and `proto::S2C::State` (`crates/league-core/src/sim.rs:623–625,703–705`, `proto.rs:370–389`). In `league`, both `LocalGame::rebuild_world` and `OnlineGame::apply` populate `World` (`crates/league/src/game.rs:417–450`, `online_game.rs:151–178`). `World::state_json` already emits `court`, `boon`, `boonLeft` and unit tuples of kind, team, X, Z, health percentage and slot. `world::data_json` supplies `rules.boonSeconds` and `rules.courtRespawn` (`world.rs:287–348,382–403`). No new message, timer service or Rust page field is needed.
2. Add `court` as a numeric array to `HudState`, check it with `isNumbers` in `isHud` and use an empty array in `preFrameHud` (`ui.ts.j2:53–57,69–86,168–189`). A missing field or wrong type follows the existing whole-record error path in `pollHud` (`ui.ts.j2:1499–1516`). Clear the strip's dynamic readings on that path and restore them on the next good poll. This keeps the current bridge policy while avoiding a stale countdown.
3. In `render` (`ui.ts.j2:1316–1328,1372–1401`), update the strip before the draft's early return. Hide and clear it outside Live. In Live, reserve space for both rows. While disconnected or before any units arrive, show “Unknown” for both readings on each row. This matters because `OnlineGame::apply` clears the units during a new draft but can retain the old clock arrays until the next State (`online_game.rs:135–175`).
4. For each pair require exactly two finite numbers before using it. Evaluate availability independently of boon ownership. A Court needs one matching neutral unit. Positive health and a nonpositive clock mean “Available”. Zero health and a positive clock mean “Returns” plus time. A missing unit or contradictory reading leaves that availability unknown.
5. Accept boon codes 0, 1 and 2, positive time for active codes and nonpositive time for zero. If both teams claim the same active boon or either team entry is invalid, show “Unknown” for both holders. A valid pair with no holder for a Court gives “No boon” there.
6. Format positive remainders with `fmtTime(Math.ceil(seconds))` (`ui.ts.j2:306`). Treat times beyond the corresponding duration from `rules` as unknown. The simulation can leave a small negative remainder on expiry. Never print negative time or “Returns 0:00”. Repeated snapshots keep their displayed time. After a background pause use the next snapshot. No local countdown runs between polls.

### Layout and interaction

Move `#boons` out of `#topstrip` to the start of `#stage` (`index.html:85–98,134–138`). Put `#ember-root` and `#hud` together in a position-relative field wrapper so the HUD still covers exactly the canvas. Leave the dialogs above the stage. Use two fixed groups of real text elements with persistent names, reward, availability and holder cells. Update changed text in place, use tabular digits, and reserve room for the longest values. Team tint supplements the words Blue and Red. The strip takes no input, adds no focus stops and makes no live announcements every second.

At desktop width put South and North side by side, with the two clocks directly under their respective Court and reward. At 680 CSS pixels and below stack South above North, with one line for name and reward and one for the two readings. Keep the labels visible when `#mini`, `#feed` and `#score` disappear. Retain the regular 16:9 canvas and the offscreen draft size. In document fullscreen give the fixed stage an auto-height strip and the field the remaining height, with the canvas and HUD filling that same field. Replace the canvas's current 100vh override there (`ui.css:204–244,377–397,418–420`). This costs a little fullscreen height. Extending the current unbroken top line would crowd the core bars and selected target at small widths. Verify picking after the resize.

In `drawMini`, add short N and S labels beside the existing Court squares using their projected coordinates. Draw the letters after the units at full alpha, leaving the squares' health shading and the player's outline visible. Keep names and status readable in the strip without relying on the map, hover or colour. The guide should explain both clocks and the upper and lower landmarks.

## What the two lines around the bases mean

Put a cool rectangular outline at home and a warm circular outline at the opposing core. Each player sees one of each. The shapes distinguish their purposes on either team. In the guide's “The lane, Courts and victory” section (`index.html:171`), explain the lines in player terms. “Inside your rectangle, health and mana recover faster. Inside the enemy circle, the core can fire on you. Let your minions go first.” Shopping already works anywhere while alive (`league-core`, `Match::apply_cmd` and `buy`, `crates/league-core/src/sim.rs:762–798,834–866`).

|Boundary|Evidence from the simulation|Drawing proposal|
|---|---|---|
|Home recovery|In `league-core`, `Match::in_own_fountain` tests absolute X offset ≤ 7 **and** absolute Z ≤ 6. `regen_and_buffs` applies 6% maximum health and 5% maximum mana per second inside, with slower regeneration outside (`sim.rs:1110–1123,1162–1169`).|Four thin straight edges. A champion at offsets (6, 6) receives the bonus beyond the old circle. At (0, 6.5) the champion is inside the old circle and misses the bonus.|
|Enemy fire|A living core's `Match::step_core` considers opposing champions and minions at centre distance ≤ 9. Minions take priority, then an existing target within that priority, then distance and ID. Firing also requires a ready attack (`sim.rs:1039–1076,1552–1559,2411–2413`).|A stationary open ring at the acquisition range. It stays visible with an escort. It says nothing about the current target, a shot already in flight or a safe escape.|

### One source for the dimensions

In `league-core`, keep `data::FOUNTAIN_R` and clarify that it measures the X half-extent. Name the existing Z literal `data::FOUNTAIN_HALF_Z` beside it (`crates/league-core/src/data.rs:6–19`). Substitute it for 6.0 in `Match::in_own_fountain` with the same comparisons and evaluation order. A circular healing rule would change both counterexamples above.

The old ring at `scene.rs:695` goes away, but two other uses of `FOUNTAIN_R` remain. In `league-core`, `ai::think` uses `FOUNTAIN_R + 1` for a shopping check around the retreat destination, four units toward the lane from the core (`ai.rs:43–54,77–82`). Leave that box and the spawn point in `Match::fountain_pos` (`sim.rs:609–618`) alone. In `league`, keep the emitted name `rules.fountainRadius` and its value from `FOUNTAIN_R` in `world::data_json` (`world.rs:402`). Renaming that field would change the page interface for no benefit here. The page's `GameData` and `isRules` omit it (`ui.ts.j2:42,114–116`), and the scene reads the dimensions directly from Rust.

In `league`, remove the two radius-seven team rings and the misleading shop comment in `scene::push_ground` (`crates/league/src/scene.rs:681–699`). Keep the plaza art, its decorative rim and the core model. Append the playable boundaries from a small scene drawing function called by `World::decorate_frame` before `feedback::draw` (`crates/league/src/world.rs:236–241,255–268`, `feedback.rs:353–403`). Both `LocalGame::update` and `OnlineGame::update` use that path (`game.rs:467–506`, `online_game.rs:250–314`). This keeps the geometry out of the attack markers and the core's pickable silhouette.

Use the connected Live world and the local champion's `UnitLite.t` from `World::my_unit()`, including during respawn. A missing champion gives no player perspective. Avoid the default Blue fallback in `my_team`. Match cores by kind (6 Blue, 7 Red) and team. Skip an absent or destroyed core. Suppress both guides outside Live or after connection loss. Recompute from the current frame to avoid carrying a perspective across drafts.

- **Home.** Centre the box at the team's signed `data::CORE_X` and Z zero. Intersect its X interval with `[−sim::FIELD_X, sim::FIELD_X]` and its Z interval with `[−data::FIELD_Z, data::FIELD_Z]`. Walking clamps at ±68 along X (`sim.rs:27,1324–1344`). The playable rectangles are Blue X −68 to −55 and Red X 55 to 68, both Z −6 to 6. Only the outer wall clips a unit from the nominal width. Place four unrotated, shadowless box instances with their **outer edges** on those limits. Start with 0.18 units of line width inset into the box. Span the full width along Z's two limits and fill the gap between them at the X ends.
- **Away.** Centre `scene::inset_ring` on the enemy core's snapshot X and Z. Scale both horizontal axes by `data::CORE_ATTACK_RANGE`. Keep the circle round where it continues beyond the back wall. Clamping the radius to the wall would move the lane-facing edge inward by three units. The existing `ring_mesh` has 48 sides and outer radius 1 (`scene.rs:348–375,539–546`). Its outer vertices land on the range and the intervening chords fall short by at most about 0.0193 units at radius 9. The outer edge is the reference for both guides.

Use `scene::ins` and the existing meshes (`scene.rs:484–489,539–570`). Apply `Instance::without_shadow` to the boxes as `inset_ring` does for the circle. Start both lines at Y 0.11 with box thickness 0.02 and the ring's existing vertical scale. This clears the shallow plaza trim and stays below 0.16. Use a bright turquoise box and amber ring with sufficient contrast against the paving. Keep them unfilled and still. The two guides add at most five instances per frame. No new mesh, shader, picking surface, physics body or GPU capability is needed.

## Focused tests

### Compare the drawing with what a tick does

In `league`'s scene tests use the current `points` helper to inspect transformed vertices (`crates/league/src/scene.rs:2552–2573`). Replace the assertion for two seven-unit rings in `scenery_preserves_the_walkable_rectangle_and_has_a_bounded_cost` with absence of the old rings. Retain the ground cost and height checks, `objective_silhouettes_stay_inside_their_authoritative_pick_radii` and `a_full_frame_draws_every_kind_and_stays_finite` (`scene.rs:2576–2643,2705–2816`). Measure the new instances separately because `push_ground` alone will no longer draw the guides.

Build a duel as in the client test `hints_follow_learned_cooldown_mana_and_free_knight_recast_snapshot_rules` (`crates/league/src/feedback.rs:639–650`). Use `league_core::sim::Match::new` with mode 1 and a fixed seed. For this test use `join` and `set_pick` for both slots before `start`. Take the snapshot before the first wave, without bot commands.

Set the test `World` to Live and connected, choose the local slot, pass the snapshot's units through `World::set_units` (`world.rs:163–208`) and call `decorate_frame` on an empty frame with no order or target. Repeat for both slots. Expect four box strips and one ring. Check each strip's endpoints and outer edge against the playable limits above, including the wall and all four corners. Check finite transforms, height and `casts_shadow`. For the ring check the centre, outer vertices in every sector, equal X and Z radii and the chord bound. Use a small float tolerance for transformed vertices, for example 0.0001 world units. Test a missing champion, a dead core, disconnect and return to Select. Keep the existing attack-marker count test at `feedback.rs:604–638`.

Then sample **the measured edges** against independent fresh copies of the duel. Calling the drawing helper twice or comparing two uses of one constant would miss a change to the actual inclusion test.

|Probe|Observation after one `Match::step`|
|---|---|
|Stationary, injured, low-mana champion at the home lane-facing edge, each Z edge and the playable corners, then 0.05 units either side of each reachable crossing|The inclusive edge and inside sample get the fountain health and mana increments. Compare deltas with the rates times `league_core::DT`, allowing float rounding. Outside gets the ordinary rates. At the wall check the last reachable point only. Include (6, 6) toward the lane and (0, 6.5) relative to the core.|
|Sole opposing champion at the measured lane-facing radius, then 0.05 inside and outside, with the core ready|At the edge and inside, the core selects the champion. Check the projectile's `owner` against the core ID and `homing` against the champion ID. Outside, expect no target or projectile from this core. Repeat along Z and on a diagonal toward the lane with the ±0.05 samples to distinguish a circle from a box.|
|Friendly minion added inside enemy range|The ring is unchanged and the enemy core selects the minion first. Reuse the setup in `league-core`'s `core_defense_prefers_minions_has_limited_range_and_emits_visible_projectiles` (`crates/league-core/tests/gameplay.rs:852–892`).|

As a sensitivity check, shrinking just the rendered ring or changing the recovery test to a circle should fail the comparison. Discard those perturbations. Keep the paired test in the client crate so the simulation has no rendering dependency.

### Exercise the Court display through the real writers

Alongside `league-core`'s Blue capture test `court_capture_pays_the_team_and_grants_the_strategic_boon` (`crates/league-core/tests/gameplay.rs:482–497`), start a fresh match with Red taking North, then the same team taking South. Verify replacement, independent respawns and expiry through `Match::snapshot`. Set the relevant remaining time to just below one tick before stepping to exercise expiry without waiting through an entire game.

In `league`'s `rust_writers_supply_page_bridge_fixtures` (`crates/league/tests/bridge_fixtures.rs:6–76,89–115`), add connected Live samples with both Court units and the corresponding clocks from a match. Keep the existing two-unit sample for the disconnected case and also test it with `connected` true to expose missing units. In the emitted page test, extend `FakeCanvasElement` for text drawing and record the label positions. Feed the samples through `bootLeague` and its controlled frames (`ui.test.mts.j2:47–55,133–156,193–206`). Check the displayed words, times, team and map letters after each transition.

In that Rust fixture test, check that `data.rules.boonSeconds` and `data.rules.courtRespawn` in the fixture match `league_core::data::BOON_SECS` and `COURT_RESPAWN` respectively (`world::data_json`, `world.rs:400`). Assert that the first duration is strictly shorter than the second. Equality or reversal should fail with a message to revisit the single holder cell. This tests the display's assumption in the client crate and leaves balance choices with the game.

- Start with both available. Give Red alone North, give the two teams different boons, then exercise the replacement example. Reverse the unit list. Check the same readings for either local team.
- Repeat a snapshot, then skip ahead. Check that a fraction of a second displays 0:01, expiry clears the holder while the Court still counts down, and the restored unit displays “Available”. Enter directly after a capture with no feed history.
- Give both teams the same active boon and check that both holder readings become “Unknown” while availability still follows the Court clocks. Exercise an invalid code, a short array, an invalid field type and recovery on the next valid poll. Disconnect, go through Over and Select and begin another match. Check that the old clocks disappear, the strip sends no commands and the existing startup and refusal cases still pass.

The focused Rust cases belong in `league`'s scene tests and `league-core`'s `gameplay` target. The typed web suite pairs the Rust fixture writer with the emitted page test (`deploy/tests/test-typescript.sh:1797–1809`). A simulated DOM cannot establish that the real markup fits or that the geometry is visible.

The shared generator `ember-webgen` embeds both `ui.ts.j2` and `ui.test.mts.j2` as `league-ui` and `league-ui-test`. Their names, paths and bytes contribute to `template_source_hash()` (`crates/ember-webgen/src/lib.rs:47–48,421–450,1765–1781`). After both edits, review the template diff and update `TEMPLATE_HASH` with the generator's digest for the complete template set. Include `cargo test --locked -p ember-webgen` in the focused run. Its `every_production_template_is_deterministic` checks the pin against both the bundle and the hash function (`crates/ember-webgen/tests/generation.rs:10,43–48`).

## Staged browser acceptance

### Isolate the staged copy before opening the game

Use a private copy of the assembled site for every run, including any comparison with the unchanged page. Never create or join a match on a published server. Assembly merges the seed book with the bindings in `web/mirrors.json` ([host discovery](../hosts.md), lines 61–71). Adding a private address or pinning a host leaves other candidates in discovery and the lobby list.

1. After assembly replace the root `server.json` in the staged copy alone. Give `hosts` just one entry with the private server's distinct `name`, its private WebSocket address in `league_ws` and numeric `league_proto` 2. Set `mirrors` to an empty list and omit all legacy top-level addresses. Check the served file before loading the page.
2. In each browser start a fresh session with no `ember-pending` entry in session storage. Open the staged `games/league/v4/` URL directly. Never launch from the published hub. A pending launch can supply a socket address and trigger creation or joining automatically (`ui.ts.j2:1124–1149,1549–1567`).
3. Before either browser creates or joins a lobby, confirm in **both** browsers that the host chip names the private server, its tooltip and the discovery socket use the expected private address, and the probe's `Welcome` carries that same host name and protocol 2. If any evidence is missing, differs or shows another candidate, stop the online check before creating or joining.

Discovery starts at page load (`ui.ts.j2:349–361`). It follows the book's mirrors and probes every League candidate (`web/hosts.ts.j2:166–223,316–323,508–527`, `legacyEntry`, `mergeBook`, `loadBook` and `chooseHost`). The chip can fall back to the book name, which is why the live reply matters (`web/hosts.ts.j2:334–373,386–420,585–612`, `probeHost`, `viewOf` and `renderChip`, and `crates/league-server/src/lib.rs:521–535`, `handle_hello`).

### Practice and online views

The 3v3 practice match runs locally without a match server (`launchLocal`, `ui.ts.j2:1170–1171,1188–1200`). Use WebGL2 and record the build, browser, viewport in CSS pixels, device pixel ratio and fullscreen state with each capture. Repeat the three practice views at desktop (for example 1440 × 900) and narrow (390 × 844) widths.

|View|What to establish|
|---|---|
|Lane HUD before a capture|Identify both Courts, rewards and availability without opening the guide. Check South is above North on the map. At narrow width read the same facts with the map hidden. Select a target, open the shop and return to play. Check that the new text neither covers controls nor adds horizontal overflow.|
|Immediately after a capture|Read the winning team and two labelled times against the same snapshot. Keep watching after the feed fades. Compare strips before and after the change for movement of the field under the cursor. Check both a replacement and expiry with the fixtures if the match ends too soon.|
|Approach to an enemy core|Approach with an escort, then without one. See the ring before crossing, distinguish it from the plaza rim, and observe the shot and its target. On retreat check the home rectangle against faster recovery at a corner and ordinary recovery beyond a Z edge. Verify readability over paving and spell effects.|

In `App::window_event` the web surface follows the canvas, while cursor coordinates and input aspect use winit's `inner_size` (`crates/ember-engine/src/app.rs:875–889,977–982,1000–1017`). The comment there warns that these sizes can differ. Its claim that only the editor reads `cursor_ndc()` and `aspect()` misses League's `read_input`, `read_controls` and `pick_enemy` in both practice and online play (`crates/league/src/game.rs:145–197,273–299,470–476`, `online_game.rs:253,294`).

The strip shortens the fullscreen canvas. At the two capture sizes and an intermediate size such as 1024 × 768, repeat a pick and a ground move near the field edge after fullscreen entry, exit and resize. Compare the cursor with the selected unit and order mark. If they diverge, compare with the unchanged staged page at identical sizes. Treat a new offset as a layout failure before considering an engine change.

Use two browsers on opposing teams in the same private online duel. Compare a capture using the same `State.tick` in the two socket traces, allowing different receipt times. Both should name the same holder and see the same Court state, with their own recovery box and the opposite attack ring. Disconnect one and check its stale readings clear. Practice alone cannot show this agreement.

## Build order and compatibility

1. Establish the capture and geometry examples against the current rules. Introduce the named Z half-extent and verify unchanged recovery on both teams.
2. Extend the existing page reader and fixtures, then the strip, map and guide. Refresh the generator's template digest and exercise the generator and emitted UI before checking layout in a browser.
3. Replace the old ring assertion and drawing together, run the tick comparisons and inspect the combined match views. Keep the current projection, selection and combat feedback tests.
4. Advance both League and Ember for the implementation merge. Take the next patch of each affected series from the actual base ([versioning](../versioning.md), lines 14, 39, 43–53, 87–89). The table assumes one ordinary merge directly on the cited base.

|Series|Patch|Where to update|
|---|---|---|
|League|2.1.0 → 2.1.1|Align `league`, `league-core`, `league-server` and `league-bridge` (each `crates/<package>/Cargo.toml:3`), `Cargo.lock:2626–2666` and the live version and note in `web/games.json:368–380`. Keep the v4 locator and v1–v3 records.|
|Ember|1.2.1 → 1.2.2|The embedded templates and digest change `ember-webgen`, which inherits the workspace version (`crates/ember-webgen/Cargo.toml:4`). Update `Cargo.toml:71` and the lock entries for all inheriting packages, including `ember-webgen` at `Cargo.lock:1436–1437`.|

This design describes open work. For the implementation, put the player-visible changes and their source commit IDs in [Pending](../../CHANGELOG.md#pending) in a separate final commit after the changes they cite ([pull requests](../pull-requests.md), lines 79 and 137). Preserve the historical release rows. A deliberate minor and its signed release tag are a separate publication choice.

Protocol 2 can stay because the same inputs produce the same outcomes and the wire fields, order and meanings are unchanged (`crates/league-core/src/proto.rs:12,157–201,370–389`). The display consumes the game snapshot after admission. The current `league-server` sends it from `tick_lobbies` and `finish_join` (`crates/league-server/src/lib.rs:324–386,815–885`). Neither improvement depends on that binary staying, a particular transport or the cadence of a particular host. The [single-server design](../one-server-evergreen.md#2-the-contract-boundary-frozen-behavior-evergreen-plumbing) can carry the same game contract. Recheck the versioned owners if the move precedes implementation.

The [repository refactor](repository-refactor.md) would move League scenery and its tests (change 26, line 466), the checked page boundary (37, line 509) and potentially all four packages (B4, line 342). Follow the named owners at their new locations. Keep the intentional geometry change separate from a move that compares identical draws. Extend the guard wherever it lives and keep painting in the page.

## Other candidates

- **Ability readiness** is the strongest follow-up because EmberKnight can still blink up to three times while the ordinary ultimate cooldown covers the slot, a misleading cue confined to one champion (`league-core`, `Match::cast`, `crates/league-core/src/kits.rs:41–73,454–460`, and `render`, `ui.ts.j2:1423–1427`). Surface the remaining `UnitSnap.tp` charges already read by `World::set_units` and `feedback::unavailable` (`crates/league/src/world.rs:163–168`, `feedback.rs:303–309`) and test the transition back to ordinary cooldown on spend, death or expiry.
- **Online recovery and joining a running match** need a choice about taking over a bot's champion and build, which `league-server` allows in `finish_join` (`crates/league-server/src/lib.rs:815–885`) and the browser disables in `showLobbies` (`ui.ts.j2:1085–1106`).
- **First-match coaching and shopping** could help with the first skill point and purchase, but a suggested build needs evidence about where beginners hesitate.
- **Camera exploration** would expose more approaches at the cost of new controls and more ways for aiming and projection to disagree.
- **Confirmed attack targets** need a way to distinguish submitted intent from the simulation's changing engagement before promising a lock.
- **Bot decisions** about mana and objective pursuit change difficulty and need seeded comparisons before tuning.
