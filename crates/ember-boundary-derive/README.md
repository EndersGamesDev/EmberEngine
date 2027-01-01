# Ember boundary derive

This procedural macro supplies the static descriptions used by [ember-boundary](../ember-boundary/README.md). As a host-side macro it keeps the parser out of game and loader wasm (`Cargo.toml:9–16`, `src/lib.rs:15,53–109`).

The macro delegates Serde case conversion to `serde-rename-rule` and rejects unsupported container, field and variant representations (`src/lib.rs:112–219,233–318,408–428`). Its checks on integer annotations, including rejection of `wide` on fields without a 64-bit integer, implement the [per-field rule](../ember-boundary/README.md#wide-integers) (`src/lib.rs:322–399,495–524`).
