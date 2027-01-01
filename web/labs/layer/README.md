# Fragment-compute lattice lab

This directory contains the standalone WebGL2 page that keeps a fixed prism and edge topology GPU-resident, expands a mixed-radix five-dimensional lattice in generated fragments and projects it into the displayed scene.

GPU-architecture reviewers depend on the page as a visible experiment for layer-generated work and compact per-frame uploads. The [typed web design](../../../docs/plans/typed-web-study.md#current-surfaces) describes the generated reports and checked templates. [Assembly](../../../deploy/deploy-pages.sh) needs the lab's declarations but omits its modules and bundle from the site (lines 230–253,328–353,465–518).

The related design argument lives in [`docs/gpu-heap-lattice.md`](../../../docs/gpu-heap-lattice.md), with the supported device floor in [`docs/minimum-requirements.md`](../../../docs/minimum-requirements.md).
