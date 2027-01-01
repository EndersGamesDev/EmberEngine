# End Game combat feedback

The first improvement is to make the next exchange easier to learn from. A player who sees a hit confirmed on a sword soldier has good reason to repeat that cut. A player facing the Castellan needs to know which attack is coming before deciding whether to guard. In both cases the simulation already has the answer. Correcting the feedback helps at any difficulty and gives a better basis for judging balance or adding encounters.

This design assumes the [sword and guard rules](../end-game-combat.md) and [castle encounters](../end-game-castle.md#the-last-seal--v10) keep their current timing, costs, damage and enemy behaviour. Locations refer to `cebb5ce6302d10fcbb04652099dd3fd7e34d5992`. Core paths below start at `crates/end-game-core/src/`, client paths at `crates/end-game/src/` and page paths at `web/games/end-game/v12/`.

## When an enemy turns a cut aside

On a deflection, keep the aim label and replace the brief hit confirmation with **Cut turned aside**. The enemy loses no health. One short, low steel sound accompanies the contact. On a successful countercut the health bar falls, the struck zone appears and the body impact sounds. The brighter ring and **Parried** label still belong to the player's own successful defence.

### Where the signals diverge

The core's `Dungeon::apply_enemy_sword_hit` spares the enemy, spends its pending attack and emits `CastleEventKind::EnemyParry`. Both branches call `Combat::impact` with `ImpactKind::Enemy` (`enemies.rs:316–335,541–577`). Back in `Dungeon::resolve_sword_hit`, the body branch then assigns the candidate zone even after a deflection (`sword.rs:507–573`). The error is in the contact record. Health and the enemy's hit counter already distinguish the outcomes.

The client's `Game::update` exports that record and the castle event history independently (`lib.rs:1450–1462,1481–1483`). On the page, `bladeFeedback` reads a zone as “Hit”, and `loop` can play both the castle deflection and the generic body sound (`main.ts.j2:406–440,998–1007,1043–1049`). Clearing just the zone would still leave the sound's fallback to Body.

### Carry one contact outcome to the page

1. Extend the core's existing `ImpactKind` with `EnemyParry` (`combat.rs:156–162`). Select it at the deflection call in `Dungeon::apply_enemy_sword_hit`. Remove the four-step hitstop assignment at `enemies.rs:552`. This changes no behaviour because the next call to `Combat::impact` overwrites it (`combat.rs:465–478`). Keep the current deflection point, event, message and early return.
2. Move the zone write into each damaging path immediately after `Combat::impact` clears the previous zone and surface. Use `reaction.zone` for the castle wound and `zone` for the warden. Leave the common contact frame, normal and tangent writes at `sword.rs:607–612` in place. A deflection still consumes the body contact for this cut. A subsequent real wall contact may replace it (`sword.rs:421–502`). Preserve impact strength, particles, controller feedback and the effective 0.06 s light and 0.10 s heavy hitstop, with feedback lifetimes of 0.22 s and 0.32 s respectively.
3. Use the existing client serialization and page `CombatState` interface. The `isGameState` decoder accepts string kinds and nullable zones and surfaces (`main.ts.j2:36–52,184–189,228–244`). Expect `impactKind` equal to `"EnemyParry"`, with `impactZone` and `impactSurface` both null. Keep `aimedZone` independent. In `bladeFeedback` recognize this kind before checking for a zone or material. Show the label in `#impact-feedback` while the armed reticle is visible and `impactLeft` is positive, using its neutral style and clearing the Body styling (`index.html:39`, `style.css:24`). Retain the existing pause, finish, projection and expiry checks. The core message still describes the result when the reticle is off screen.
4. In `loop`, advance `lastImpact` for a new impact even on a deflection, but skip the generic impact call to `swordSound` for `EnemyParry`. Keep the swing sound. Let the existing `enemy_parry` history entry alone request `parrySound(true)`, subject to its ID, age below 0.5 s, pause, volume and audio availability checks (`main.ts.j2:361–375,456–469,1002–1007`). Keep `guard.parryEvent` separate (`main.ts.j2:1020–1028`). The last 24 castle events and the latest impact have independent serials (`enemies.rs:400–471`, `combat.rs:465–478`). Matching IDs or inferring the current hit from a recent parry could suppress a later wound after a skipped frame.

## When the Castellan raises the maul

The Castellan can turn aside a player's cut while winding up a slam. The player cannot turn aside the slam. Today `Game::update` picks “Blade up” before checking whether the attack defeats guard (client `lib.rs:1405–1427`). The danger colour can therefore emphasize the wrong advice for the first 1.10 s of a 1.28 s attack. The page consults the slam warning in `readyCue` only with a ready guard and after other parry messages. With guard down it can even suggest tapping to parry (`main.ts.j2:1074–1088`).

### Two phases on the attack clock

Show the warning on the first snapshot in which `Dungeon::focus_enemy` selects an attacking Castellan with `EnemyAttack::Slam` and contact still pending. Keep the existing distance, facing, height, line-of-sight and priority tests (core `enemies.rs:504–534`). A visible warning describes the attack even if the player has already stepped outside its sector.

| Focused slam | Enemy panel with dodge available | Enemy panel while dodge is unavailable |
|---|---|---|
| Preparation, from attack start while `elapsed < attack.windup_time()` | Unblockable slam · prepare to dodge | Unblockable slam · winding up |
| Downswing, from the first `elapsed >= attack.windup_time()` until contact | Unblockable slam · dodge sideways now | Unblockable slam · maul falling |

In the client's existing cue selection, give the pending slam precedence over `Enemy::can_parry`. This deliberately displaces the advice that a cut will be turned aside. The player needs to know first that guard cannot stop the incoming blow. If the Castellan parries a cut during windup, `Enemy::parry_player` cancels the slam and returns him to Hunting (core `enemies.rs:316–335`). Show **Cut turned aside** and drop the warning on that same snapshot.

Use the attack's own elapsed time, with `!contact_done` and `elapsed < attack.contact_time()` for pending contact. Keep `unblockable` true and `blockCost` null in both phases. Leave the warning as soon as contact resolves, even on a miss, or when the attack ends, focus changes or play finishes. Keep the existing sweep, sword, recovery and other enemy cues.

The changeover follows the start of the falling stroke in the client's `attack_grip` (`enemies.rs:249–307`). The core's `EnemyAttack` supplies both times (`enemies.rs:80–100`). A dodge lasts 0.22 s, far too short to cover a slam from the initial lift, but long enough to span the nominal 0.18 s from downswing to impact. Keep the ground sector in `EnemyScene::draw` (`enemies.rs:892–936`) and its existing arc and fade. In the page's move guide (`index.html:70`), replace the instruction to dodge when the maul rises with “When he raises the maul, get ready. Move out of the marked area or dodge sideways as the maul falls.”

For a boundary test, count from zero at `Enemy::start_attack`. At 60 Hz, repeated single-precision additions of `STEP` give about 1.0999997 s after 66 enemy updates. Update 67 crosses the windup threshold and update 77 resolves contact, including the contact comparison's tolerance in `Dungeon::tick_castle_enemies` (core `lib.rs:30,966–979`, `enemies.rs:298–313,620–628,650–686`). With no intervening sword contact, a dodge accepted on update 68 has about 0.07 s left at 77. On the tick a player's sword starts hitstop, `Dungeon::tick` has already decremented the dodge timer but skips enemy advancement (core `lib.rs:821,965–979`). Use the attack's elapsed time for display.

Avoid prompting a second dodge or promising one at exactly 24 stamina. The timer is private, so extract the existing condition into a read-only core method `Dungeon::dodge_ready` shared with the client. It tests strictly more than 24 stamina and zero dodge time. Call it at the existing input check in `Dungeon::tick`, after timer decrement and before stamina regeneration (core `lib.rs:317,821,846–849,887–896`). Readiness on the last snapshot can lag by one step. With up to one step left on the timer, the HUD still shows the neutral wording even though the next tick can accept the dodge. Use the neutral column during hitstop as well, since frozen steps return before dodge input (core `lib.rs:771–773`). Readiness changes wording only. The enemy clock still determines the phase.

### Show the change on the next available frame

The engine calls `Game::update` once per redraw (`crates/ember-engine/src/app.rs:1025–1052`). The client caps the delta at 0.10 s, advances the simulation and publishes one HUD snapshot (client `lib.rs:1258–1262,1322–1366,1514,1531–1533`). The cap allows six steps, or seven if the accumulator already holds nearly a full step and single-precision rounding admits one more. Neither spans all ten pending downswing states (67–76). With continuous focus through an uninterrupted slam, the client publishes at least one downswing snapshot, possibly only one. What the page samples and paints still needs a browser check.

On the page, keep `CastleEnemy.cue` and `unblockable` flowing through `castleView` and `renderCastle` (`castle-ui.ts.j2:9–17,33–81`) to `#enemy-cue` and the existing `data-danger` colour (`index.html:41–43`, `style.css:17–19`). While the warning is present, give `#guard-cue` the fixed advice “No block or parry · move clear of the arc” ahead of all ordinary guard suggestions. Keep `#guard-label` reporting the player's guard state. Both panels then agree even with the guard down, broken, rising or in a parry window.

The 80 ms text throttle in `loop` can consume nearly half the nominal downswing (`main.ts.j2:985–1000,1049–1057`). Beside `lastHudAt`, remember the last rendered unblockable cue, initially null. Before the early return compare it with the current focused unblockable cue, or null when absent or finished. On any change, including removal, run the usual HUD pass immediately and remember the value rendered. Compare only for equality. No parsing of English, new JSON field, wall timer or second rendering path is needed. Keep normal throttling for identical samples, leave the event and blade paths above the return, and avoid rewriting unchanged live guard text.

Pause freezes the attack. On return use the latest valid snapshot. If focus starts during the downswing show that phase immediately, and if samples jump past contact never replay a missed instruction. The warning can track only what the client publishes. A separate countdown could continue through a pause or survive a cancelled swing.

## Implementation order and focused tests

### 1. Reproduce the false hit through the full sweep

The direct core test in `castle_tests.rs:709–731` stops before the erroneous zone write. Reuse `with_enemy` at lines 16–25 with a sword soldier already winding up Slash, 1.4 m in front of the player. Give `Dungeon::tick` one normal attack press, then neutral input until the first impact, failing if none occurs by the end of Cut. Follow `Combat::tick_requests` → `Dungeon::sword_contact_window` → `resolve_sword_hit` (`combat.rs:345–464`, `lib.rs:750–773,965–979`, `sword.rs:421–573`).

First reproduce the fault using only fields and events available at the base. At first contact check that the soldier's health and `hit_event` are unchanged, that there is no reaction or impact surface and that the castle history contains one `CastleEventKind::EnemyParry` and no `CastleEventKind::EnemyHit` (`enemies.rs:354,400–411`). Assert last that `impact_zone` is empty. This should be the sole failure on the base, where `sword.rs:573` records a zone after the parry.

In the same change that introduces `ImpactKind::EnemyParry`, apply the contact correction above, including removal of the overwritten hitstop assignment, and extend the test to expect one impact of that kind, a stored contact frame and 0.06 s hitstop. Continue through recovery to exclude a second body hit. Repeat with the soldier's parry on cooldown for the whole windup. Expect an `Enemy` hit, one zone and 28 damage in the default form (`combat.rs:63–72`, `castle_tests.rs:210–228`).

### 2. Carry the result through the client and page

Use the client `game()` fixture and read the serialized HUD after `Game::update` (`lib.rs:97–112,184–228`). Check the kind, nulls and castle key together. The passive `capture::sword_hit` fixture prints the kind but gives the enemy a 999 s attack cooldown (`capture.rs:57–59,126–132`). It cannot exercise this windup.

Extend `fixture` and `frame` in `tools/end-game/guard.test.mts.j2:49–86,1075–1137,1181–1207`. Feed a visible aimed zone, the deflection and its history twice, then a real wound with the earlier history still present. Expect one low ring, no body call until the wound, correct label expiry and no replay after mute or pause. Check an offscreen projection, an expired event and the player's distinct parry. Use the existing audio doubles to test routing and the real sound functions to test suppression.

### 3. Check both phases against contact

Extend `castle_boss_contact_journal_and_ending_reach_the_shell` (client `lib.rs:184–228`), which currently steps straight to contact. Use zero delta for exact boundary samples. Check start with parry possible and on cooldown, just below and at windup end, last pending contact, recovery and cancellation by enemy parry. Compare the cue and danger flag with a guardable sweep costing 38 stamina.

In core `castle_tests.rs:130–190,620–642`, retain the focus and guard cases and add a dodge on the first input after the phase changes. Use neutral input throughout the rest of that trial so no sword contact interrupts the slam. Check that dodge time is still positive at contact, alongside 100 health versus 66 for a stationary guard. Include exactly 24 stamina, just above it and an active dodge for the readiness predicate.

### 4. Check the page between normal HUD refreshes

Update the ready-guard test in `tools/end-game/guard.test.mts.j2:1000–1013`. Starting just after a regular refresh, feed preparation, downswing and loss of enemy focus less than 80 ms apart. Check both panels and danger styling at each change with guard down, ready, in the parry window, broken and during a committed swing. Override the fixture's default `guard.ready` to false for guard down, broken guard and the committed swing (`completeState`, lines 49–81). Set `guard.brokenLeft` positive for the break and supply `combat.active` for a Cut in the swing case.

Check that the slam advice overrides even the first guard branch (`main.ts.j2:1082–1088`) while the label still reads **Guard broken**. On loss of enemy focus expect the usual recovery or committed swing advice to return. Repeat a phase across pause, skip from preparation to recovery and cancel into a deflection. Reject any stale dodge instruction. Retain the ordinary low-stamina and null-enemy expectations and the castle view test in `tools/end-game/castle.test.mts.j2:79–86`.

`ember-webgen` embeds both `main.ts.j2` and `guard.test.mts.j2` and registers them as behaviour templates (`crates/ember-webgen/src/lib.rs:63–79,620–629,645–650,666–686`). After editing the templates, update `TEMPLATE_HASH` in `crates/ember-webgen/tests/generation.rs:10` from the generator's `template_source_hash()` (`src/lib.rs:1765–1782`). The determinism and written manifest tests both check this digest. These templates have no separate golden files (`tests/generation.rs:28–32,43–48,150–164`).

Run `cargo test --locked -p end-game-core -p end-game -p ember-webgen` for the focused Rust checks. Use `bash deploy/tests/run.sh typescript` for the emitted page tests (`deploy/tests/test-typescript.sh:1812–1816`). Leave generated JavaScript to the existing build.

## Browser acceptance

On a staged [WebGL2](../minimum-requirements.md#1-the-floor) build, record the browser, viewport, input device and a first-person clip with sound. The DOM and audio doubles cannot establish what is visible together or audible over combat.

- Cut into a sword soldier's windup, then land a cut while his parry is spent. Compare the reticle, message, health bar and sound for each. Reject a hit label, body thud or doubled ring on the deflection. Repeat muted and check that the text alone distinguishes both outcomes.
- Face the Castellan through a sweep and a slam with guard down, then raised. Compare the first focused windup frame, warning onset, falling maul and contact frame. Look for an uninterrupted danger colour, a readable first-person ground sector as it fades in and room for both captions and controls on a narrow screen. Reject “Blade up” masking the slam, an immediate dodge instruction at lift or advice lingering after contact. Try leaving the arc early and dodging on the downswing separately.
- Pause during preparation, resume, look away and back, and let the Castellan deflect a cut during a slam. Check that each warning follows the current attack. If the downswing text is consistently too late to use, measure the gap between the first eligible HUD snapshot and its visible frame before considering any combat timing change.

## Version and source boundaries

Under [versioning](../versioning.md#grades), the implementation merge advances two patches. From this base, the feedback corrections take End Game from 12.1.0 to 12.1.1. Align `crates/end-game/Cargo.toml:3`, `crates/end-game-core/Cargo.toml:3`, `Cargo.lock:1460–1472` and the live row in `web/games.json:276–286`. Keep the v12 launcher slot and the eleven [retained versions](../versioning.md#series-and-crates).

The embedded templates change the shipped generator, which inherits the Ember workspace version (`crates/ember-webgen/Cargo.toml:4`). From this base, advance Ember from 1.2.1 to 1.2.2 in `Cargo.toml:71` and update all inherited workspace entries in `Cargo.lock`, including `ember-webgen` at lines 1436–1437. If either series moves before implementation, take its next patch from the updated base. A deliberate minor release and publication remain separate choices.

The new impact kind is a local HUD value. Ship the client and page together because the old sound path would interpret the new value as a body impact. End Game is single-player, with no game server or peer protocol. The wasm exports, launcher schema and graphics requirements stay the same.

This plan describes open work. For the implementation, record the two observable corrections and verification limits in [Pending](../../CHANGELOG.md#pending) in a separate final commit citing the implementation source, following the [changelog procedure](../pull-requests.md#pass-the-required-checks).

The [repository refactor](repository-refactor.md#the-layout-decision) could move both crates in B1 (line 339). Step 27 (line 467) touches the same core `lib.rs` as the dodge predicate but concerns plinth collision. Follow the named owners and their test fixtures across moves, leaving collision, asset paths and the renderer alone.

## Other candidates

- **Short guard taps.** The held flag can clear between ticks (page `setHeld`, `main.ts.j2:484–489`, client `Game::update`, `lib.rs:1264–1275,1336–1366`, core `Dungeon::tick`, `lib.rs:779–791`), but buffering it changes which presses count. During uninterrupted play with guard available, match press and release times to simulation samples and report the fraction of uncancelled taps producing no guard edge by device, duration and frame rate, including taps wholly between ticks and using independent button timing for presses missed between controller polls.
- **Prison guidance and checkpoint handoff.** Observe a first playthrough at the sword approach, chain and castle threshold before adding hints that could give away the escape.
- **Startup and small screens.** Separate Begin-to-control time into download, compilation and scene startup, and observe actual overlaps before changing asset budgets or the wider layout.
- **New encounters and visual detail.** Dragon combat, articulated characters and richer lighting involve new content or rendering costs while the existing exchanges still give conflicting signals.
