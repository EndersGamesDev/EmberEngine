# Julibrot device responsibilities

The presenter uses `scene.rs:235–303` for a new scene, `redraw.rs:16–122` for retained records and `warp.rs:311–417` for placement and shading.

`poll.rs:11–166` observes completion. `readback.rs:156–327` handles requested captures.

`ledger.rs:9–33,273–398` connects visible landmarks to holds and the two sampling extents.

See [presentation](../../../../../../../docs/julibrot/present.md) for resource lifetimes and [the app](../../../../../../../docs/julibrot/app.md#one-refresh) for deadlines.
