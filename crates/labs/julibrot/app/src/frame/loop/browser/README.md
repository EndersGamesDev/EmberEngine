# Browser frame-loop lowering

The browser uses `submit.rs:4–113,344–489` to prepare a level and request a scene. `reference.rs:56–242,458–618` installs or renews reference leases.

`backdrop.rs:4–114` prepares the coverage grid using the alternating policy at `../../loop.rs:155–185`.

`facts.rs:254–260` supplies map uncertainty to the viewer snapshot. Consult the [precision ledger](../../../../../../../../docs/julibrot/precision-ledger.md) before interpreting it.

Browser ordering, ownership, and refusal recovery are specified in [`../../../../../../../../docs/julibrot/app.md`](../../../../../../../../docs/julibrot/app.md), with worker transfer rules in [`../../../../../../../../docs/julibrot/worker.md`](../../../../../../../../docs/julibrot/worker.md).
