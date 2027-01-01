# Arena v22 verification

This directory served Arena v22's environment and weather release with a headless-browser smoke harness for the real web client, WebGL2 renderer, and private loopback Arena server.

`browser-environment-smoke.cts.j2` loads both shipping shooter maps without keyboard or pointer input and records isolated captures and results under `target/environment-captures`; it complements the engine GPU gate by pinning browser-visible sky, sunlight, cloud, wetness, particle, and map behavior.

Follow the [typed tool recipe](../README.md#running-the-typed-tools) to compile the tool and its browser callbacks. Use prebuilt staging to preserve bundles under the checkout's `web` directory (`browser-environment-smoke.cts.j2:43`). Invoke `node target/web-generated/node-js/tools/v22/browser-environment-smoke.cjs` with the same environment and arguments as the former tracked script.

The renderer contract, known limits, output location, and exact companion verification command live in `docs/environment-weather.md`.
