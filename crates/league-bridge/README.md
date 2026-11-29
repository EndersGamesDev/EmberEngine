# League bridge

Shared data accepted by the League browser client's JSON entry points. The client keeps its permissive parsing and normalized runtime state; this crate owns the input record used by the Rust boundary generator and wasm client.

Boundary metadata is compiled only for host targets. The record itself is available on wasm32.
