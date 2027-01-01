# Live Fire Racer page

This directory holds the v2 garage and race shell, styles and checked source. `race.ts.j2` drives host discovery, lobbies and the HUD. `garage.ts.j2` holds the vehicle roster and audio. Edit the templates that [assembly](../../../../deploy/deploy-pages.sh) publishes as `race.js` and `garage.js` alongside the Fire bundle (lines 328–350,476–518).

The [protocol types](../../../../docs/plans/typed-web-study.md#current-surfaces) leave runtime values to the page. Race checks imported exports, lobby rows and HUD snapshots, tolerates a missing loading element and treats a missing per-host list as empty. A saved launch record retains unknown field values. Converting a truthy saved host to a string can produce an empty name and trigger the chip's unnamed-host fallback (`race.ts.j2:40–102,115–117,268–275,464–485,530–534`, `web/hosts.ts.j2:599–610`). The audio toggle checks for a master gain node because creation can fail after context assignment (`garage.ts.j2:50,109–145`).

Release, protocol and series-prefixed three-grade tag rules live in [`docs/versioning.md`](../../../../docs/versioning.md), with shipped changes recorded in [`CHANGELOG.md`](../../../../CHANGELOG.md).
