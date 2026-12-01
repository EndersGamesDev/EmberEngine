# Live Killshot page

This directory holds the live v31 page and settings source for the Breach-12 shotgun release, including its shell-by-shell reload, slot-eight pickups and custom starting loadout.

`settings.ts.j2` owns the browser Escape ladder, menu and pointer-lock request. The engine observes a page-owned confirmed lock for mouse input; the page requests lock from a primary game click or a fullscreen button during play. A fullscreen entry asks for capture first in the same activation, then fullscreen. The entry press and a second primary press begun within 500 ms are consumed through release so a double-click cannot fire on the newly locked canvas; a later press can fire. If capture fails, a game click retries. An unanswered fullscreen request remains pending until Escape or a late grant; a refusal returns to the menu and frees the mouse. Before play, fullscreen leaves setup open. `main.ts.j2` reports when the game screen is shown, before the connection has necessarily joined a match. The visible stage prompt explains the free-mouse base state and browser-owned fullscreen limit.

[`web/games.json`](../../../games.json) sends launcher traffic here, and [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh) combines these sources with only the generated Arena wasm bundle.

Protocol, on-ice page-care and `arena-31.1.0`-style tag rules live in [`docs/versioning.md`](../../../../docs/versioning.md); shipped changes are recorded in [`CHANGELOG.md`](../../../../CHANGELOG.md).
