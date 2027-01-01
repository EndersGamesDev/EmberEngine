# Generator source

The library collects the [registered feeds](lib.rs) (lines 2056–2107), renders the [compiler inputs](../templates/) and schemas, and writes the source-specific and fixed trees (`lib.rs:1790–1953`). The binary selects generation or diagnostic mapping and resolves the source identity (`main.rs:10–63`). See the [generator guide](../README.md) for the template rules.
