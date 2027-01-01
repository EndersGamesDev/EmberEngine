# Julibrot application contracts

The application depends on agreements between math, sampling and presentation. `final_conformance.rs:73–143,151–287,362–525` compares selected cases across those boundaries.

`page_contract.rs:5–18` takes the page and its TypeScript templates as inputs. Emitted scripts and a live browser are separate evidence.

See the [precision ledger](../../../../../docs/julibrot/precision-ledger.md) for the limits of the native comparisons.

The [app contract](../../../../../docs/julibrot/app.md) describes the runtime behavior the suites support.
