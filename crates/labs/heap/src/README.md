# GPU heap source

`lib.rs` re-exports the heap's public contract: generation-checked descriptors and handles, buddy allocation, paged `DataSpan` planning, dialect registration, immutable executor resources, completion polling, surface ownership, and lattice records.

`heap.rs` and `span.rs` own allocation and logical paging; `dialect.rs` validates author kernels; `executor.rs` lowers dispatches to fragment passes; `completion.rs` bounds fence observation; and `selection.rs` protects replacement generations.

`lattice.rs`, `mode_c.rs`, and `kernels.rs` define the equal-work comparison, while `lattice_gpu.rs`, `wasm.rs`, browser error handling, and the spike/page-contract code connect that core to browser evidence. The [shader inventory](../../../../docs/shaders.md#closed-migration-debt) covers embedded fetch and draw files, including those used by `heap_shader`, `mode_a_shader` and `mode_c_shader`. It also covers the stages that `assemble` in `dialect.rs` builds around kernel bodies.

Unit and conformance tests pin allocator reuse, handle generations, span planning, forbidden shader constructs, dispatch layout, output transfers, lattice invariants, page-visible facts, and completion bounds under [`../../../../docs/gpu-heap-lattice.md`](../../../../docs/gpu-heap-lattice.md).
