# Live Four Kings page

This directory holds the live v1 page for the 10-by-10 four-corner game, within-class card swaps and 15-second online turns.

Edit [main.ts.j2](main.ts.j2) for the [typed socket and HUD](../../../../docs/plans/typed-web-study.md#current-surfaces). The shell imports the emitted sibling `main.js` (`index.html:297`). [Assembly](../../../../deploy/deploy-pages.sh) places it beside this page and stamps both bootstrap and loader references (lines 338,476–486,985–1025). The emitted suite covers lobby listing, start and renderer failure paths (`main.test.mts.j2:299–302`).

Board behavior is governed by [`docs/kings-design.md`](../../../../docs/kings-design.md), and release compatibility and tags are governed by [`docs/versioning.md`](../../../../docs/versioning.md).
