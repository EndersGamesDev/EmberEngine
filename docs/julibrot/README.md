# Julibrot documentation

The [lab guide](../julibrot-lab.md) defines the 2D picture, completion question and evidence needed to answer it. The lab crates and browser viewer share these sources of engineering decisions.

| Question | Read |
|---|---|
| Which point does a gesture select and at what cost? | [Navigation calculations](navigation-calculations.md) and [shared camera](../camera.md) |
| What does a sample mean and how accurate is it? | [Math](math.md) and [precision ledger](precision-ledger.md) |
| How do references reach GPU work? | [Worker](worker.md) and [kernels](kernels.md) |
| Which picture reaches the surface? | [Presentation](present.md) and [app, controls and capture](app.md) |
| How were capture attribution and pointer placement checked? | [Reproductions and browser evidence](../plans/julibrot-presentation-and-drag.md) |
| How can another pose supply missing coverage? | [Rendered-tile study](tiled-reprojection.md) |
| How are GPU interfaces kept consistent? | [Repository shader policy](../shaders.md) and [Julibrot inventory and migration order](shaders.md#migration-order) |

Use the [backlog](../plans/backlog.md) for open work, the [device requirements](../minimum-requirements.md) for the floor and the [repository rules](../../CLAUDE.md) when changing a contract.
