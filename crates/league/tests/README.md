# League client integration tests

`bridge_fixtures.rs` writes page inputs through the League client's real data, state, placeholder, binding and lobby serializers. Its populated match state includes a champion, core and presentation feedback so the emitted UI smoke exercises the JSON guards the page relies on.

The fixture is produced by Rust because the command and HUD JSON string shapes do not yet have generated bridge types; a handwritten JSON sample would not detect a change in the writer.
