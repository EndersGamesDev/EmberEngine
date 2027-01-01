# Julibrot frame loop

`browser/` implements the live viewer. `tests.rs` exercises the shared orchestration with controlled clocks and resources.

Compare the [browser lowering](browser/README.md) with the parent turn at `../loop.rs:574–581` and the trace fixture near `tests.rs:6089`.

Use `tests.rs:6191–6265` for same-turn reference acceptance and `tests.rs:8657–8728` for anchor placement. Native traces cannot measure browser delivery.

The [application contract](../../../../../../../docs/julibrot/app.md) explains the evidence these comparisons supply.
