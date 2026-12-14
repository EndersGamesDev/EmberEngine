//! Deterministic TypeScript declarations and JSON schemas from Rust boundaries.

use std::collections::{BTreeSet, HashSet};
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use ember_boundary::models::{GameCatalog, HostBook, Mirror};
use ember_boundary::{Description, Direction, Field, Shape, TypeRef, VariantShape, View, Wide};
use minijinja::{Environment, UndefinedBehavior, context};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Error type used by generation and file emission.
pub type WebgenResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

const DECLARATION_TEMPLATE: &str = include_str!("../templates/declaration.d.ts.j2");
const EXHAUSTIVE_TEMPLATE: &str = include_str!("../templates/exhaustive-consumer.ts.j2");
const WASM_BINDGEN_COMPAT_TEMPLATE: &str = include_str!("../templates/wasm-bindgen-compat.d.ts.j2");
const HOSTS_TEMPLATE: &str = include_str!("../../../web/hosts.ts.j2");
const HOSTS_CONTRACT_TEMPLATE: &str = include_str!("../../../web/hosts.contract.d.ts.j2");
const LOADER_TEMPLATE: &str = include_str!("../../../web/loader.ts.j2");
const WASM_PROGRESS_TEMPLATE: &str = include_str!("../../../web/wasm-progress.ts.j2");
const RETAINED_WEBGL2_TEMPLATE: &str = include_str!("../../../web/retained-webgl2.ts.j2");
const RETAINED_WEBGL2_TEST_TEMPLATE: &str =
    include_str!("../../../web/retained-webgl2.test.mts.j2");
const HUB_TEMPLATE: &str = include_str!("../../../web/hub.ts.j2");
const ARENA_LANDING_TEMPLATE: &str = include_str!("../../../web/games/arena/landing.ts.j2");
const LEAGUE_LANDING_TEMPLATE: &str = include_str!("../../../web/games/league/landing.ts.j2");
const LAYER_INDEX_TEMPLATE: &str = include_str!("../../../web/labs/layer/index.ts.j2");
const HEAP_INDEX_TEMPLATE: &str = include_str!("../../../web/labs/heap/index.ts.j2");
const HEAP_BENCH_TEMPLATE: &str = include_str!("../../../web/labs/heap/bench.ts.j2");
const HEAP_SPIKE_TEMPLATE: &str = include_str!("../../../web/labs/heap/spike.ts.j2");
const KINGS_MAIN_TEMPLATE: &str = include_str!("../../../web/games/kings/v1/main.ts.j2");
const KINGS_MAIN_TEST_TEMPLATE: &str = include_str!("../../../web/games/kings/v1/main.test.mts.j2");
const WHAT_IS_THIS_MAIN_TEMPLATE: &str =
    include_str!("../../../web/games/what-is-this/v1/main.ts.j2");
const WHAT_IS_THIS_MAIN_TEST_TEMPLATE: &str =
    include_str!("../../../web/games/what-is-this/v1/main.test.mts.j2");
const ARENA_SETTINGS_TEMPLATE: &str = include_str!("../../../web/games/arena/v31/settings.ts.j2");
const ARENA_RUMBLE_TEMPLATE: &str = include_str!("../../../web/games/arena/v31/rumble.ts.j2");
const ARENA_MAIN_TEMPLATE: &str = include_str!("../../../web/games/arena/v31/main.ts.j2");
const ARENA_MAIN_TEST_TEMPLATE: &str =
    include_str!("../../../web/games/arena/v31/main.test.mts.j2");
const LEAGUE_UI_TEMPLATE: &str = include_str!("../../../web/games/league/v4/ui.ts.j2");
const LEAGUE_UI_TEST_TEMPLATE: &str = include_str!("../../../web/games/league/v4/ui.test.mts.j2");
const JULIBROT_LAB_TEMPLATE: &str = include_str!("../../../web/labs/julibrot/lab.ts.j2");
const JULIBROT_MAIN_TEMPLATE: &str = include_str!("../../../web/labs/julibrot/main.ts.j2");
const JULIBROT_WORKER_TEMPLATE: &str = include_str!("../../../web/labs/julibrot/worker.ts.j2");
const JULIBROT_DRIVE_TEMPLATE: &str = include_str!("../../../web/labs/julibrot/drive.ts.j2");
const JULIBROT_MAIN_BOOT_TEST_TEMPLATE: &str =
    include_str!("../../../deploy/tests/fixtures/julibrot-main-boot.mts.j2");
const HOSTS_TEST_TEMPLATE: &str = include_str!("../../../web/hosts.test.mts.j2");
const LOADER_TEST_TEMPLATE: &str = include_str!("../../../web/loader.test.mts.j2");
const WASM_PROGRESS_TEST_TEMPLATE: &str = include_str!("../../../web/wasm-progress.test.mts.j2");
const CHECK_HOSTS_TEMPLATE: &str = include_str!("../../../deploy/check-hosts.mts.j2");
const CHECK_HOSTS_TEST_TEMPLATE: &str = include_str!("../../../deploy/check-hosts.test.mts.j2");
const FIRE_RACE_TEMPLATE: &str = include_str!("../../../web/games/fire/v2/race.ts.j2");
const FIRE_GARAGE_TEMPLATE: &str = include_str!("../../../web/games/fire/v2/garage.ts.j2");
const FIRE_TEST_TEMPLATE: &str = include_str!("../../../web/games/fire/v2/fire.test.mts.j2");
const END_GAME_MAIN_TEMPLATE: &str = include_str!("../../../web/games/end-game/v12/main.ts.j2");
const END_GAME_DIALOGUE_TEMPLATE: &str =
    include_str!("../../../web/games/end-game/v12/dialogue.ts.j2");
const END_GAME_CASTLE_AUDIO_TEMPLATE: &str =
    include_str!("../../../web/games/end-game/v12/castle-audio.ts.j2");
const END_GAME_CASTLE_UI_TEMPLATE: &str =
    include_str!("../../../web/games/end-game/v12/castle-ui.ts.j2");
const END_GAME_QUALITY_TEMPLATE: &str =
    include_str!("../../../web/games/end-game/v12/quality.ts.j2");
const END_GAME_VOICE_LINES_TEMPLATE: &str =
    include_str!("../../../web/games/end-game/v12/voice-lines.ts.j2");
const END_GAME_CASTLE_TEST_TEMPLATE: &str =
    include_str!("../../../tools/end-game/castle.test.mts.j2");
const END_GAME_DIALOGUE_TEST_TEMPLATE: &str =
    include_str!("../../../tools/end-game/dialogue.test.mts.j2");
const END_GAME_GUARD_TEST_TEMPLATE: &str =
    include_str!("../../../tools/end-game/guard.test.mts.j2");
const END_GAME_QUALITY_TEST_TEMPLATE: &str =
    include_str!("../../../tools/end-game/quality.test.mts.j2");
const END_GAME_MAIN_BOOT_TEST_TEMPLATE: &str =
    include_str!("../../../tools/end-game/main-boot.test.mts.j2");
const V31_SHOTGUN_EVENTS_TEMPLATE: &str = include_str!("../../../tools/v31/shotgun-events.cts.j2");
const V31_SHOTGUN_EVENTS_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v31/shotgun-events.test.cts.j2");
const V31_NETWORK_SHOTGUN_TEMPLATE: &str =
    include_str!("../../../tools/v31/network-shotgun.cts.j2");
const END_GAME_V10_ASSET_VOICE_TEMPLATE: &str =
    include_str!("../../../assets/end-game/v10/voice-lines.ts.j2");
const V31_RELEASE_BOOK_TEMPLATE: &str = include_str!("../../../tools/v31/release-book.cts.j2");
const V31_RELEASE_BOOK_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v31/release-book.test.cts.j2");
const V31_RELEASE_SCOPE_TEMPLATE: &str = include_str!("../../../tools/v31/release-scope.cts.j2");
const V31_RELEASE_SCOPE_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v31/release-scope.test.cts.j2");
const V31_PUBLISH_ARENA_TEMPLATE: &str = include_str!("../../../tools/v31/publish-arena.cts.j2");
const V31_PUBLIC_RELEASE_TEMPLATE: &str = include_str!("../../../tools/v31/public-release.cts.j2");
const V31_SETTINGS_TEST_TEMPLATE: &str = include_str!("../../../tools/v31/settings.test.cts.j2");
const V31_BUILD_SHOTGUN_TEMPLATE: &str = include_str!("../../../tools/v31/build_shotgun.cts.j2");
const V31_BROWSER_GRIPS_TEMPLATE: &str = include_str!("../../../tools/v31/browser-grips.cts.j2");
const V31_BROWSER_KILLSHOT_TEMPLATE: &str =
    include_str!("../../../tools/v31/browser-killshot.cts.j2");
const V30_BROWSER_KILLSHOT_TEMPLATE: &str =
    include_str!("../../../tools/v30/browser-killshot.cts.j2");
const V30_BROWSER_SUPPLIES_TEMPLATE: &str =
    include_str!("../../../tools/v30/browser-supplies.cts.j2");
const V30_NETWORK_KILLSHOT_TEMPLATE: &str =
    include_str!("../../../tools/v30/network-killshot.cts.j2");
const V30_PUBLIC_RELEASE_TEMPLATE: &str = include_str!("../../../tools/v30/public-release.cts.j2");
const V30_PUBLISH_ARENA_TEMPLATE: &str = include_str!("../../../tools/v30/publish-arena.cts.j2");
const V30_RELEASE_BOOK_TEMPLATE: &str = include_str!("../../../tools/v30/release-book.cts.j2");
const V30_RELEASE_BOOK_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v30/release-book.test.cts.j2");
const V30_RELEASE_SCOPE_TEMPLATE: &str = include_str!("../../../tools/v30/release-scope.cts.j2");
const V30_RELEASE_SCOPE_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v30/release-scope.test.cts.j2");
const V30_SETTINGS_TEST_TEMPLATE: &str = include_str!("../../../tools/v30/settings.test.cts.j2");
const ARENA_WIRE_NUMBER_VIEW_TEMPLATE: &str =
    include_str!("../../../tools/arena-wire-number-view.cts.j2");
const V29_RELEASE_BOOK_TEMPLATE: &str = include_str!("../../../tools/v29/release-book.cts.j2");
const V29_RELEASE_BOOK_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v29/release-book.test.cts.j2");
const V28_BROWSER_CONTROLS_TEMPLATE: &str =
    include_str!("../../../tools/v28/browser-controls.cts.j2");
const V28_PUBLIC_RELEASE_TEMPLATE: &str = include_str!("../../../tools/v28/public-release.cts.j2");
const V28_SETTINGS_TEST_TEMPLATE: &str = include_str!("../../../tools/v28/settings.test.cts.j2");
const V29_BROWSER_HARBOR_TEMPLATE: &str = include_str!("../../../tools/v29/browser-harbor.cts.j2");
const V29_BROWSER_PARKOUR_TEMPLATE: &str =
    include_str!("../../../tools/v29/browser-parkour.cts.j2");
