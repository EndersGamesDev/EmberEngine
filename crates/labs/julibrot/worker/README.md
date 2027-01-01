# Julibrot reference worker

`ember-julibrot-worker` provides the app with a reference-orbit producer and two transports. The browser uses a dedicated worker with four transferable buffers (`src/browser_owner.rs:70–124`, `src/endpoint.rs:792–811`).

Viewer snapshots carry the selected view and resource handles. Both drains publish the staged pair (`src/owner.rs:627–647,754–798`).

Use the transport traces in `src/channel.rs:1251–1481` for the expected ownership differences between same-thread and browser operation.

Pool ownership, ABI fields, precision requests, credit shaping, HOT and MAIN publication, and shutdown are specified in [`../../../../docs/julibrot/worker.md`](../../../../docs/julibrot/worker.md).
