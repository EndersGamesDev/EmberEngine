# Plans

This directory holds active implementation designs, gate definitions, adoption surveys and the shared one-line backlog for work that has not yet landed.

Workers and reviewers depend on these pages to recover intended behavior and known gaps; shipped results belong in [`CHANGELOG.md`](../../CHANGELOG.md), not in a finished-work list here or in the root README.

Use [`backlog.md`](backlog.md) for concise follow-ups, keep deeper rationale in the relevant plan, and follow the coordination and verification rules in [`../worker-protocol.md`](../worker-protocol.md) and [`../../CLAUDE.md`](../../CLAUDE.md).

For shader work, start with the [migration backlog](backlog.md#shader-migration) and [engine follow-ups](backlog.md#engine-renderer). The [shader policy](../shaders.md) owns the source inventory, acceptance criteria and dependencies.

For Julibrot, the [presentation and drag design](julibrot-presentation-and-drag.md) connects the displayed picture and its captured pixels to the [base-plane gesture](../julibrot/navigation-calculations.md). Its [browser evidence](julibrot-presentation-and-drag.md#staged-browser-check) covers two builds in one configuration.

For Heap, Layer and the Killshot and League landings, the [publication design](publish-labs-landings.md) covers visitor routes, release scope and archive contents. Follow the [staged browser procedure](publish-labs-landings.md#staged-browser-acceptance) with private hosts.

For UltimateLegue, the [Court and base design](ultimate-league-objectives.md) separates Court respawns from team boons and checks the drawn fountain and core boundaries against the simulation. Its [staged browser checks](ultimate-league-objectives.md#staged-browser-acceptance) cover local practice and a private online duel.

For Killshot, the [objectives and lobby recovery design](killshot-objectives-and-lobby-recovery.md) puts match progress and results in the playing view, keeps Join on the selected server and gives players a way back after a refusal or disconnect. Its [staged browser checks](killshot-objectives-and-lobby-recovery.md#staged-browser-acceptance) use private servers.

For Fire Racer, the [first turn and starting grid design](fire-racer-better.md) tests steering in the chase view, offers a drift lesson if the mapping passes and lets friends assemble before the countdown.

For End Game, the [combat feedback design](end-game-combat-feedback.md) distinguishes a deflected cut from a wound and separates the Castellan's slam warning into preparation and the moment to dodge.

[What is this? Understanding and sharing the results](what-is-this-better.md) connects timings and partial results to the visitor’s choice to run again, download the report or send it. The design draws on the page, client and receiver code, with [staged browser checks](what-is-this-better.md#browser-acceptance-on-a-staged-build) still to run.

For Four Kings, the [board and online recovery design](kings-better.md) connects legal moves to marks on the grid and admission replies to the player's next choice. [Staged hotseat play](kings-better.md#what-goes-wrong) confirmed the board failures, and online recovery still needs a [two-browser check](kings-better.md#staged-browser-acceptance).

## Active studies

This table is the complete index of active studies; implementation plans and completed records remain organized by their existing filenames and changelog entries.

|Study|Decision surface|
|-----|----------------|
|[Pointer release](pointer-release.md)|The Escape fullscreen/release/menu ladder, browser limits, free-pointer control policy, and live-versus-archived rollout choices.|
|[Typed web stages](typed-web-study.md)|Which browser, worker and Node scripts consume Rust declarations, what catches drift and when moving behaviour into Rust could pay.|
|[Julibrot rendered tiles](../julibrot/tiled-reprojection.md)|When the 2D projection needs depth-bearing views, how they fill coverage and what the [covered relief evidence](julibrot-covered-relief.md) leaves to prove on the browser floor.|
|[Repository refactor](repository-refactor.md#the-layout-decision)|How to protect running hosts, make path readers tolerate both layouts, move one product at a time and decide whether to classify shared packages by name or by directory.|
|[One engine and one server API](engine-and-server-api.md)|Which frame, loading and connection behavior to share, how to test each game's switch, how far to include the labs and what service to offer retained clients.|