const V29_NETWORK_PARKOUR_TEMPLATE: &str =
    include_str!("../../../tools/v29/network-parkour.cts.j2");
const V29_PUBLIC_RELEASE_TEMPLATE: &str = include_str!("../../../tools/v29/public-release.cts.j2");
const V29_PUBLISH_ARENA_TEMPLATE: &str = include_str!("../../../tools/v29/publish-arena.cts.j2");
const V29_SETTINGS_TEST_TEMPLATE: &str = include_str!("../../../tools/v29/settings.test.cts.j2");
const LEAGUE_PUBLISH_HOST_TEMPLATE: &str =
    include_str!("../../../tools/league/publish-host.cts.j2");
const LEAGUE_PREVIEW_TEMPLATE: &str = include_str!("../../../tools/league/preview.cts.j2");
const LEAGUE_PUBLISH_TEMPLATE: &str = include_str!("../../../tools/league/publish.cts.j2");
const LEAGUE_PROVE_LIVE_TEMPLATE: &str = include_str!("../../../tools/league/prove-live.cts.j2");
const LEAGUE_PUBLISH_LANDING_TEMPLATE: &str =
    include_str!("../../../tools/league/publish-landing.cts.j2");
const LEAGUE_PROVE_LANDING_TEMPLATE: &str =
    include_str!("../../../tools/league/prove-landing.cts.j2");
const LEAGUE_DEPLOYMENT_TEST_TEMPLATE: &str =
    include_str!("../../../tools/league/deployment.test.cts.j2");
const LEAGUE_LANDING_PUBLISH_TEST_TEMPLATE: &str =
    include_str!("../../../tools/league/landing-publish.test.cts.j2");
const LEAGUE_SERVER_COMPATIBILITY_TEST_TEMPLATE: &str =
    include_str!("../../../tools/league/server-compatibility.test.mts.j2");
const LEAGUE_LANDING_SMOKE_TEMPLATE: &str =
    include_str!("../../../tools/league/landing-smoke.cts.j2");
const LEAGUE_BROWSER_TYPES_TEMPLATE: &str =
    include_str!("../../../tools/league/browser-types.cts.j2");
const LEAGUE_UI_V3_SMOKE_TEMPLATE: &str = include_str!("../../../tools/league/ui-v3-smoke.cts.j2");
const LEAGUE_DRAFT_RACE_TEMPLATE: &str = include_str!("../../../tools/league/draft-race.cts.j2");
const LEAGUE_PUBLIC_SMOKE_TEMPLATE: &str =
    include_str!("../../../tools/league/public-smoke.cts.j2");
const LEAGUE_BINDINGS_SMOKE_TEMPLATE: &str =
    include_str!("../../../tools/league/bindings-smoke.cts.j2");
const LEAGUE_UI_V2_SMOKE_TEMPLATE: &str = include_str!("../../../tools/league/ui-v2-smoke.cts.j2");
const LEAGUE_VISUAL_V4_TEMPLATE: &str = include_str!("../../../tools/league/visual-v4.cts.j2");
const LEAGUE_TRAILER_GAMEPLAY_TEMPLATE: &str =
    include_str!("../../../tools/league/trailer-gameplay.cts.j2");
const LEAGUE_COMBAT_GALLERY_TEMPLATE: &str =
    include_str!("../../../tools/league/combat-gallery.cts.j2");
const LEAGUE_BROWSER_TEMPLATE: &str = include_str!("../../../tools/league/browser.cts.j2");
const TRAILER_CAPTIONS_TEMPLATE: &str = include_str!("../../../tools/trailer/make-captions.cts.j2");
const TRAILER_CONTACT_TEMPLATE: &str = include_str!("../../../tools/trailer/contact-sheet.cts.j2");
const TRAILER_CONTACT_BROWSER_TEMPLATE: &str =
    include_str!("../../../tools/trailer/contact-sheet.browser.ts.j2");
const TRAILER_TITLE_TEMPLATE: &str = include_str!("../../../tools/trailer/title-card.cts.j2");
const TRAILER_TOOLS_TEST_TEMPLATE: &str =
    include_str!("../../../tools/trailer/typed-tools.test.mts.j2");
const TRAILER_PROBE_TEMPLATE: &str = include_str!("../../../tools/trailer/probe-look.cts.j2");
const TRAILER_PROBE_BROWSER_TEMPLATE: &str =
    include_str!("../../../tools/trailer/probe-look.browser.ts.j2");
const TRAILER_PROBE_TEST_TEMPLATE: &str =
    include_str!("../../../tools/trailer/probe-look.test.mts.j2");
const TRAILER_CAPTURE_TEMPLATE: &str =
    include_str!("../../../tools/trailer/capture-gameplay.cts.j2");
const TRAILER_CAPTURE_BROWSER_TEMPLATE: &str =
    include_str!("../../../tools/trailer/capture-gameplay.browser.ts.j2");
const TRAILER_CAPTURE_TEST_TEMPLATE: &str =
    include_str!("../../../tools/trailer/capture-gameplay.test.mts.j2");
const V24_NETWORK_TEMPLATE: &str = include_str!("../../../tools/v24/network-smoke.cts.j2");
const V24_ADS_TEMPLATE: &str = include_str!("../../../tools/v24/browser-ads.cts.j2");
const V24_ADS_BROWSER_TEMPLATE: &str = include_str!("../../../tools/v24/browser-ads.browser.ts.j2");
const V24_ADS_TEST_TEMPLATE: &str = include_str!("../../../tools/v24/browser-ads.test.mts.j2");
const V24_NETWORK_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v24/network-tools.test.mts.j2");
const V25_NETWORK_TEMPLATE: &str = include_str!("../../../tools/v25/network-harbor.cts.j2");
const V25_HARBOR_TEMPLATE: &str = include_str!("../../../tools/v25/browser-harbor.cts.j2");
const V25_HARBOR_BROWSER_TEMPLATE: &str =
    include_str!("../../../tools/v25/browser-harbor.browser.ts.j2");
const V25_HARBOR_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v25/browser-harbor.test.mts.j2");
const V22_ENVIRONMENT_TEMPLATE: &str =
    include_str!("../../../tools/v22/browser-environment-smoke.cts.j2");
const V22_ENVIRONMENT_BROWSER_TEMPLATE: &str =
    include_str!("../../../tools/v22/browser-environment.browser.ts.j2");
const V22_ENVIRONMENT_TEST_TEMPLATE: &str =
    include_str!("../../../tools/v22/browser-environment.test.mts.j2");
const V23_GRIPS_TEMPLATE: &str = include_str!("../../../tools/v23/browser-grips.cts.j2");
const V23_GRIPS_BROWSER_TEMPLATE: &str =
    include_str!("../../../tools/v23/browser-grips.browser.ts.j2");
const V23_GRIPS_TEST_TEMPLATE: &str = include_str!("../../../tools/v23/browser-grips.test.mts.j2");
const CORE_TEMPLATES: [(&str, &str); 3] = [
    ("declaration", DECLARATION_TEMPLATE),
    ("exhaustive", EXHAUSTIVE_TEMPLATE),
    ("wasm-bindgen-compat", WASM_BINDGEN_COMPAT_TEMPLATE),
];

#[derive(Clone, Copy)]
struct BoundaryImport {
    module: &'static str,
    specifier: &'static str,
    names: &'static [&'static str],
}

#[derive(Clone, Copy)]
struct BehaviourTemplate {
    name: &'static str,
    source_path: &'static str,
    output_path: &'static str,
    source: &'static str,
    imports: &'static [BoundaryImport],
}

