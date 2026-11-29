# League bridge source

`lib.rs` owns the JSON input record passed to the League browser client's `start_online` entry point. Its optional fields describe the keys that may be omitted. The client remains responsible for accepting loose JSON values and normalizing them before it starts a game.
