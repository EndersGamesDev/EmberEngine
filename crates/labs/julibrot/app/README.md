# Julibrot application

`ember-julibrot-app` connects the browser runtime to the viewer, renderer and worker. `src/lib.rs:75–210,478–562` exposes startup, refresh, capture and reporting.

The control page and programmatic driver share these entry points. Saved views use the row adapters in `src/saved.rs:25–66,103–126`.

Follow the [navigation inventory](../../../../docs/julibrot/navigation-calculations.md) for the camera boundary and the [precision ledger](../../../../docs/julibrot/precision-ledger.md) for what a completed picture establishes.

Its runtime boundaries, refresh order, page API, and evidence obligations are specified in [`../../../../docs/julibrot/app.md`](../../../../docs/julibrot/app.md), with the overall experiment in [`../../../../docs/julibrot-lab.md`](../../../../docs/julibrot-lab.md).
