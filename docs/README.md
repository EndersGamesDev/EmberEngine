# Documentation

This directory holds ember's architecture, protocol, operations, asset, game-design and active planning documents; start with the repository [README](../README.md), then open only the document relevant to the work at hand.

Engine, game, deployment and review work depends on these documents as the durable explanation of constraints that would be too detailed for [`CLAUDE.md`](../CLAUDE.md).

Repository-wide working rules live in [`CLAUDE.md`](../CLAUDE.md), the GitHub collaboration policy lives in [`collaboration.md`](collaboration.md), branch integration and release promotion rules live in [`branching.md`](branching.md), pull-request bodies and landing steps live in [`pull-requests.md`](pull-requests.md), coordination rules live in [`worker-protocol.md`](worker-protocol.md), version and tag rules live in [`versioning.md`](versioning.md), commit rules live in [`commit-messages.md`](commit-messages.md), and folder documentation rules live in [`readmes.md`](readmes.md).

The [Julibrot lab guide](julibrot-lab.md) introduces the projection and its [document map](julibrot/README.md), while [`plans/`](plans/) holds active designs and the shared backlog rather than finished-work summaries.

The [repository shader policy](shaders.md) covers Rust inputs, validation, current clients and migration exceptions. [Julibrot's shader note](julibrot/shaders.md) describes the upstream implementation and its remaining ports.

The [typed web design](plans/typed-web-study.md) maps each browser, worker and Node surface to its generated inputs, coverage limits and remaining choices.

The [minimum device requirements](minimum-requirements.md) own the browser substrate invariant; the [WebGL2 conformance design](webgl2-design.md) describes the engine and diagnostic migration, checks and release boundaries.
