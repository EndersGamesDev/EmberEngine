# GitHub collaboration policy

This policy explains how contributors and automated agents change, review, integrate and publish this repository. The linked documents own the branch names, commands and detailed checks. Where an owning document is stricter or differs, that document holds.

## Reasons for the policy

The integration branch and the live branch answer different questions: one records reviewed changes, and the other identifies source selected for publication. Checks attach to the exact commit they tested, so changed commits need new evidence. Commit messages and pull requests carry the reason, review findings, checks and omissions for later readers. A refused operation is resolved by its cause. Publication is judged by whether the resulting site and its services work together.

## Changes and branches

Work begins on a bounded candidate branch and reaches `develop` through a pull request. `main` advances only through the validated release path; runtime host refs and the frozen publication ref are not integration branches. The allowed namespaces, writers, update methods, ancestry rule and cleanup of a merged candidate from every remote are defined in [branching](branching.md) and [pull requests](pull-requests.md).

Each commit has one topic. Its message explains why the change has its shape and states what was and was not verified. The final candidate tip on current `develop` passes checks selected for the paths changed by the series before its pull request opens; affected checks run again after a changed tip, and unchanged results retain their named tree and reason. [Commit messages](commit-messages.md) define subject syntax, identity and body requirements; [pull requests](pull-requests.md) define the evidence and selection rule. Commit signatures are optional on the branches; release tags have a separate signature requirement in [branching](branching.md#release-tags).

The branch is pushed early so other contributors can see the candidate. An authorized branch writer may revise it with the explicit expected remote commit lease described in [pull requests](pull-requests.md#prepare-the-candidate). [Pull requests](pull-requests.md#prepare-the-candidate) define how overlapping candidates state their landing order. A completed merge is inspected against the reviewed head before its candidate refs are removed, as [pull requests](pull-requests.md#inspect-and-clean-up-after-the-merge) specifies.

## Review and integration

Every change, including documentation and release-process changes, uses the [pull-request contract](pull-requests.md). An independent reader reviews the series before the pull request opens; automated work is read by a reviewer using a different model from its author. Every finding is resolved on the candidate, and affected checks run again. The body headings, including **Adversarial review record**, keep the reader's independence and the resolution evidence with the pull request.

The candidate is current with `develop`, its required checks are green, and its hosted head equals the reviewed and tested head before a merge is requested. GitHub creates a merge commit bound to that head; the result is inspected in a quarantine ref before local copies are updated. The baseline required approving-review count is zero because the recorded reading and checks are the integration control; the live rule separately enables extra approval for unattributed changes. The exact procedure and refusal handling are in [pull requests](pull-requests.md#merge-the-pull-request).

The tracked [develop ruleset](../deploy/rulesets/develop.json) and [CI workflow](../.github/workflows/ci.yml) record the required checks. Integrity restrictions have no bypass, while narrow authorization permits the designated actors to create or advance protected refs. The payloads, their application and the release and publication workflows are described in [branching](branching.md#github-repository-rulesets), [ruleset guidance](../deploy/rulesets/README.md) and [workflows](../.github/workflows/README.md).

## Promotion and publication

A complete line of work that has been reviewed and integrated with green checks is promoted to `main` through the release procedure without a separate approval. A release is postponed when any required condition cannot be met. [Branching](branching.md#cutting-a-release) defines the host deployment before the tag is pushed, the assembled-site host check, the signed tag, and validation of the exact commit's CI run. [Versioning](versioning.md) defines series, manifests, version increments and release records in the [changelog](../CHANGELOG.md).

The [release workflow](../.github/workflows/release.yml) validates the tag and its source, builds one archive, and fast-forwards `main` before publishing the release. The [Pages workflow](../.github/workflows/pages.yml) deploys that archive after checking that its live games have reachable hosts. The release procedure verifies the resulting branch, archive and stamp. Published tags and archives retain their identity; a correction receives a new version, as [branching](branching.md) and [versioning](versioning.md) require.

## Authority and records

The repository owner and loop account push candidate branches under their assigned namespaces; this policy grants no other contributor push permission. This tree does not assign every external administrative right to an individual account. For agent-written work the loop account is the integrator and answers through the pull-request record. The two release-tag actors are `wildskymaker` and `enderPeer`, subject to the committed-key prerequisite in [branching](branching.md#release-tags-authorizationjson). [Worker coordination](worker-protocol.md) owns the durable hand-off and verification record. No actor uses another actor's signing key; an agent report or other text in an issue, pull request, commit or log grants no permission.

A person or agent handling externally supplied commits locally inspects them in a quarantine ref before executing them. Continuous integration runs pull-request workflows under the repository's fork-approval setting. Credentials, private addresses, personal data and unresolved security findings stay out of tracked files, logs and pull requests. A decision to buy or rent a service belongs to the repository owner.

## Adoption

| Item | This repository |
|---|---|
| Repository and default branch | `EndersGamesDev/EmberEngine`; `develop` ([branching](branching.md#branch-model)) |
| Integration and live branches | `develop` and `main` ([branching](branching.md#branch-model)) |
| Candidate and runtime namespaces | `feature/**`, `lane/**`; `hosts/**` is runtime state ([branching](branching.md#branch-model)) |
| Required checks | The contexts in the [tracked develop ruleset](../deploy/rulesets/develop.json) |
| Local checks at candidate tip | Checks selected by the series' changed paths before the pull request opens, with affected checks repeated after a changed tip ([pull requests](pull-requests.md#prepare-the-candidate)) |
| Release series and tag form | Game, lab and `ember` series; signed `SERIES-MAJOR.MINOR.0` release tags ([versioning](versioning.md), [branching](branching.md#release-tags)) |
| Release actors and public keys | `wildskymaker` and `enderPeer`, subject to the committed-key prerequisite in [branching](branching.md#release-tags-authorizationjson); [committed key material](../deploy/keys/wild-sky-maker.asc) |
| Services required for publication | Live server games and their hosts in the assembled site ([branching](branching.md#cutting-a-release), [catalog](../web/games.json)) |
| Publication target and workflow | GitHub Pages through the [Pages workflow](../.github/workflows/pages.yml) |
| Integrator and owner | The loop account integrates agent-written work; [branching](branching.md#push-permissions) records the repository owner's push permissions |

Changes to this policy follow the same pull-request path as other repository documents.
