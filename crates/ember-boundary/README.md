# Ember boundary

This crate describes the data that crosses between Rust and scripts. Games, the loader and the [web generator](../ember-webgen/README.md) can share it without a dependency back up the stack. The derive is enabled by default. Models and JSON Schema are optional so the base dependency need not pull JSON rendering into wasm (`Cargo.toml:9–18`).

The [derive](../ember-boundary-derive/README.md) handles named structs, unit variants, internally tagged named variants, explicit direction, `rename_all`, defaults, optional fields, sequences, fixed arrays and supported tuples. League's tagged command payload uses an explicitly marked object intersection (`../league-core/src/proto.rs:285–317`). Unsupported Serde forms such as flattening, untagged enums, skips, individual renames and custom serializers would make inferred wire keys unreliable. The derive rejects them, unsupported generics and target-sized integers (`../ember-boundary-derive/src/lib.rs:67–219,275–315,408–541`).

Input schemas allow unknown keys unless `deny_unknown_fields` applies. Output schemas close the object and use the declared omission rules (`src/schema.rs:47–71`). See the [directional views](../../docs/plans/typed-web-study.md#data-and-abi) for the distinction between omission and null.

## Wide integers

Each 64-bit boundary field declares its script representation at the Rust definition. A bound on magnitude and a requirement to preserve identity solve different problems.

|Declaration|Script type|Reason|
|---|---|---|
|`boundary(wide = "exact")`|`bigint`|Two different identifiers, hashes or seeds must remain distinguishable even when a floating-point number would round them together.|
|`boundary(wide = "precise", bound = "...")`|`number`|The quantity stays within the stated safe integer bound, at most 2⁵³ − 1 in magnitude. Loader resource bytes are an example (`../ember-loader/src/event.rs:91–108`).|

Record a one-line reason at the field and the justification in the body of the commit introducing or changing the declaration. The derive checks the presence and form of the choice and requires a nonempty precision bound (`../ember-boundary-derive/src/lib.rs:322–399`). The generator also refuses missing metadata, renders the type and records the field, choice and optional bound in its manifest (`../ember-webgen/src/lib.rs:2320–2340,2393–2410,2498–2587`). Neither a description in a schema (`src/schema.rs:139–169`) nor a type annotation proves the producer respects the bound.

The metadata leaves the wire unchanged. An exact numeric JSON token outside the safe range has to reach integer conversion without passing through a JavaScript `number`. See [transport choices and affected readers](../../docs/plans/typed-web-study.md#wide-integers-and-json).