const BEHAVIOUR_TEMPLATES: [BehaviourTemplate; 130] = [
    BehaviourTemplate {
        name: "hub",
        source_path: "web/hub.ts.j2",
        output_path: "ts/hub.ts",
        source: HUB_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "./ember-boundary.js",
                names: &["GameCatalog", "GameRelease", "HostBook"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "./arena-core.js",
                names: &["LobbyInfoOutput as ArenaLobby"],
            },
            BoundaryImport {
                module: "fire-core",
                specifier: "./fire-core.js",
                names: &["LobbyInfoOutput as FireLobby"],
            },
            BoundaryImport {
                module: "kings-core",
                specifier: "./kings-core.js",
                names: &["LobbyInfoOutput as KingsLobby"],
            },
            BoundaryImport {
                module: "league-core",
                specifier: "./league-core.js",
                names: &["LobbyInfoOutput as LeagueLobby"],
            },
        ],
    },
    BehaviourTemplate {
        name: "arena-landing",
        source_path: "web/games/arena/landing.ts.j2",
        output_path: "ts/games/arena/landing.ts",
        source: ARENA_LANDING_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-landing",
        source_path: "web/games/league/landing.ts.j2",
        output_path: "ts/games/league/landing.ts",
        source: LEAGUE_LANDING_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "hosts",
        source_path: "web/hosts.ts.j2",
        output_path: "ts/hosts.ts",
        source: HOSTS_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "./ember-boundary.js",
            names: &["HostBook", "HostEntry", "Mirror", "ServerGameId"],
        }],
    },
    BehaviourTemplate {
        name: "hosts-contract-web",
        source_path: "web/hosts.contract.d.ts.j2",
        output_path: "ts/hosts.contract.d.ts",
        source: HOSTS_CONTRACT_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "hosts-contract-node",
        source_path: "web/hosts.contract.d.ts.j2",
        output_path: "node-ts/tools/v30/hosts.contract.d.cts",
        source: HOSTS_CONTRACT_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "loader",
        source_path: "web/loader.ts.j2",
        output_path: "ts/loader.ts",
        source: LOADER_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-loader",
                specifier: "./ember-loader.js",
                names: &["Phase", "Status", "Event", "EventOutput"],
            },
            BoundaryImport {
                module: "ember-boundary",
                specifier: "./ember-boundary.js",
                names: &["GameCatalog", "GameRelease"],
            },
        ],
    },
    BehaviourTemplate {
        name: "wasm-progress",
        source_path: "web/wasm-progress.ts.j2",
        output_path: "ts/wasm-progress.ts",
        source: WASM_PROGRESS_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "retained-webgl2",
        source_path: "web/retained-webgl2.ts.j2",
        output_path: "ts/retained-webgl2.ts",
        source: RETAINED_WEBGL2_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "retained-webgl2-test",
        source_path: "web/retained-webgl2.test.mts.j2",
        output_path: "node-ts/retained-webgl2.test.mts",
        source: RETAINED_WEBGL2_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "kings-main",
        source_path: "web/games/kings/v1/main.ts.j2",
        output_path: "ts/games/kings/v1/main.ts",
        source: KINGS_MAIN_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "kings-core",
                specifier: "../../../kings-core.js",
                names: &[
                    "C2SOutput",
                    "EndReason",
                    "Kind",
                    "LastAction",
                    "LobbyInfoInput",
                    "Phase",
                    "PieceState",
                    "PlayerMeta",
                    "S2CInput",
                    "SeatState",
                ],
            },
            BoundaryImport {
                module: "ember-loader",
                specifier: "../../../ember-loader.js",
                names: &["EventOutput"],
            },
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ember-boundary.js",
                names: &["HostBook"],
            },
        ],
    },
    BehaviourTemplate {
        name: "kings-main-test",
        source_path: "web/games/kings/v1/main.test.mts.j2",
        output_path: "node-ts/games/kings/v1/main.test.mts",
        source: KINGS_MAIN_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "kings-core",
            specifier: "../../../../ts/kings-core.js",
            names: &["C2SOutput", "S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "what-is-this-main",
        source_path: "web/games/what-is-this/v1/main.ts.j2",
        output_path: "ts/games/what-is-this/v1/main.ts",
        source: WHAT_IS_THIS_MAIN_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "what-is-this",
                specifier: "../../../what-is-this.js",
                names: &["DiagnosticReportOutput"],
            },
            BoundaryImport {
                module: "ember-loader",
                specifier: "../../../ember-loader.js",
                names: &["EventOutput"],
            },
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ember-boundary.js",
                names: &["HostBook"],
            },
        ],
    },
    BehaviourTemplate {
        name: "what-is-this-main-test",
        source_path: "web/games/what-is-this/v1/main.test.mts.j2",
        output_path: "node-ts/games/what-is-this/v1/main.test.mts",
        source: WHAT_IS_THIS_MAIN_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "what-is-this",
            specifier: "../../../../ts/what-is-this.js",
            names: &["DiagnosticReportOutput"],
        }],
    },
    BehaviourTemplate {
        name: "league-ui",
        source_path: "web/games/league/v4/ui.ts.j2",
        output_path: "ts/games/league/v4/ui.ts",
        source: LEAGUE_UI_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "league-core",
                specifier: "../../../league-core.js",
                names: &["LobbyInfoOutput", "PhaseOutput", "SlotInfoOutput"],
            },
            BoundaryImport {
                module: "ember-loader",
                specifier: "../../../ember-loader.js",
                names: &["EventOutput"],
            },
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ember-boundary.js",
                names: &["HostBook"],
            },
        ],
    },
    BehaviourTemplate {
        name: "league-ui-test",
        source_path: "web/games/league/v4/ui.test.mts.j2",
        output_path: "node-ts/games/league/v4/ui.test.mts",
        source: LEAGUE_UI_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "arena-settings",
        source_path: "web/games/arena/v31/settings.ts.j2",
        output_path: "ts/games/arena/v31/settings.ts",
        source: ARENA_SETTINGS_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena",
            specifier: "../../../arena.js",
            names: &["SnapshotOutput"],
        }],
    },
    BehaviourTemplate {
        name: "arena-rumble",
        source_path: "web/games/arena/v31/rumble.ts.j2",
        output_path: "ts/games/arena/v31/rumble.ts",
        source: ARENA_RUMBLE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "arena-main",
        source_path: "web/games/arena/v31/main.ts.j2",
        output_path: "ts/games/arena/v31/main.ts",
        source: ARENA_MAIN_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "arena",
                specifier: "../../../arena.js",
                names: &["OnlineConfigInput"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../arena-core.js",
                names: &["C2SOutput", "LobbyInfoInput", "S2CInput"],
            },
            BoundaryImport {
                module: "ember-loader",
                specifier: "../../../ember-loader.js",
                names: &["EventOutput"],
            },
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ember-boundary.js",
                names: &["HostBook"],
            },
        ],
    },
    BehaviourTemplate {
        name: "arena-main-test",
        source_path: "web/games/arena/v31/main.test.mts.j2",
        output_path: "node-ts/games/arena/v31/main.test.mts",
        source: ARENA_MAIN_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "hosts-test",
        source_path: "web/hosts.test.mts.j2",
        output_path: "node-ts/hosts.test.mts",
        source: HOSTS_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../ts/ember-boundary.js",
            names: &[
                "GameCatalog",
                "GameRelease",
                "HostBook",
                "HostEntry",
                "Mirror",
                "ServerGameId",
            ],
        }],
    },
    BehaviourTemplate {
        name: "loader-test",
        source_path: "web/loader.test.mts.j2",
        output_path: "node-ts/loader.test.mts",
        source: LOADER_TEST_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-loader",
                specifier: "../ts/ember-loader.js",
                names: &["Phase", "Status", "Event", "EventOutput"],
            },
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../ts/ember-boundary.js",
                names: &["GameCatalog", "GameRelease"],
            },
        ],
    },
    BehaviourTemplate {
        name: "wasm-progress-test",
        source_path: "web/wasm-progress.test.mts.j2",
        output_path: "node-ts/wasm-progress.test.mts",
        source: WASM_PROGRESS_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "check-hosts",
        source_path: "deploy/check-hosts.mts.j2",
        output_path: "node-ts/check-hosts.mts",
        source: CHECK_HOSTS_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../ts/ember-boundary.js",
            names: &[
                "GameCatalog",
                "GameRelease",
                "HostBook",
                "HostEntry",
                "Mirror",
                "ServerGameId",
            ],
        }],
    },
    BehaviourTemplate {
        name: "check-hosts-test",
        source_path: "deploy/check-hosts.test.mts.j2",
        output_path: "node-ts/check-hosts.test.mts",
        source: CHECK_HOSTS_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../ts/ember-boundary.js",
            names: &[
                "GameCatalog",
                "GameRelease",
                "HostBook",
                "HostEntry",
                "Mirror",
                "ServerGameId",
            ],
        }],
    },
    BehaviourTemplate {
        name: "fire-race",
        source_path: "web/games/fire/v2/race.ts.j2",
        output_path: "ts/games/fire/v2/race.ts",
        source: FIRE_RACE_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "fire-core",
                specifier: "../../../fire-core.js",
                names: &["C2SOutput", "LobbyInfoInput", "S2CInput"],
            },
            BoundaryImport {
                module: "ember-loader",
                specifier: "../../../ember-loader.js",
                names: &["Event"],
            },
        ],
    },
    BehaviourTemplate {
        name: "fire-garage",
        source_path: "web/games/fire/v2/garage.ts.j2",
        output_path: "ts/games/fire/v2/garage.ts",
        source: FIRE_GARAGE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "fire-test",
        source_path: "web/games/fire/v2/fire.test.mts.j2",
        output_path: "node-ts/fire.test.mts",
        source: FIRE_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "fire-core",
            specifier: "../ts/fire-core.js",
            names: &["S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "end-game-main",
        source_path: "web/games/end-game/v12/main.ts.j2",
        output_path: "ts/games/end-game/v12/main.ts",
        source: END_GAME_MAIN_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-loader",
            specifier: "../../../ember-loader.js",
            names: &["EventOutput"],
        }],
    },
    BehaviourTemplate {
        name: "end-game-dialogue",
        source_path: "web/games/end-game/v12/dialogue.ts.j2",
        output_path: "ts/games/end-game/v12/dialogue.ts",
        source: END_GAME_DIALOGUE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-castle-audio",
        source_path: "web/games/end-game/v12/castle-audio.ts.j2",
        output_path: "ts/games/end-game/v12/castle-audio.ts",
        source: END_GAME_CASTLE_AUDIO_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-castle-ui",
        source_path: "web/games/end-game/v12/castle-ui.ts.j2",
        output_path: "ts/games/end-game/v12/castle-ui.ts",
        source: END_GAME_CASTLE_UI_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-quality",
        source_path: "web/games/end-game/v12/quality.ts.j2",
        output_path: "ts/games/end-game/v12/quality.ts",
        source: END_GAME_QUALITY_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-voice-lines",
        source_path: "web/games/end-game/v12/voice-lines.ts.j2",
        output_path: "ts/games/end-game/v12/voice-lines.ts",
        source: END_GAME_VOICE_LINES_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-castle-test",
        source_path: "tools/end-game/castle.test.mts.j2",
        output_path: "node-ts/tools/end-game/castle.test.mts",
        source: END_GAME_CASTLE_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-dialogue-test",
        source_path: "tools/end-game/dialogue.test.mts.j2",
        output_path: "node-ts/tools/end-game/dialogue.test.mts",
        source: END_GAME_DIALOGUE_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-guard-test",
        source_path: "tools/end-game/guard.test.mts.j2",
        output_path: "node-ts/tools/end-game/guard.test.mts",
        source: END_GAME_GUARD_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-quality-test",
        source_path: "tools/end-game/quality.test.mts.j2",
        output_path: "node-ts/tools/end-game/quality.test.mts",
        source: END_GAME_QUALITY_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "end-game-main-boot-test",
        source_path: "tools/end-game/main-boot.test.mts.j2",
        output_path: "node-ts/tools/end-game/main-boot.test.mts",
        source: END_GAME_MAIN_BOOT_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v30-browser-killshot",
        source_path: "tools/v30/browser-killshot.cts.j2",
        output_path: "node-ts/tools/v30/browser-killshot.cts",
        source: V30_BROWSER_KILLSHOT_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v30-browser-supplies",
        source_path: "tools/v30/browser-supplies.cts.j2",
        output_path: "node-ts/tools/v30/browser-supplies.cts",
        source: V30_BROWSER_SUPPLIES_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena-core",
            specifier: "../../../ts/arena-core.js",
            names: &["SupplySpawn"],
        }],
    },
    BehaviourTemplate {
        name: "v30-network-killshot",
        source_path: "tools/v30/network-killshot.cts.j2",
        output_path: "node-ts/tools/v30/network-killshot.cts",
        source: V30_NETWORK_KILLSHOT_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v30-public-release",
        source_path: "tools/v30/public-release.cts.j2",
        output_path: "node-ts/tools/v30/public-release.cts",
        source: V30_PUBLIC_RELEASE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v30-publish-arena",
        source_path: "tools/v30/publish-arena.cts.j2",
        output_path: "node-ts/tools/v30/publish-arena.cts",
        source: V30_PUBLISH_ARENA_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v30-release-book",
        source_path: "tools/v30/release-book.cts.j2",
        output_path: "node-ts/tools/v30/release-book.cts",
        source: V30_RELEASE_BOOK_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBook", "HostEntry"],
        }],
    },
    BehaviourTemplate {
        name: "v30-release-book.test",
        source_path: "tools/v30/release-book.test.cts.j2",
        output_path: "node-ts/tools/v30/release-book.test.cts",
        source: V30_RELEASE_BOOK_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBook", "HostEntry"],
        }],
    },
    BehaviourTemplate {
        name: "v30-release-scope",
        source_path: "tools/v30/release-scope.cts.j2",
        output_path: "node-ts/tools/v30/release-scope.cts",
        source: V30_RELEASE_SCOPE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "Game"],
        }],
    },
    BehaviourTemplate {
        name: "v30-release-scope.test",
        source_path: "tools/v30/release-scope.test.cts.j2",
        output_path: "node-ts/tools/v30/release-scope.test.cts",
        source: V30_RELEASE_SCOPE_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "GameRelease"],
        }],
    },
    BehaviourTemplate {
        name: "v30-settings.test",
        source_path: "tools/v30/settings.test.cts.j2",
        output_path: "node-ts/tools/v30/settings.test.cts",
        source: V30_SETTINGS_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "julibrot-main-boot-test",
        source_path: "deploy/tests/fixtures/julibrot-main-boot.mts.j2",
        output_path: "node-ts/deploy/tests/fixtures/julibrot-main-boot.mts",
        source: JULIBROT_MAIN_BOOT_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-julibrot-app",
            specifier: "../../../../ts/ember-julibrot-app.js",
            names: &["PageSavedViewWire"],
        }],
    },
    BehaviourTemplate {
        name: "julibrot-lab",
        source_path: "web/labs/julibrot/lab.ts.j2",
        output_path: "ts/labs/julibrot/lab.ts",
        source: JULIBROT_LAB_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-julibrot-app",
            specifier: "../../ember-julibrot-app.js",
            names: &["PageFactsWire", "PageSavedViewWire", "FrameCaptureWire"],
        }],
    },
    BehaviourTemplate {
        name: "julibrot-main",
        source_path: "web/labs/julibrot/main.ts.j2",
        output_path: "ts/labs/julibrot/main.ts",
        source: JULIBROT_MAIN_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-julibrot-app",
            specifier: "../../ember-julibrot-app.js",
            names: &["PageFactsWire", "PageSavedViewWire"],
        }],
    },
    BehaviourTemplate {
        name: "julibrot-worker",
        source_path: "web/labs/julibrot/worker.ts.j2",
        output_path: "worker-ts/labs/julibrot/worker.ts",
        source: JULIBROT_WORKER_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "julibrot-drive",
        source_path: "web/labs/julibrot/drive.ts.j2",
        output_path: "ts/labs/julibrot/drive.ts",
        source: JULIBROT_DRIVE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-julibrot-app",
            specifier: "../../ember-julibrot-app.js",
            names: &["PageSavedViewWire", "PageFactsWire"],
        }],
    },
    BehaviourTemplate {
        name: "v29-release-book",
        source_path: "tools/v29/release-book.cts.j2",
        output_path: "node-ts/tools/v29/release-book.cts",
        source: V29_RELEASE_BOOK_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["HostBook", "HostEntry", "Mirror"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "v29-release-book-test",
        source_path: "tools/v29/release-book.test.cts.j2",
        output_path: "node-ts/tools/v29/release-book.test.cts",
        source: V29_RELEASE_BOOK_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBook", "HostEntry", "Mirror"],
        }],
    },
    BehaviourTemplate {
        name: "arena-wire-number-view",
        source_path: "tools/arena-wire-number-view.cts.j2",
        output_path: "node-ts/tools/arena-wire-number-view.cts",
        source: ARENA_WIRE_NUMBER_VIEW_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v28-browser-controls",
        source_path: "tools/v28/browser-controls.cts.j2",
        output_path: "node-ts/tools/v28/browser-controls.cts",
        source: V28_BROWSER_CONTROLS_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["HostBook"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["C2SInput", "S2COutput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "v28-public-release",
        source_path: "tools/v28/public-release.cts.j2",
        output_path: "node-ts/tools/v28/public-release.cts",
        source: V28_PUBLIC_RELEASE_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["GameCatalog", "HostBook"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["C2SInput", "S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "v28-settings-test",
        source_path: "tools/v28/settings.test.cts.j2",
        output_path: "node-ts/tools/v28/settings.test.cts",
        source: V28_SETTINGS_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v29-browser-harbor",
        source_path: "tools/v29/browser-harbor.cts.j2",
        output_path: "node-ts/tools/v29/browser-harbor.cts",
        source: V29_BROWSER_HARBOR_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "arena",
                specifier: "../../../ts/arena.js",
                names: &["OnlineConfigInput"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["C2SInput", "S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "v29-browser-parkour",
        source_path: "tools/v29/browser-parkour.cts.j2",
        output_path: "node-ts/tools/v29/browser-parkour.cts",
        source: V29_BROWSER_PARKOUR_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["HostBook"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["C2SInput", "S2COutput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "v29-network-parkour",
        source_path: "tools/v29/network-parkour.cts.j2",
        output_path: "node-ts/tools/v29/network-parkour.cts",
        source: V29_NETWORK_PARKOUR_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena-core",
            specifier: "../../../ts/arena-core.js",
            names: &["C2SInput", "PStateOutput", "S2COutput"],
        }],
    },
    BehaviourTemplate {
        name: "v29-public-release",
        source_path: "tools/v29/public-release.cts.j2",
        output_path: "node-ts/tools/v29/public-release.cts",
        source: V29_PUBLIC_RELEASE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v29-publish-arena",
        source_path: "tools/v29/publish-arena.cts.j2",
        output_path: "node-ts/tools/v29/publish-arena.cts",
        source: V29_PUBLISH_ARENA_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v29-settings-test",
        source_path: "tools/v29/settings.test.cts.j2",
        output_path: "node-ts/tools/v29/settings.test.cts",
        source: V29_SETTINGS_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "layer-index",
        source_path: "web/labs/layer/index.ts.j2",
        output_path: "ts/labs/layer/index.ts",
        source: LAYER_INDEX_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-lab-layer",
            specifier: "../../ember-lab-layer.js",
            names: &["DemoFactsOutput", "StepReportOutput"],
        }],
    },
    BehaviourTemplate {
        name: "heap-index",
        source_path: "web/labs/heap/index.ts.j2",
        output_path: "ts/labs/heap/index.ts",
        source: HEAP_INDEX_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-lab-heap",
            specifier: "../../ember-lab-heap.js",
            names: &[
                "BatchReportOutput",
                "ConformanceReportOutput",
                "InitReportOutput",
                "SelectionReportOutput",
            ],
        }],
    },
    BehaviourTemplate {
        name: "heap-bench",
        source_path: "web/labs/heap/bench.ts.j2",
        output_path: "ts/labs/heap/bench.ts",
        source: HEAP_BENCH_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-lab-heap",
            specifier: "../../ember-lab-heap.js",
            names: &["DrawReportOutput", "MeasurementOutput"],
        }],
    },
    BehaviourTemplate {
        name: "heap-spike",
        source_path: "web/labs/heap/spike.ts.j2",
        output_path: "ts/labs/heap/spike.ts",
        source: HEAP_SPIKE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-lab-heap",
            specifier: "../../ember-lab-heap.js",
            names: &["SpikeReportOutput"],
        }],
    },
    BehaviourTemplate {
        name: "league-publish-host",
        source_path: "tools/league/publish-host.cts.j2",
        output_path: "node-ts/tools/league/publish-host.cts",
        source: LEAGUE_PUBLISH_HOST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBook", "HostEntry"],
        }],
    },
    BehaviourTemplate {
        name: "league-preview",
        source_path: "tools/league/preview.cts.j2",
        output_path: "node-ts/tools/league/preview.cts",
        source: LEAGUE_PREVIEW_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "league-publish",
        source_path: "tools/league/publish.cts.j2",
        output_path: "node-ts/tools/league/publish.cts",
        source: LEAGUE_PUBLISH_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["GameCatalog", "HostBook"],
            },
            BoundaryImport {
                module: "league-core",
                specifier: "../../../ts/league-core.js",
                names: &["S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "league-prove-live",
        source_path: "tools/league/prove-live.cts.j2",
        output_path: "node-ts/tools/league/prove-live.cts",
        source: LEAGUE_PROVE_LIVE_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["GameCatalog", "HostBook", "HostEntry", "GameRelease"],
            },
            BoundaryImport {
                module: "league-core",
                specifier: "../../../ts/league-core.js",
                names: &["S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "league-publish-landing",
        source_path: "tools/league/publish-landing.cts.j2",
        output_path: "node-ts/tools/league/publish-landing.cts",
        source: LEAGUE_PUBLISH_LANDING_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog"],
        }],
    },
    BehaviourTemplate {
        name: "league-prove-landing",
        source_path: "tools/league/prove-landing.cts.j2",
        output_path: "node-ts/tools/league/prove-landing.cts",
        source: LEAGUE_PROVE_LANDING_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog"],
        }],
    },
    BehaviourTemplate {
        name: "league-deployment.test",
        source_path: "tools/league/deployment.test.cts.j2",
        output_path: "node-ts/tools/league/deployment.test.cts",
        source: LEAGUE_DEPLOYMENT_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-landing-publish.test",
        source_path: "tools/league/landing-publish.test.cts.j2",
        output_path: "node-ts/tools/league/landing-publish.test.cts",
        source: LEAGUE_LANDING_PUBLISH_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-server-compatibility.test",
        source_path: "tools/league/server-compatibility.test.mts.j2",
        output_path: "node-ts/tools/league/server-compatibility.test.mts",
        source: LEAGUE_SERVER_COMPATIBILITY_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-landing-smoke",
        source_path: "tools/league/landing-smoke.cts.j2",
        output_path: "node-ts/tools/league/landing-smoke.cts",
        source: LEAGUE_LANDING_SMOKE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-browser-types",
        source_path: "tools/league/browser-types.cts.j2",
        output_path: "node-ts/tools/league/browser-types.cts",
        source: LEAGUE_BROWSER_TYPES_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-ui-v3-smoke",
        source_path: "tools/league/ui-v3-smoke.cts.j2",
        output_path: "node-ts/tools/league/ui-v3-smoke.cts",
        source: LEAGUE_UI_V3_SMOKE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-draft-race",
        source_path: "tools/league/draft-race.cts.j2",
        output_path: "node-ts/tools/league/draft-race.cts",
        source: LEAGUE_DRAFT_RACE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "league-core",
            specifier: "../../../ts/league-core.js",
            names: &["C2SInput", "S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "league-public-smoke",
        source_path: "tools/league/public-smoke.cts.j2",
        output_path: "node-ts/tools/league/public-smoke.cts",
        source: LEAGUE_PUBLIC_SMOKE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "league-core",
            specifier: "../../../ts/league-core.js",
            names: &["C2SInput", "S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "league-bindings-smoke",
        source_path: "tools/league/bindings-smoke.cts.j2",
        output_path: "node-ts/tools/league/bindings-smoke.cts",
        source: LEAGUE_BINDINGS_SMOKE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-ui-v2-smoke",
        source_path: "tools/league/ui-v2-smoke.cts.j2",
        output_path: "node-ts/tools/league/ui-v2-smoke.cts",
        source: LEAGUE_UI_V2_SMOKE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-visual-v4",
        source_path: "tools/league/visual-v4.cts.j2",
        output_path: "node-ts/tools/league/visual-v4.cts",
        source: LEAGUE_VISUAL_V4_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-trailer-gameplay",
        source_path: "tools/league/trailer-gameplay.cts.j2",
        output_path: "node-ts/tools/league/trailer-gameplay.cts",
        source: LEAGUE_TRAILER_GAMEPLAY_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "league-combat-gallery",
        source_path: "tools/league/combat-gallery.cts.j2",
        output_path: "node-ts/tools/league/combat-gallery.cts",
        source: LEAGUE_COMBAT_GALLERY_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "league-core",
                specifier: "../../../ts/league-core.js",
                names: &["OnlineConfigInput"],
            },
            BoundaryImport {
                module: "league-core",
                specifier: "../../../ts/league-core.js",
                names: &["C2SInput", "S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "league-browser",
        source_path: "tools/league/browser.cts.j2",
        output_path: "node-ts/tools/league/browser.cts",
        source: LEAGUE_BROWSER_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["GameCatalog", "HostBook"],
            },
            BoundaryImport {
                module: "league-core",
                specifier: "../../../ts/league-core.js",
                names: &["C2SInput", "S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "trailer-make-captions",
        source_path: "tools/trailer/make-captions.cts.j2",
        output_path: "node-ts/tools/trailer/make-captions.cts",
        source: TRAILER_CAPTIONS_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "trailer-contact-sheet",
        source_path: "tools/trailer/contact-sheet.cts.j2",
        output_path: "node-ts/tools/trailer/contact-sheet.cts",
        source: TRAILER_CONTACT_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "trailer-contact-sheet-browser",
        source_path: "tools/trailer/contact-sheet.browser.ts.j2",
        output_path: "ts/tools/trailer/contact-sheet.browser.ts",
        source: TRAILER_CONTACT_BROWSER_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "trailer-title-card",
        source_path: "tools/trailer/title-card.cts.j2",
        output_path: "node-ts/tools/trailer/title-card.cts",
        source: TRAILER_TITLE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "trailer-typed-tools-test",
        source_path: "tools/trailer/typed-tools.test.mts.j2",
        output_path: "node-ts/tools/trailer/typed-tools.test.mts",
        source: TRAILER_TOOLS_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v24-network-smoke",
        source_path: "tools/v24/network-smoke.cts.j2",
        output_path: "node-ts/tools/v24/network-smoke.cts",
        source: V24_NETWORK_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v24-network-tools-test",
        source_path: "tools/v24/network-tools.test.mts.j2",
        output_path: "node-ts/tools/v24/network-tools.test.mts",
        source: V24_NETWORK_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v25-network-harbor",
        source_path: "tools/v25/network-harbor.cts.j2",
        output_path: "node-ts/tools/v25/network-harbor.cts",
        source: V25_NETWORK_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v22-browser-environment-smoke",
        source_path: "tools/v22/browser-environment-smoke.cts.j2",
        output_path: "node-ts/tools/v22/browser-environment-smoke.cts",
        source: V22_ENVIRONMENT_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v22-browser-environment-browser",
        source_path: "tools/v22/browser-environment.browser.ts.j2",
        output_path: "ts/tools/v22/browser-environment.browser.ts",
        source: V22_ENVIRONMENT_BROWSER_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena",
            specifier: "../../arena.js",
            names: &["OnlineConfigInput"],
        }],
    },
    BehaviourTemplate {
        name: "v22-browser-environment-test",
        source_path: "tools/v22/browser-environment.test.mts.j2",
        output_path: "node-ts/tools/v22/browser-environment.test.mts",
        source: V22_ENVIRONMENT_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v23-browser-grips",
        source_path: "tools/v23/browser-grips.cts.j2",
        output_path: "node-ts/tools/v23/browser-grips.cts",
        source: V23_GRIPS_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v23-browser-grips-browser",
        source_path: "tools/v23/browser-grips.browser.ts.j2",
        output_path: "ts/tools/v23/browser-grips.browser.ts",
        source: V23_GRIPS_BROWSER_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena",
            specifier: "../../arena.js",
            names: &["OnlineConfigInput"],
        }],
    },
    BehaviourTemplate {
        name: "v23-browser-grips-test",
        source_path: "tools/v23/browser-grips.test.mts.j2",
        output_path: "node-ts/tools/v23/browser-grips.test.mts",
        source: V23_GRIPS_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "trailer-probe-look",
        source_path: "tools/trailer/probe-look.cts.j2",
        output_path: "node-ts/tools/trailer/probe-look.cts",
        source: TRAILER_PROBE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBookInput"],
        }],
    },
    BehaviourTemplate {
        name: "trailer-probe-look-browser",
        source_path: "tools/trailer/probe-look.browser.ts.j2",
        output_path: "ts/tools/trailer/probe-look.browser.ts",
        source: TRAILER_PROBE_BROWSER_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena-core",
            specifier: "../../arena-core.js",
            names: &["C2SInput", "S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "trailer-probe-look-test",
        source_path: "tools/trailer/probe-look.test.mts.j2",
        output_path: "node-ts/tools/trailer/probe-look.test.mts",
        source: TRAILER_PROBE_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v25-browser-harbor",
        source_path: "tools/v25/browser-harbor.cts.j2",
        output_path: "node-ts/tools/v25/browser-harbor.cts",
        source: V25_HARBOR_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v25-browser-harbor-browser",
        source_path: "tools/v25/browser-harbor.browser.ts.j2",
        output_path: "ts/tools/v25/browser-harbor.browser.ts",
        source: V25_HARBOR_BROWSER_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena",
            specifier: "../../arena.js",
            names: &["OnlineConfigInput"],
        }],
    },
    BehaviourTemplate {
        name: "v25-browser-harbor-test",
        source_path: "tools/v25/browser-harbor.test.mts.j2",
        output_path: "node-ts/tools/v25/browser-harbor.test.mts",
        source: V25_HARBOR_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "trailer-capture-gameplay",
        source_path: "tools/trailer/capture-gameplay.cts.j2",
        output_path: "node-ts/tools/trailer/capture-gameplay.cts",
        source: TRAILER_CAPTURE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBookInput"],
        }],
    },
    BehaviourTemplate {
        name: "trailer-capture-gameplay-browser",
        source_path: "tools/trailer/capture-gameplay.browser.ts.j2",
        output_path: "ts/tools/trailer/capture-gameplay.browser.ts",
        source: TRAILER_CAPTURE_BROWSER_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena-core",
            specifier: "../../arena-core.js",
            names: &["C2SInput", "S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "trailer-capture-gameplay-test",
        source_path: "tools/trailer/capture-gameplay.test.mts.j2",
        output_path: "node-ts/tools/trailer/capture-gameplay.test.mts",
        source: TRAILER_CAPTURE_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v24-browser-ads",
        source_path: "tools/v24/browser-ads.cts.j2",
        output_path: "node-ts/tools/v24/browser-ads.cts",
        source: V24_ADS_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v24-browser-ads-browser",
        source_path: "tools/v24/browser-ads.browser.ts.j2",
        output_path: "ts/tools/v24/browser-ads.browser.ts",
        source: V24_ADS_BROWSER_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena",
            specifier: "../../arena.js",
            names: &["OnlineConfigInput"],
        }],
    },
    BehaviourTemplate {
        name: "v24-browser-ads-test",
        source_path: "tools/v24/browser-ads.test.mts.j2",
        output_path: "node-ts/tools/v24/browser-ads.test.mts",
        source: V24_ADS_TEST_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v31-shotgun-events",
        source_path: "tools/v31/shotgun-events.cts.j2",
        output_path: "node-ts/tools/v31/shotgun-events.cts",
        source: V31_SHOTGUN_EVENTS_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena-core",
            specifier: "../../../ts/arena-core.js",
            names: &["S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "v31-shotgun-events-test",
        source_path: "tools/v31/shotgun-events.test.cts.j2",
        output_path: "node-ts/tools/v31/shotgun-events.test.cts",
        source: V31_SHOTGUN_EVENTS_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena-core",
            specifier: "../../../ts/arena-core.js",
            names: &["S2CInput"],
        }],
    },
    BehaviourTemplate {
        name: "v31-network-shotgun",
        source_path: "tools/v31/network-shotgun.cts.j2",
        output_path: "node-ts/tools/v31/network-shotgun.cts",
        source: V31_NETWORK_SHOTGUN_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena-core",
            specifier: "../../../ts/arena-core.js",
            names: &["C2SInput", "PStateOutput", "S2COutput"],
        }],
    },
    BehaviourTemplate {
        name: "end-game-v10-asset-voice-lines",
        source_path: "assets/end-game/v10/voice-lines.ts.j2",
        output_path: "ts/assets/end-game/v10/voice-lines.ts",
        source: END_GAME_V10_ASSET_VOICE_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v31-release-book",
        source_path: "tools/v31/release-book.cts.j2",
        output_path: "node-ts/tools/v31/release-book.cts",
        source: V31_RELEASE_BOOK_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["HostBook", "HostEntry", "Mirror"],
            },
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["S2CInput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "v31-release-book-test",
        source_path: "tools/v31/release-book.test.cts.j2",
        output_path: "node-ts/tools/v31/release-book.test.cts",
        source: V31_RELEASE_BOOK_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["HostBook", "HostEntry", "Mirror"],
        }],
    },
    BehaviourTemplate {
        name: "v31-release-scope",
        source_path: "tools/v31/release-scope.cts.j2",
        output_path: "node-ts/tools/v31/release-scope.cts",
        source: V31_RELEASE_SCOPE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "GameRelease", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v31-release-scope-test",
        source_path: "tools/v31/release-scope.test.cts.j2",
        output_path: "node-ts/tools/v31/release-scope.test.cts",
        source: V31_RELEASE_SCOPE_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "GameRelease", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v31-publish-arena",
        source_path: "tools/v31/publish-arena.cts.j2",
        output_path: "node-ts/tools/v31/publish-arena.cts",
        source: V31_PUBLISH_ARENA_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v31-public-release",
        source_path: "tools/v31/public-release.cts.j2",
        output_path: "node-ts/tools/v31/public-release.cts",
        source: V31_PUBLIC_RELEASE_TEMPLATE,
        imports: &[BoundaryImport {
            module: "ember-boundary",
            specifier: "../../../ts/ember-boundary.js",
            names: &["GameCatalog", "HostBook"],
        }],
    },
    BehaviourTemplate {
        name: "v31-settings-test",
        source_path: "tools/v31/settings.test.cts.j2",
        output_path: "node-ts/tools/v31/settings.test.cts",
        source: V31_SETTINGS_TEST_TEMPLATE,
        imports: &[BoundaryImport {
            module: "arena",
            specifier: "../../../ts/arena.js",
            names: &["SnapshotOutput"],
        }],
    },
    BehaviourTemplate {
        name: "v31-build-shotgun",
        source_path: "tools/v31/build_shotgun.cts.j2",
        output_path: "node-ts/tools/v31/build_shotgun.cts",
        source: V31_BUILD_SHOTGUN_TEMPLATE,
        imports: &[],
    },
    BehaviourTemplate {
        name: "v31-browser-grips",
        source_path: "tools/v31/browser-grips.cts.j2",
        output_path: "node-ts/tools/v31/browser-grips.cts",
        source: V31_BROWSER_GRIPS_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["C2SInput", "PStateOutput", "S2COutput"],
            },
            BoundaryImport {
                module: "arena",
                specifier: "../../../ts/arena.js",
                names: &["SnapshotOutput"],
            },
        ],
    },
    BehaviourTemplate {
        name: "v31-browser-killshot",
        source_path: "tools/v31/browser-killshot.cts.j2",
        output_path: "node-ts/tools/v31/browser-killshot.cts",
        source: V31_BROWSER_KILLSHOT_TEMPLATE,
        imports: &[
            BoundaryImport {
                module: "arena-core",
                specifier: "../../../ts/arena-core.js",
                names: &["C2SInput", "PStateOutput", "S2COutput"],
            },
            BoundaryImport {
                module: "ember-boundary",
                specifier: "../../../ts/ember-boundary.js",
                names: &["HostBook"],
            },
        ],
    },
];

