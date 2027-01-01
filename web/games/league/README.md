# UltimateLegue world and versions

This directory contains the public Crystalforge story landing page, its media and the versioned UltimateLegue game pages.

The launcher links the landing page and selects versions through the catalog (`web/hub.ts.j2:232–234,312–327`). Edit `landing.ts.j2` for the story and media (lines 24–56,292–302). [Full assembly](../../../deploy/deploy-pages.sh) copies the live version's assets and UI (lines 328–350,473–486). The separate [landing tool](../../../tools/league/publish-landing.cts.j2) checks the emitted `landing.js` against its compiler input and prepares a limited file set. It refuses direct push (lines 139–161).

The launch-story contract lives in [`docs/plans/league-launch-story.md`](../../../docs/plans/league-launch-story.md), and release, on-ice page-care and tag rules live in [`docs/versioning.md`](../../../docs/versioning.md).
