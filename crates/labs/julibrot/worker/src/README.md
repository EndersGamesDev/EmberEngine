# Julibrot worker source

`lib.rs` exposes the app and producer interfaces. `wire.rs:7–63` defines message kinds and sizes, and `codec.rs:144–184` defines canonical centre storage.

Follow a submission through `endpoint.rs:283–428`, `credit.rs:130–225` and `compute.rs:115–199` to see why new edits can replace work while a slot still needs its return.

`owner.rs:647–798` publishes viewer state, `registry.rs:40–103` guards handles and `browser.rs:762–905` drives the producer.

For the ownership traces, failure cases and timing evidence see the [worker contract](../../../../../docs/julibrot/worker.md).
