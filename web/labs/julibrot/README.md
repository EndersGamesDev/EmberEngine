# Live Julibrot lab

This directory contains the lab, controls-free driver and frozen whole-grid reference data. `index.html:138` and `drive.html:16` load external modules. The unlinked `whole-grid-oracle.html:16–23` still has inline behaviour. The [surface table](../../../docs/plans/typed-web-study.md#current-surfaces) separates that page from the three DOM templates and worker.

The launcher links this lab through [the catalog](../../games.json). [Assembly](../../../deploy/deploy-pages.sh) copies the lab, including the oracle and fixtures, adds the four emitted modules and Julibrot wasm package, then stamps the top-level HTML and JavaScript (lines 328–353,421–495,939–953).

Start with [`docs/julibrot-lab.md`](../../../docs/julibrot-lab.md), then use [`docs/julibrot/`](../../../docs/julibrot/) for component contracts and [`docs/minimum-requirements.md`](../../../docs/minimum-requirements.md) for the WebGL2 floor.
