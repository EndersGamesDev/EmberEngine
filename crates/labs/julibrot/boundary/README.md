# Julibrot boundary data

`ember-julibrot-boundary` owns the saved-view records, timing level, and strict JSON wire descriptions shared by the browser application and the web declaration generator. It has no graphics or application dependency. The app retains the serializers, math adapters, and native parity tests that compare these descriptions with live output.

Boundary derive metadata is compiled on native hosts for declaration generation; the Serde records remain available to wasm.