#[derive(Clone, Debug, Eq, PartialEq)]
/// One generated artifact relative to the SHA-scoped output root.
pub struct RenderedFile {
    /// Stable slash-separated path.
    pub path: String,
    /// Exact bytes written to disk.
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
/// All artifacts rendered from one source identifier.
pub struct RenderedBundle {
    /// Source commit or fixed test identifier.
    pub source_sha: String,
    /// Hash of the registered production template names and sources.
    pub template_source_hash: String,
    /// Sorted fields containing 64-bit integers and their declarations.
    pub integer_64_fields: Vec<Integer64Field>,
    /// Emitted files, excluding the self-referential manifest.
    pub files: Vec<RenderedFile>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
/// Script representation selected for one 64-bit boundary field.
pub enum Integer64Representation {
    /// Preserve all identity bits as a TypeScript `bigint`.
    Exact,
    /// Use a TypeScript `number` within a declared bound.
    Precise,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
/// One generated 64-bit field declaration.
pub struct Integer64Field {
    /// Stable module, type, optional variant and field path.
    pub path: String,
    /// TypeScript representation selected by the Rust field.
    pub representation: Integer64Representation,
    /// Precision premise for `Precise`, or null for `Exact`.
    pub bound: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
/// Provenance for a generated file.
pub struct ManifestFile {
    /// SHA-scoped file location.
    pub path: String,
    /// Fixed compiler-input location, when this file is compiled.
    pub compiler_path: Option<String>,
    /// Exact byte length.
    pub bytes: usize,
    /// Lower-case SHA-256 digest.
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
/// Provenance manifest written beside a generated bundle.
pub struct Manifest {
    /// Source commit or fixed test identifier.
    pub source_sha: String,
    /// SHA-scoped output root.
    pub source_root: String,
    /// Stable compiler-input root refreshed by this invocation.
    pub compiler_root: String,
    /// Stable Node compiler-input root refreshed by this invocation.
    pub node_compiler_root: String,
    /// Stable `WebWorker` compiler-input root refreshed by this invocation.
    pub worker_compiler_root: String,
    /// Hash of every registered production template.
    pub template_source_hash: String,
    /// Sorted fields containing 64-bit integers and their declarations.
    pub integer_64_fields: Vec<Integer64Field>,
    /// Every emitted file except this manifest.
    pub files: Vec<ManifestFile>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
/// Mapping from one rendered TypeScript input back to its tracked template.
pub struct RenderedLineMap {
    /// Mapping format version.
    pub version: u8,
    /// Slash-separated path relative to the generated bundle root.
    pub rendered_path: String,
    /// Canonical tracked template path.
    pub template_path: String,
    /// Template line for each rendered line, or null for generated preamble.
    pub lines: Vec<Option<usize>>,
}

#[derive(Serialize)]
struct BehaviourImportContext {
    module: String,
    names: Vec<String>,
}

#[derive(Serialize)]
struct DeclarationContext {
    name: String,
    input: String,
    output: String,
    canonical: String,
}

#[derive(Serialize)]
struct UnionContext {
    type_name: String,
    alias: String,
    module: String,
    function_name: String,
    discriminant: String,
    cases: Vec<String>,
}

struct Feed {
    module: &'static str,
    descriptions: Vec<&'static Description>,
}

/// Return the stable hash of all production template names and bytes.
#[must_use]
pub fn template_source_hash() -> String {
    let mut hasher = Sha256::new();
    for (name, source) in CORE_TEMPLATES {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(source.as_bytes());
        hasher.update([u8::MAX]);
    }
    for template in BEHAVIOUR_TEMPLATES {
        hasher.update(template.name.as_bytes());
        hasher.update([0]);
        hasher.update(template.source_path.as_bytes());
        hasher.update([0]);
        hasher.update(template.source.as_bytes());
        hasher.update([u8::MAX]);
    }
    hex(&hasher.finalize())
}

/// Render every production declaration, schema and exhaustive consumer.
///
/// # Errors
///
/// Returns an error when the source identifier is empty, a registration feed
/// omits a referenced named type, or a strict template cannot render.
pub fn render(source_sha: &str, game_ids: &[String]) -> WebgenResult<RenderedBundle> {
    if source_sha.is_empty() {
        return Err("source SHA is empty".into());
    }
    let feeds = feeds();
    validate_feeds(&feeds)?;
    let integer_64_fields = integer_64_fields(&feeds)?;
    let environment = environment()?;
    let game_ids = game_ids
        .iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    let server_game_ids = server_game_ids(&feeds, &game_ids)?;
    let game_ids = game_ids
        .iter()
        .map(serde_json::to_string)
        .collect::<Result<Vec<_>, _>>()?;
    let server_game_ids = server_game_ids
        .iter()
        .map(serde_json::to_string)
        .collect::<Result<Vec<_>, _>>()?;
    let mut files = Vec::new();
    for feed in &feeds {
        let declarations = feed
            .descriptions
            .iter()
            .map(|description| declaration_context(description))
            .collect::<Vec<_>>();
        let feed_game_ids: &[String] = if feed.module == "ember-boundary" {
            &game_ids
        } else {
            &[]
        };
        let feed_server_game_ids: &[String] = if feed.module == "ember-boundary" {
            &server_game_ids
        } else {
            &[]
        };
        let rendered = environment.get_template("declaration")?.render(context! {
            declarations,
            game_ids => feed_game_ids,
            server_game_ids => feed_server_game_ids,
        })?;
        files.push(RenderedFile {
            path: format!("ts/{}.d.ts", feed.module),
            bytes: clean_rendered(&rendered),
        });
    }
    let unions = union_contexts(&feeds);
    let exhaustive = environment
        .get_template("exhaustive")?
        .render(context! { unions })?;
    files.push(RenderedFile {
        path: "ts/exhaustive-consumer.ts".into(),
        bytes: clean_rendered(&exhaustive),
    });
    let wasm_bindgen_compat = environment
        .get_template("wasm-bindgen-compat")?
        .render(context! {})?;
    files.push(RenderedFile {
        path: "ts/wasm-bindgen-compat.d.ts".into(),
        bytes: clean_rendered(&wasm_bindgen_compat),
    });
    files.extend(render_behaviour_templates(
        &environment,
        &feeds,
        source_sha,
    )?);
    files.extend(schema_files()?);
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(RenderedBundle {
        source_sha: source_sha.into(),
        template_source_hash: template_source_hash(),
        integer_64_fields,
        files,
    })
}

/// Write a bundle to its SHA-scoped root and refresh the fixed compiler tree.
///
/// Existing `ts` and `schema` children are replaced, while a sibling
/// `pkg-types` directory staged by wasm-bindgen is retained.
///
/// # Errors
///
/// Returns an error for an unsafe output layout or any failed filesystem or
/// manifest serialization operation.
pub fn write(out: &Path, bundle: &RenderedBundle) -> WebgenResult<Manifest> {
    let parent = out
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or("output must have a parent directory")?;
    if out.file_name().and_then(|name| name.to_str()) == Some("ts") {
        return Err("SHA-scoped output cannot be the fixed ts directory".into());
    }
    let compiler_root = parent.join("ts");
    let node_compiler_root = parent.join("node-ts");
    let worker_compiler_root = parent.join("worker-ts");
    remove_dir(&out.join("ts"))?;
    remove_dir(&out.join("node-ts"))?;
    remove_dir(&out.join("worker-ts"))?;
    remove_dir(&out.join("schema"))?;
    remove_dir(&compiler_root)?;
    remove_dir(&node_compiler_root)?;
    remove_dir(&worker_compiler_root)?;
    remove_file(&out.join("manifest.json"))?;

    let mut manifest_files = Vec::with_capacity(bundle.files.len());
    for file in &bundle.files {
        let relative = Path::new(&file.path);
        let destination = out.join(relative);
        write_file(&destination, &file.bytes)?;
        let compiler_path = relative
            .strip_prefix("ts")
            .ok()
            .map(|compiler_relative| compiler_root.join(compiler_relative))
            .or_else(|| {
                relative
                    .strip_prefix("node-ts")
                    .ok()
                    .map(|compiler_relative| node_compiler_root.join(compiler_relative))
            })
            .or_else(|| {
                relative
                    .strip_prefix("worker-ts")
                    .ok()
                    .map(|compiler_relative| worker_compiler_root.join(compiler_relative))
            });
        let compiler_display = if let Some(fixed) = &compiler_path {
            write_file(fixed, &file.bytes)?;
            Some(path_string(fixed))
        } else {
            None
        };
        manifest_files.push(ManifestFile {
            path: path_string(&destination),
            compiler_path: compiler_display,
            bytes: file.bytes.len(),
            sha256: sha256(&file.bytes),
        });
    }
    let manifest = Manifest {
        source_sha: bundle.source_sha.clone(),
        source_root: path_string(out),
        compiler_root: path_string(&compiler_root),
        node_compiler_root: path_string(&node_compiler_root),
        worker_compiler_root: path_string(&worker_compiler_root),
        template_source_hash: bundle.template_source_hash.clone(),
        integer_64_fields: bundle.integer_64_fields.clone(),
        files: manifest_files,
    };
    let mut bytes = serde_json::to_vec_pretty(&manifest)?;
    bytes.push(b'\n');
    write_file(&out.join("manifest.json"), &bytes)?;
    Ok(manifest)
}

/// Parse and validate the real game catalog, returning its sorted identifiers.
///
/// # Errors
///
/// Returns an error when the file cannot be read, is not a valid catalog, or
/// contains a duplicate or empty game identifier.
pub fn game_ids(path: &Path) -> WebgenResult<Vec<String>> {
    let catalog: GameCatalog = serde_json::from_slice(&fs::read(path)?)?;
    let mut ids = catalog
        .games
        .into_iter()
        .map(|game| game.id)
        .collect::<Vec<_>>();
    ids.sort();
    if ids.iter().any(String::is_empty) {
        return Err("catalog contains an empty game id".into());
    }
    let before = ids.len();
    ids.dedup();
    if ids.len() != before {
        return Err("catalog contains duplicate game ids".into());
    }
    Ok(ids)
}

/// Map TypeScript diagnostics for rendered inputs back to tracked templates.
///
/// Diagnostics without a readable adjacent line map are returned unchanged.
/// A mapped diagnostic retains its rendered coordinate in brackets.
///
/// # Errors
///
/// Returns an error when an adjacent map exists but is unreadable or invalid.
pub fn map_diagnostics(diagnostics: &str) -> WebgenResult<String> {
    let mut output = String::new();
    for line in diagnostics.lines() {
        if let Some(mapped) = map_diagnostic_line(line)? {
            writeln!(output, "{mapped}")?;
        } else {
            writeln!(output, "{line}")?;
        }
    }
    Ok(output)
}

fn map_diagnostic_line(line: &str) -> WebgenResult<Option<String>> {
    let Some(coordinate_end) = line.find("): ") else {
        return Ok(None);
    };
    let Some(coordinate_start) = line[..coordinate_end].rfind('(') else {
        return Ok(None);
    };
    let rendered_path = &line[..coordinate_start];
    let Some((rendered_line, rendered_column)) =
        parse_coordinate(&line[coordinate_start + 1..coordinate_end])
    else {
        return Ok(None);
    };
    let map_path = PathBuf::from(format!("{rendered_path}.map.json"));
    let map_bytes = match fs::read(&map_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let line_map: RenderedLineMap = serde_json::from_slice(&map_bytes)?;
    if line_map.version != 1 {
        return Err(format!(
            "unsupported rendered line-map version in {}",
            path_string(&map_path)
        )
        .into());
    }
    let Some(Some(template_line)) = line_map.lines.get(rendered_line.saturating_sub(1)) else {
        return Ok(None);
    };
    let message = &line[coordinate_end + 3..];
    Ok(Some(format!(
        "{}({template_line},{rendered_column}): {message} [rendered {rendered_path}({rendered_line},{rendered_column})]",
        line_map.template_path
    )))
}

fn parse_coordinate(value: &str) -> Option<(usize, usize)> {
    let (line, column) = value.split_once(',')?;
    Some((line.parse().ok()?, column.parse().ok()?))
}

/// Return every generated union and its descriptor-owned variant count.
#[must_use]
pub fn union_variant_counts() -> Vec<(String, String, usize)> {
    feeds()
        .into_iter()
        .flat_map(|feed| {
            feed.descriptions
                .into_iter()
                .filter(|description| description.variant_count() != 0)
                .map(move |description| {
                    (
                        feed.module.into(),
                        description.name.into(),
                        description.variant_count(),
                    )
                })
        })
        .collect()
}

fn feeds() -> [Feed; 11] {
    [
        Feed {
            module: "arena",
            descriptions: arena_bridge::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "arena-core",
            descriptions: arena_core::proto::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "fire-core",
            descriptions: fire_core::proto::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "kings-core",
            descriptions: kings_core::proto::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "league-core",
            descriptions: league_core::proto::boundary_descriptions()
                .iter()
                .chain(league_bridge::boundary_descriptions())
                .copied()
                .collect(),
        },
        Feed {
            module: "ember-loader",
            descriptions: ember_loader::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "ember-lab-layer",
            descriptions: ember_lab_layer_boundary::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "ember-lab-heap",
            descriptions: ember_lab_heap_boundary::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "ember-boundary",
            descriptions: ember_boundary::models::boundary_descriptions().to_vec(),
        },
        Feed {
            module: "what-is-this",
            descriptions: what_is_this_boundary::report::descriptions().to_vec(),
        },
        Feed {
            module: "ember-julibrot-app",
            descriptions: ember_julibrot_boundary::boundary_descriptions().to_vec(),
        },
    ]
}

fn environment() -> WebgenResult<Environment<'static>> {
    let mut environment = Environment::new();
    environment.set_undefined_behavior(UndefinedBehavior::Strict);
    for (name, source) in CORE_TEMPLATES {
        environment.add_template(name, source)?;
    }
    for template in BEHAVIOUR_TEMPLATES {
        environment.add_template(template.name, template.source)?;
    }
    Ok(environment)
}

fn render_behaviour_templates(
    environment: &Environment<'_>,
    feeds: &[Feed],
    source_sha: &str,
) -> WebgenResult<Vec<RenderedFile>> {
    let mut files = Vec::new();
    for template in BEHAVIOUR_TEMPLATES {
        validate_behaviour_template(&template, feeds)?;
        let imports = template
            .imports
            .iter()
            .map(|boundary_import| BehaviourImportContext {
                module: boundary_import.module.into(),
                names: boundary_import
                    .names
                    .iter()
                    .map(|name| (*name).into())
                    .collect(),
            })
            .collect::<Vec<_>>();
        let rendered_body = environment
            .get_template(template.name)?
            .render(context! { imports, source_sha })?;
        if rendered_body.lines().count() != template.source.lines().count() {
            return Err(format!(
                "behaviour template {} must preserve its source line count",
                template.source_path
            )
            .into());
        }
        let mut rendered = format!(
            "// Generated from {} at {source_sha}. Do not edit.\n",
            template.source_path
        );
        for boundary_import in template.imports {
            let names = boundary_import.names.join(", ");
            let _ = writeln!(
                rendered,
                "import type {{ {names} }} from '{}';",
                boundary_import.specifier
            );
        }
        rendered.push('\n');
        rendered.push_str(&rendered_body);
        let rendered_bytes = clean_rendered(&rendered);
        let rendered_line_count = rendered_bytes.split(|byte| *byte == b'\n').count() - 1;
        let preamble_lines = 2 + template.imports.len();
        let mut lines = vec![None; preamble_lines];
        lines.extend((1..=template.source.lines().count()).map(Some));
        if lines.len() != rendered_line_count {
            return Err(format!(
                "behaviour template {} produced an inconsistent line map",
                template.source_path
            )
            .into());
        }
        let line_map = RenderedLineMap {
            version: 1,
            rendered_path: template.output_path.into(),
            template_path: template.source_path.into(),
            lines,
        };
        let mut line_map_bytes = serde_json::to_vec_pretty(&line_map)?;
        line_map_bytes.push(b'\n');
        files.push(RenderedFile {
            path: template.output_path.into(),
            bytes: rendered_bytes,
        });
        files.push(RenderedFile {
            path: format!("{}.map.json", template.output_path),
            bytes: line_map_bytes,
        });
    }
    Ok(files)
}

fn validate_behaviour_template(template: &BehaviourTemplate, feeds: &[Feed]) -> WebgenResult<()> {
    if template.source.contains("{%")
        || template.source.contains("{#")
        || template.source.contains("{{")
    {
        return Err(format!(
            "behaviour template {} may not contain Minijinja constructs",
            template.source_path
        )
        .into());
    }
    for boundary_import in template.imports {
        let feed = feeds
            .iter()
            .find(|feed| feed.module == boundary_import.module)
            .ok_or_else(|| format!("unknown boundary module {}", boundary_import.module))?;
        let available = available_import_names(feed);
        for name in boundary_import.names {
            let source_name = name.split_once(" as ").map_or(*name, |(source, _)| source);
            if !available.contains(source_name) {
                return Err(format!(
                    "{} cannot import unknown {} type {name}",
                    template.source_path, boundary_import.module
                )
                .into());
            }
        }
    }
    Ok(())
}

fn available_import_names(feed: &Feed) -> HashSet<String> {
    let mut names = HashSet::new();
    for description in &feed.descriptions {
        names.insert(description.name.into());
        names.insert(format!("{}Input", description.name));
        names.insert(format!("{}Output", description.name));
    }
    if feed.module == "ember-boundary" {
        for name in [
            "GameId",
            "ServerGameId",
            "GameHostAddressKey",
            "GameHostProtocolKey",
            "GameHostVersionKey",
            "GameHostCommitKey",
        ] {
            names.insert(name.into());
        }
    }
    names
}

fn validate_feeds(feeds: &[Feed]) -> WebgenResult<()> {
    for feed in feeds {
        let names = feed
            .descriptions
            .iter()
            .map(|description| description.name)
            .collect::<HashSet<_>>();
        for description in &feed.descriptions {
            visit_description(description, &mut |ty| {
                if let TypeRef::Named { name, .. } = ty
                    && !names.contains(name)
                {
                    return Err(format!(
                        "{} registration omits named boundary type {name}",
                        feed.module
                    )
                    .into());
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

fn declaration_context(description: &Description) -> DeclarationContext {
    let canonical = match description.direction {
        Direction::Input | Direction::Both => format!("{}Input", description.name),
        Direction::Output => format!("{}Output", description.name),
    };
    DeclarationContext {
        name: description.name.into(),
        input: shape_type(description, View::Input),
        output: shape_type(description, View::Output),
        canonical,
    }
}

fn shape_type(description: &Description, view: View) -> String {
    match description.shape {
        Shape::Object(fields) => object_type(fields, &[], view),
        Shape::Enum { tag, variants } => {
            let body = variants
                .iter()
                .map(|variant| variant_type(tag, variant, view))
                .collect::<Vec<_>>()
                .join("\n  | ");
            format!("\n  | {body}")
        }
    }
}

fn variant_type(tag: Option<&str>, variant: &ember_boundary::Variant, view: View) -> String {
    match (tag, variant.shape) {
        (None, VariantShape::Unit) => quoted(variant.name),
        (Some(tag), VariantShape::Unit) => object_type(&[], &[(tag, variant.name)], view),
        (Some(tag), VariantShape::Object(fields)) => {
            object_type(fields, &[(tag, variant.name)], view)
        }
        (Some(tag), VariantShape::Intersection(ty)) => {
            format!(
                "{} & {}",
                object_type(&[], &[(tag, variant.name)], view),
                type_ref(ty, view)
            )
        }
        _ => unreachable!("the derive rejects unsupported enum representations"),
    }
}

fn object_type(fields: &[Field], tags: &[(&str, &str)], view: View) -> String {
    let mut output = String::from("{");
    for &(name, value) in tags {
        let _ = write!(output, "\n  {}: {};", quoted(name), quoted(value));
    }
    for field in fields {
        match declared_wide(field.ty, field.name).expect("production feeds were validated") {
            Some(Wide::Exact) => output.push_str(
                "\n  /** Exact 64-bit integer identity; parse JSON without a JavaScript number intermediate. */",
            ),
            Some(Wide::Precise { bound }) => {
                let _ = write!(
                    output,
                    "\n  /** Precise 64-bit integer represented as number; bound: {bound}. */"
                );
            }
            None => {}
        }
        let optional = match view {
            View::Input => field.input_optional,
            View::Output => field.output_optional,
        };
        let marker = if optional { "?" } else { "" };
        let _ = write!(
            output,
            "\n  {}{marker}: {};",
            quoted(field.name),
            field_type(field, view)
        );
    }
    output.push_str("\n}");
    output
}

fn field_type(field: &Field, view: View) -> String {
    if matches!(view, View::Output)
        && field.output_optional
        && let TypeRef::Nullable(inner) = field.ty
    {
        return type_ref(*inner, view);
    }
    type_ref(field.ty, view)
}

fn server_game_ids(feeds: &[Feed], game_ids: &[String]) -> WebgenResult<Vec<String>> {
    let host_entry = feeds
        .iter()
        .find(|feed| feed.module == "ember-boundary")
        .and_then(|feed| {
            feed.descriptions
                .iter()
                .find(|description| description.name == "HostEntry")
        })
        .ok_or("ember-boundary registration omits HostEntry")?;
    let Shape::Object(fields) = host_entry.shape else {
        return Err("HostEntry boundary must be an object".into());
    };
    Ok(game_ids
        .iter()
        .filter(|game_id| {
            ["ws", "proto", "version", "commit"].iter().all(|suffix| {
                let field_name = if game_id.as_str() == "arena" {
                    (*suffix).to_owned()
                } else {
                    format!("{game_id}_{suffix}")
                };
                fields.iter().any(|field| field.name == field_name)
            })
        })
        .cloned()
        .collect())
}

fn type_ref(ty: TypeRef, view: View) -> String {
    match ty {
        TypeRef::Bool => "boolean".into(),
        TypeRef::String => "string".into(),
        TypeRef::Integer {
            bits: 64,
            wide: Some(Wide::Exact),
            ..
        } => "bigint".into(),
        TypeRef::Integer {
            bits: 64,
            wide: None,
            ..
        } => unreachable!("production feeds were validated"),
        TypeRef::Integer { .. } | TypeRef::Number { .. } => "number".into(),
        TypeRef::Nullable(inner) => format!("{} | null", type_ref(*inner, view)),
        TypeRef::Sequence(inner) => format!("Array<{}>", type_ref(*inner, view)),
        TypeRef::Array(inner, length) => {
            let items = vec![type_ref(*inner, view); length].join(", ");
            format!("[{items}]")
        }
        TypeRef::Tuple(items) => {
            let items = items
                .iter()
                .map(|item| type_ref(*item, view))
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{items}]")
        }
        TypeRef::Named { name, .. } => format!("{name}{}", view_suffix(view)),
    }
}

const fn view_suffix(view: View) -> &'static str {
    match view {
        View::Input => "Input",
        View::Output => "Output",
    }
}

fn union_contexts(feeds: &[Feed]) -> Vec<UnionContext> {
    feeds
        .iter()
        .flat_map(|feed| {
            feed.descriptions.iter().filter_map(|description| {
                let Shape::Enum { tag, variants } = description.shape else {
                    return None;
                };
                let prefix = identifier(feed.module);
                Some(UnionContext {
                    type_name: description.name.into(),
                    alias: format!("{prefix}{}", description.name),
                    module: feed.module.into(),
                    function_name: format!("check{prefix}{}", description.name),
                    discriminant: tag
                        .map_or_else(|| "value".into(), |tag| format!("value[{}]", quoted(tag))),
                    cases: variants
                        .iter()
                        .map(|variant| quoted(variant.name))
                        .collect(),
                })
            })
        })
        .collect()
}

fn identifier(value: &str) -> String {
    let mut output = String::new();
    for part in value.split(|character: char| !character.is_ascii_alphanumeric()) {
        let mut characters = part.chars();
        if let Some(first) = characters.next() {
            output.extend(first.to_uppercase());
            output.extend(characters);
        }
    }
    output
}

fn schema_files() -> WebgenResult<Vec<RenderedFile>> {
    let games = ember_boundary::json_schema::<GameCatalog>(View::Input);
    let server = ember_boundary::json_schema::<HostBook>(View::Input);
    let mut mirror = ember_boundary::json_schema::<Mirror>(View::Input);
    if let Value::Object(object) = &mut mirror {
        object.remove("$schema");
        object.remove("title");
    }
    let mirrors = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "MirrorList",
        "type": "array",
        "items": mirror
    });
    [("games", games), ("mirrors", mirrors), ("server", server)]
        .into_iter()
        .map(|(name, schema)| {
            let mut bytes = serde_json::to_vec_pretty(&schema)?;
            bytes.push(b'\n');
            Ok(RenderedFile {
                path: format!("schema/{name}.schema.json"),
                bytes,
            })
        })
        .collect()
}

fn integer_64_fields(feeds: &[Feed]) -> WebgenResult<Vec<Integer64Field>> {
    let mut fields = Vec::new();
    for feed in feeds {
        for description in &feed.descriptions {
            match description.shape {
                Shape::Object(object_fields) => {
                    collect_integer_fields(
                        &mut fields,
                        feed.module,
                        description.name,
                        None,
                        object_fields,
                    )?;
                }
                Shape::Enum { variants, .. } => {
                    for variant in variants {
                        if let VariantShape::Object(object_fields) = variant.shape {
                            collect_integer_fields(
                                &mut fields,
                                feed.module,
                                description.name,
                                Some(variant.name),
                                object_fields,
                            )?;
                        }
                    }
                }
            }
        }
    }
    fields.sort_by(|left, right| left.path.cmp(&right.path));
    fields.dedup_by(|left, right| left.path == right.path);
    Ok(fields)
}

fn collect_integer_fields(
    output: &mut Vec<Integer64Field>,
    module: &str,
    description: &str,
    variant: Option<&str>,
    fields: &[Field],
) -> WebgenResult<()> {
    for field in fields {
        let variant = variant.map_or_else(String::new, |name| format!(".{name}"));
        let path = format!("{module}.{description}{variant}.{}", field.name);
        if let Some(wide) = declared_wide(field.ty, &path)? {
            let (representation, bound) = match wide {
                Wide::Exact => (Integer64Representation::Exact, None),
                Wide::Precise { bound } => {
                    (Integer64Representation::Precise, Some(bound.to_owned()))
                }
            };
            output.push(Integer64Field {
                path,
                representation,
                bound,
            });
        }
    }
    Ok(())
}

fn declared_wide(ty: TypeRef, path: &str) -> WebgenResult<Option<Wide>> {
    match ty {
        TypeRef::Integer { bits: 64, wide, .. } => wide.map(Some).ok_or_else(|| {
            format!(
                "undeclared 64-bit integer representation for {path}; expected exact or precise"
            )
            .into()
        }),
        TypeRef::Nullable(inner) | TypeRef::Sequence(inner) | TypeRef::Array(inner, _) => {
            declared_wide(*inner, path)
        }
        TypeRef::Tuple(items) => {
            let mut declaration = None;
            for item in items {
                if let Some(current) = declared_wide(*item, path)? {
                    if declaration.is_some_and(|previous| previous != current) {
                        return Err(format!(
                            "mixed 64-bit integer representations within boundary field {path}"
                        )
                        .into());
                    }
                    declaration = Some(current);
                }
            }
            Ok(declaration)
        }
        _ => Ok(None),
    }
}

fn visit_description(
    description: &Description,
    visitor: &mut impl FnMut(TypeRef) -> WebgenResult<()>,
) -> WebgenResult<()> {
    match description.shape {
        Shape::Object(fields) => visit_fields(fields, visitor),
        Shape::Enum { variants, .. } => {
            for variant in variants {
                match variant.shape {
                    VariantShape::Unit => {}
                    VariantShape::Object(fields) => visit_fields(fields, visitor)?,
                    VariantShape::Intersection(ty) => visit_type(ty, visitor)?,
                }
            }
            Ok(())
        }
    }
}

fn visit_fields(
    fields: &[Field],
    visitor: &mut impl FnMut(TypeRef) -> WebgenResult<()>,
) -> WebgenResult<()> {
    for field in fields {
        visit_type(field.ty, visitor)?;
    }
    Ok(())
}

fn visit_type(
    ty: TypeRef,
    visitor: &mut impl FnMut(TypeRef) -> WebgenResult<()>,
) -> WebgenResult<()> {
    visitor(ty)?;
    match ty {
        TypeRef::Nullable(inner) | TypeRef::Sequence(inner) | TypeRef::Array(inner, _) => {
            visit_type(*inner, visitor)
        }
        TypeRef::Tuple(items) => {
            for item in items {
                visit_type(*item, visitor)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> WebgenResult<()> {
    fs::create_dir_all(path.parent().ok_or("generated file has no parent")?)?;
    fs::write(path, bytes)?;
    Ok(())
}

fn remove_dir(path: &Path) -> WebgenResult<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn remove_file(path: &Path) -> WebgenResult<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn quoted(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"invalid utf-8\"".into())
}

fn clean_rendered(rendered: &str) -> Vec<u8> {
    let mut output = String::new();
    for line in rendered.lines() {
        output.push_str(line.trim_end());
        output.push('\n');
    }
    output.into_bytes()
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNDECLARED_FIELDS: &[Field] = &[Field {
        name: "identity",
        ty: TypeRef::Integer {
            signed: false,
            bits: 64,
            wide: None,
        },
        input_optional: false,
        output_optional: false,
    }];
    const UNDECLARED_DESCRIPTION: Description = Description {
        name: "Undeclared",
        direction: Direction::Output,
        deny_unknown_fields: false,
        shape: Shape::Object(UNDECLARED_FIELDS),
    };
    const UNDECLARED_DESCRIPTIONS: &[&Description] = &[&UNDECLARED_DESCRIPTION];

    #[test]
    fn undeclared_wide_integer_is_a_named_generator_error() {
        let error = integer_64_fields(&[Feed {
            module: "fixture",
            descriptions: UNDECLARED_DESCRIPTIONS.to_vec(),
        }])
        .expect_err("missing declarations must fail");
        assert_eq!(
            error.to_string(),
            "undeclared 64-bit integer representation for fixture.Undeclared.identity; expected exact or precise"
        );
    }
}
