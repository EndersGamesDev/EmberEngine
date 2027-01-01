# Julibrot application source

`lib.rs:75–210,478–1009` exposes the app to callers. The page depends on the snapshot in `facts.rs:307–493` and on `runtime.rs:80–202` for GL selection.

`state.rs:1024–1158` applies saved views through the camera. `saved.rs:178–232` interpolates rows. `measurement.rs:106–191` defines timing helpers.

`frame.rs:7–8` connects browser orchestration to refinement and scene policy. Start at `frame/loop.rs:574–581` for event order.

The module ownership and callable page surface are recorded in [`../../../../../docs/julibrot/app.md`](../../../../../docs/julibrot/app.md); numeric or GPU policy stays in the corresponding sibling crate documentation.
