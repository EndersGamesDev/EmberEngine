# Setup

This is the shortest repository-backed path from a fresh checkout to a native game, the local browser launcher, and a dedicated Linux host; [`CONTRIBUTING.md`](../CONTRIBUTING.md) explains the project rules and where to start contributing.

## Toolchain

The repository pins the minimal `nightly-2026-09-01` Rust toolchain in [`rust-toolchain.toml`](../rust-toolchain.toml), including `clippy`, `rustfmt`, and the `wasm32-unknown-unknown` target.

Browser builds also require `wasm-bindgen-cli`, and the deployment scripts require a working `python3`; these prerequisites come from [`CONTRIBUTING.md`](../CONTRIBUTING.md#prerequisites).

## Run one game natively

From the repository root, run Killshot:

```sh
cargo run -p arena --bin arena-app
```

That command is the native Arena command in [`CONTRIBUTING.md`](../CONTRIBUTING.md#run-it).

## Build and serve the browser launcher

The launcher and Julibrot lab use compiler-emitted scripts, so serve an assembled Pages tree. From the repository root:

```sh
npm ci
EMBER_PAGES_ARCHIVE=target/ember-pages-local.tar.gz bash deploy/deploy-pages.sh
mkdir -p target/ember-pages-local
tar -xzf target/ember-pages-local.tar.gz -C target/ember-pages-local
python3 -m http.server 8000 --directory target/ember-pages-local
```

The assembly builds every current bundle and emits the checked scripts; open `http://localhost:8000/` for the launcher or `http://localhost:8000/labs/julibrot/` for the lab. The earlier direct-source recipe in [`docs/julibrot/refactor-survey.md`](julibrot/refactor-survey.md) is a historical measurement, not the current serving path.

## Run a dedicated server

On an unprivileged Linux account with Git, the Rust toolchain, `python3`, `curl`, and `sha256sum`, clone the repository into `~/ember-host/src`, enter that checkout, and run:

```sh
bash deploy/bootstrap-host.sh
bash deploy/host.sh up
```

These commands and the checkout location are the first-time host walkthrough in [`docs/hosts.md`](hosts.md#8-running-a-host); the bootstrap installs the pinned tunnel binary, and `host.sh up` builds, starts, probes, and exposes the game servers.

Publishing defaults to `none`, so read the same host guide before setting `EMBER_PUBLISH` to the upstream address book or to a host-owned mirror.
