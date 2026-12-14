# Retained WebGL2 admissions

These records support admission of individual archived pages to their unchanged bundles' compiled WebGL2 path. Each admitted page links its public notice to the heading for its slot. The records cover one played path and transition, not exhaustive gameplay.

## Common evidence and limits

On 14 December 2026, Chromium 156 on desktop Linux with Intel graphics through ANGLE OpenGL ES 3.2 loaded a private staging assembly whose public source equivalent is `891b6ed4` (merged as `6d5c2c9a`), apart from commit citations in `CHANGELOG.md`. Pong v1/v2, Arena v0 and End Game v1–v5 were played on an earlier assembly with the same bootstrap and bundle bytes; only the End Game notice moved. All 46 slots assembled as candidates. A later unpublished assembly with every slot except Fire v1 admitted supplied the twelve second-map checks below, again with the same bootstrap and bundles. Pointer lock, fullscreen and sound used stand-ins. Keyboard and pointer events were sent to the canvas; League used real pointer clicks. WebGPU was offered during the play checks: the untouched Arena v22 page selected `backend=BrowserWebGpu`, while each cared page's bootstrap removed `navigator.gpu` before its game started. The page log reported `backend=Gl` for all slots that log it; Pong v1 has no backend log. At the same spawn and view, Arena v22's GL and untouched WebGPU pictures looked the same, including its pre-existing faint triangle shadow flaw.

Arena v3–v30 have no public server speaking their protocols. Their online play used servers built from their own release tags on a private loopback port with five to seven release test bots; v20 and v21 used v22's server, which shares protocol 17. This is release-server play evidence, not a public-online check.

The twelve later Trench City matches had no bots. Most of their frames were driven by the timer helper while the window was covered; the canvas pictures named in their records and the responsive inputs were observed, but this was not a native-frame timing check. Arena v25–v30 also offer Harbor, which was not played.

For all 46 slots, with WebGL2 denied and WebGPU offered, the bootstrap removed `navigator.gpu` before game evaluation and the page showed “WebGL2 is unavailable in this browser or session.” No game wasm request, game canvas, adapter request or script error followed. None has a frame. Each glue file contains one worker site, and the worker script extracted from each wasm is a timer scheduler that loads neither glue nor wasm. No worker was created in the automatic loads.

The 184 automatic loads covered each slot twice with WebGPU offered and twice absent. Each reached more than 20 WebGL2 draw calls; contexts requested were WebGL2 only, plus a 2D map in League. No adapter request, WebGPU context request, `navigator.gpu` read after bootstrap, script error or worker creation was recorded. A covered browser window suppressed native frames during some loads, so a helper invoked frame callbacks and timers; these loads establish startup, backend and drawing, while separate play checks used native frames except the twelve Trench City matches above. The first-draw figures below are observations, not performance measurements. Most large wasm files were downloaded again on repeat loads; only Pong v1, Fire v1, League v1 and Arena v3–v7 showed a repeat wasm transfer of zero. Arena v29 and v30's first loads with WebGPU absent used an origin that had already loaded the page once, but transferred their wasm in full. Earlier covered-window loads without the helper drew nothing and were discarded.

The staging tree contained 406 regular files whose names do not begin with `__`, excluding the check helpers. Its SHA-256 was `4e0502710132f3043fb3d46499f0456dd2cbefe1cd77eaba879e25a5432b6c10`, computed over one newline-ended line per file containing that file's SHA-256, two spaces and its relative path, ordered by path components. The inline bootstrap SHA-256 was `821a4628a04868dafe4ac6adbda372a9cc86cca8e56029353003ceba93125d3f`. The [preservation inventory](plans/download-progress.md#evidence-and-inventory) describes the retained publication and page care; each original page blob, cared unit blob and selected bundle digest below binds its slot to those bytes. The one unchanged bundle per slot is the care declaration's selected wasm, not any unused sibling.

## Arena v0

Local two-paddle arena; paddles moved and points were scored. A round restarted after a point. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 46892 / 19302 / 5155 / 4123. The per-slot refusal and realm results are described above.

Original page blob: `03b151a3b08bb4c3adbf61d4eef943db8738088c`. Selected glue `arena.js` SHA-256: `6f5df30453d5909bc477beaf0000240c16f25885926db8483a7eefd087d17e05`. Selected wasm `arena_bg.wasm` SHA-256: `ba5e71a490d496749c2a7ac09982b44caf102bd76ab8363bb8a883dd95f0e61d`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v3

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 2383 / 2789 / 2543 / 2255. The per-slot refusal and realm results are described above.

Original page blob: `945f89192b34e1da5bfc03fcb0c7686e4af11c8b`. Selected glue `pong.js` SHA-256: `0d19ae172bd8aab688587effe5d6157e5bb1aaa1584f46598b9b171eaa1f9cf7`. Selected wasm `pong_bg.wasm` SHA-256: `b4ab46b4a53ab6d21faedbe2b9dc21f51d8d6ca234c52f3e33641ab4e3cff865`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v4

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 3856 / 2387 / 2483 / 2199. The per-slot refusal and realm results are described above.

Original page blob: `3b5beda9876b91b7596be2cb0145cbfc913e5fa4`. Selected glue `pong.js` SHA-256: `b347c43c1fe20b4c01a938611ca14b01c88d1acbff986ccd96d09c942e625817`. Selected wasm `pong_bg.wasm` SHA-256: `8b4bdd904220f783df53b04a53ed8c47d7ee0648b72b85139ecefaace8d7141a`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v5

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 3315 / 2655 / 2398 / 2242. The per-slot refusal and realm results are described above.

Original page blob: `29fb1bfb53544ce2fff6fbf1e4f45803913e464e`. Selected glue `pong.js` SHA-256: `0f6522d15f75e0180a2a745f3c5d729413ff2e1ebd5cad21b600e46837c0ae15`. Selected wasm `pong_bg.wasm` SHA-256: `be4a5ca10c436659d0b1e1297416d858c9c8801b4b9a57391d2e79c390d35c10`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v6

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 3936 / 2384 / 2751 / 2213. The per-slot refusal and realm results are described above.

Original page blob: `efc80c05bf9eb4beeae349c67c707098234a5507`. Selected glue `pong.js` SHA-256: `6c2175ab5d71812960927576e0c90438f9732aaced66a082e42283f97840f922`. Selected wasm `pong_bg.wasm` SHA-256: `1069b0437f48ffdf58f72f6f10dda86c844df41794c6ea5b91b51abb711412e5`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v7

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 4528 / 2562 / 3080 / 2444. The per-slot refusal and realm results are described above.

Original page blob: `20680980a6825c3811da669b9c8718376ffa2236`. Selected glue `pong.js` SHA-256: `b7fe97c9e63ae00bdac1e0e9f822c0879abb509197454d880b98901fc190382f`. Selected wasm `pong_bg.wasm` SHA-256: `76d860dc6d258656cadd9ac7c95450f3c12e7843111c78fc0f37897cbe0f3819`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v8

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 12333 / 8653 / 4867 / 3881. The per-slot refusal and realm results are described above.

Original page blob: `20680980a6825c3811da669b9c8718376ffa2236`. Selected glue `pong.js` SHA-256: `49889c5c4ac40bb686304d637a769f7e9bb141b3b737efcb1a44246aa958d7ec`. Selected wasm `pong_bg.wasm` SHA-256: `339a5535e285885adb6621f73d52548da1037adb8382ea11da4804ce9787e591`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v9

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 10563 / 7482 / 10753 / 8601. The per-slot refusal and realm results are described above.

Original page blob: `20680980a6825c3811da669b9c8718376ffa2236`. Selected glue `pong.js` SHA-256: `1ea3b70ab17b2bae7221c084d218cf885a72afd692a88c9ced180885e4d81695`. Selected wasm `pong_bg.wasm` SHA-256: `b85da2f1f08b5e1545a2393b6d6fa03da66ab32d3ecd02785ef26b4691440b00`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v10

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 13096 / 18191 / 9997 / 4732. The per-slot refusal and realm results are described above.

Original page blob: `e7fce3bdab04049d19100f165df4aa0d7ec20927`. Selected glue `pong.js` SHA-256: `88792b40ba8062ca9d29cc8c643e2e18de60e3208f53983311e8a5690307ff16`. Selected wasm `pong_bg.wasm` SHA-256: `ac82954c183a2ac8d4e13f6b223e068a5725864cd068db7a5887cf95efa23728`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v11

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 10063 / 14320 / 5074 / 4493. The per-slot refusal and realm results are described above.

Original page blob: `8d06c5bed7d521c764e7f415fac1a6e1016572d0`. Selected glue `pong.js` SHA-256: `f83f68314cab4ea7014d31bff268f225aa92dadd6a395deec4bcfd5925b60d5f`. Selected wasm `pong_bg.wasm` SHA-256: `5a99b4aabe0a8f901ce59424210625e0b861bf1d7a3a2869f01cb5b4e7d60581`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v12

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 13329 / 13403 / 5837 / 5760. The per-slot refusal and realm results are described above.

Original page blob: `2e73fff8ac929aa39dca3972ceb46359208a45c1`. Selected glue `arena.js` SHA-256: `6cc37ad7fa9c25f74b7b2b7527e7767523b313d07e1f03a73cde1fa4841efea4`. Selected wasm `arena_bg.wasm` SHA-256: `d30179cee0dece7a279da8e8a9b4bff1776eb2e5e9d675e07fc45247832f42ed`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v13

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 15912 / 9261 / 12395 / 10305. The per-slot refusal and realm results are described above.

Original page blob: `016bc2ea3d334fffd12903f58165efaa25f5d86b`. Selected glue `arena.js` SHA-256: `f526ef2e1e792defc5770eba8fa85b38908094c19e278a8e700aaedd4cd8bc05`. Selected wasm `arena_bg.wasm` SHA-256: `4d3498f3a429ef0dd57ea792353e0e87fc4ffb1497da18142a29dcaa95514b8c`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v14

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 13378 / 9499 / 8661 / 22226. The per-slot refusal and realm results are described above.

Original page blob: `6c76148f411e2db6d6f214c1004eede500177427`. Selected glue `arena.js` SHA-256: `e240aa018e31b13e284b2387f364583d325c4fe5292eb87838f17782e5ad56a6`. Selected wasm `arena_bg.wasm` SHA-256: `e732db79da3d05d3a61931ac29284f2d7e06c69cdd9ef13faa1fd23f6f9e73f1`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v15

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 11869 / 11461 / 20257 / 25770. The per-slot refusal and realm results are described above.

Original page blob: `f8cc3851b32d7e5c6dea1f0836499b82ef30a958`. Selected glue `arena.js` SHA-256: `60c6710a786b913e66656b7c14b706b8f1be33c55be4767596c925847f6be40a`. Selected wasm `arena_bg.wasm` SHA-256: `915211a8a0d70fe25faffc41303e159ee86d2935d410ef4e742d68b51ac44e02`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v16

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 11419 / 19433 / 18968 / 23977. The per-slot refusal and realm results are described above.

Original page blob: `77a23302b0f12a341094771892b997c4d4229c15`. Selected glue `arena.js` SHA-256: `60c6710a786b913e66656b7c14b706b8f1be33c55be4767596c925847f6be40a`. Selected wasm `arena_bg.wasm` SHA-256: `22d5b95367dec50fb4837bd285485139d558473fbe7833613b9e417ec95507c8`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v17

Online free-for-all with bots; walking, turning, shooting, ammunition count and reload responded. After the player was fragged, the match showed a respawn at full health in a new position. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 12054 / 11835 / 14729 / 12134. The per-slot refusal and realm results are described above.

Original page blob: `b5728fdfa68ff570671470fb9dc1a958ae274ae2`. Selected glue `arena.js` SHA-256: `ce224e3d6905b5ee816be46b4add27540a51b866ab16ba8717723d2669226052`. Selected wasm `arena_bg.wasm` SHA-256: `26ca6ec8848d9dced2e8edf5b37a93a8471c5176eb230f633c9ca8c43ccb2d81`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v18

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 12085 / 21738 / 26656 / 32064. The per-slot refusal and realm results are described above.

Original page blob: `47b5dd73574b8590bb03aca7dfa9c1c9c06f9b4d`. Selected glue `arena.js` SHA-256: `6cb9f1deea212bd1d230849e013f49b12a1218db9856ad82b810fecbd04fdf69`. Selected wasm `arena_bg.wasm` SHA-256: `129d5ca1aa1e55dff6040de32f96524c2fe492146ea4dceeffa3dfb7c67df271`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v19

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 13011 / 14666 / 19278 / 14619. The per-slot refusal and realm results are described above.

Original page blob: `ca7755c820edb51427f73262f25bbf00fe771c6e`. Selected glue `arena.js` SHA-256: `9cd6348df21cccafab25b115548258a3d88c683dbc5958114df4184c45554ecc`. Selected wasm `arena_bg.wasm` SHA-256: `8acf8cca7fe6c789ad9dbcba320d56d205a2ade57b6c0f64e66ea322ba24442a`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v20

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 27031 / 23652 / 17411 / 10086. The per-slot refusal and realm results are described above.

Original page blob: `e78d53c952e7794d06882814f0811408f13610f2`. Selected glue `arena.js` SHA-256: `e31b49e2cac6f5b388572fe7832e2a5a7570f279da83dde50c76cbd557d33ee8`. Selected wasm `arena_bg.wasm` SHA-256: `54094b9dac2b0adf86a698a0b94bbdaa0f04ee2d899d1c02965a9abd5fc85d47`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v21

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 11969 / 23725 / 9227 / 20638. The per-slot refusal and realm results are described above.

Original page blob: `0cf680eabdc4da3070a862c5572977d4f051611a`. Selected glue `arena.js` SHA-256: `8b0e9559442ffc7b5e13116af709952815988a8a8e9efc4e873269a0f7996591`. Selected wasm `arena_bg.wasm` SHA-256: `4da22412bc27de7ea58c4686f423b0993722e1f6232eeb94432d3440642f48ad`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v22

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 16025 / 23752 / 17569 / 10699. The per-slot refusal and realm results are described above.

Original page blob: `f8560af841cb3b59742219da61924f5cfaeca608`. Selected glue `arena.js` SHA-256: `efb475796e5762486477f5a648e57b0de523d8da95b363066239b6f18a8a5ad5`. Selected wasm `arena_bg.wasm` SHA-256: `4380c9006440b0cb3e59882966efacd2fb8b454037115d0467ddbadea3c88f45`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v23

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 21999 / 17940 / 14621 / 16916. The per-slot refusal and realm results are described above.

Original page blob: `ae609e62881d09b762bdbb72a062aeae933b81c2`. Selected glue `arena.js` SHA-256: `8871eeb8c51223c55ae799b83e93498cc2b0f572277ae88c7580d0d65797b068`. Selected wasm `arena_bg.wasm` SHA-256: `540e73c5f57bb976ddbbbc72534439d151b60046fa31fa487d3228f2f7e1a4b4`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v24

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 12090 / 21292 / 28494 / 24897. The per-slot refusal and realm results are described above.

Original page blob: `4b00fbf2afdabdcc6e85cab3c87f94933877dd52`. Selected glue `arena.js` SHA-256: `77d1d463462877f65a8ceef47c6df9f56e48990864fb2f2fdbef74a68f481d42`. Selected wasm `arena_bg.wasm` SHA-256: `d39d8023a0576d1967ff5cbfef475f10c98e5ab9f1bc7fe2b00fe4bae715f117`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v25

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 40171 / 23230 / 22320 / 31059. The per-slot refusal and realm results are described above.

Original page blob: `7a82010b6000927290ebf4e002c301251473d7ad`. Selected glue `arena.js` SHA-256: `72e3087c3bc6ae8ada127e9fb7c468fcc221263dbac5f7ca58a3b1afdc215c58`. Selected wasm `arena_bg.wasm` SHA-256: `21e2d8025b171d0e022a10479a8130903c4ef907ab69b8bba7c5ae5e4b85405d`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v26

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 19304 / 27177 / 29089 / 14325. The per-slot refusal and realm results are described above.

Original page blob: `c87c4df6c39d1fe3b088eedecc6c00b44835968a`. Selected glue `arena.js` SHA-256: `54dc83c6ebe0db46c4dbcef25e464379db05d4f66e8734a434ddc2b778e2f847`. Selected wasm `arena_bg.wasm` SHA-256: `73f598b3ed56ec3e33c0e18c10a0d6d8e63176b21ec9c9128c60097ec1841efd`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v27

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 14889 / 13479 / 27998 / 37870. The per-slot refusal and realm results are described above.

Original page blob: `839efadb159bdd49d376544b3e991d30d4cec10d`. Selected glue `arena.js` SHA-256: `f2c013552d19847dc683b0895427f50d4e38a7d2ecc8e9a8c780c7a1b3d58232`. Selected wasm `arena_bg.wasm` SHA-256: `ef592c9298a96a3ccda8b8f32090ab1b5b925b85df94d649c629ea951a22e71c`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v28

Online free-for-all with bots on Freight Yard; walking, turning and shooting responded, and one kill was scored. A second match drew Trench City, where walking and turning responded. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 27753 / 18849 / 35351 / 34195. The per-slot refusal and realm results are described above.

Original page blob: `2f3c35cb6c3fd3d86f28dd8a680e028c919c94d4`. Selected glue `arena.js` SHA-256: `6f5df30453d5909bc477beaf0000240c16f25885926db8483a7eefd087d17e05`. Selected wasm `arena_bg.wasm` SHA-256: `ba5e71a490d496749c2a7ac09982b44caf102bd76ab8363bb8a883dd95f0e61d`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v29

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 24432 / 20606 / 22787 / 23980. The per-slot refusal and realm results are described above.

Original page blob: `d0a31b5589c92b77ca940b8b08ac22119e2c9402`. Selected glue `arena.js` SHA-256: `eaebe4890700e458f3446c120cbc71af129d8b4ef291e24b4d52a5531fb9885d`. Selected wasm `arena_bg.wasm` SHA-256: `0200c883d7f228221b91346740f7985527082abbdd3f6aa735f90823058a80ae`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Arena v30

Online free-for-all with bots on Freight Yard; walking, turning, shooting, ammunition count and reload responded. In a separate match after page load, Trench City drew pale stone walls, cobbles, containers and the town behind in this release's light. Walking, turning and shooting responded there, the ammunition count fell, and more than 2,000 draw calls followed the start without context loss. In the earlier Freight Yard match, the player was also fragged and respawned at full health in a new position. The page logged `backend=Gl` on Trench City.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 16975 / 29105 / 18984 / 18256. The per-slot refusal and realm results are described above.

Original page blob: `86467c31675bda12520a7deca5e9c3edf57b4ad6`. Selected glue `arena.js` SHA-256: `175623005e3fc21afa52a37929b68ff5233d3fcff2ed4217cf14a45bfc6cc7ce`. Selected wasm `arena_bg.wasm` SHA-256: `0b747e770f436a9aafdc6f751c1e6e43d321ca6825b01aeab79eeda31bdefd4e`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v1

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 13547 / 11012 / 4424 / 4920. The per-slot refusal and realm results are described above.

Original `main.js` blob: `8c5852488a071e66c2237def79f0fdb22801076c`. Original `index.html` blob: `f38daf953cb251601834443b43efe26c065ec071`. Selected glue `end_game.js` SHA-256: `10165f9477723ae283d10985fa8e120e05181e672ef046c864e924cf033d6be9`. Selected wasm `end_game_bg.wasm` SHA-256: `13154c91852458bee8318374e2ec6a62467233f18b7fadfd10ae9dab9f652532`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v2

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 24264 / 19455 / 10079 / 21195. The per-slot refusal and realm results are described above.

Original `main.js` blob: `8c5852488a071e66c2237def79f0fdb22801076c`. Original `index.html` blob: `25bc5c96f4e293930bf3245957c6c2914c913492`. Selected glue `end_game.js` SHA-256: `328c4646e584360adcd7fd8638441cd44127e39c2eb95cd058d51021690df103`. Selected wasm `end_game_bg.wasm` SHA-256: `98d1e3334d0113ebcc5078c67d8b5c0090a06366f245205fe30106c930e27d52`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v3

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 8738 / 5829 / 12649 / 9494. The per-slot refusal and realm results are described above.

Original `main.js` blob: `8c5852488a071e66c2237def79f0fdb22801076c`. Original `index.html` blob: `d5f6b9a1df28589fbb2adb10635c53a253cdacea`. Selected glue `end_game.js` SHA-256: `a9bd67b4a519335ccc64d69b225dda97350d997d656e9cd6af26b36e829e14ff`. Selected wasm `end_game_bg.wasm` SHA-256: `57a007576f44fbfec6b62ae677060382982393d8bdfd87a0f8456810fc19eb0d`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v4

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 10777 / 19292 / 7918 / 10339. The per-slot refusal and realm results are described above.

Original `main.js` blob: `e1f0dae2f1e465d13eae7e87ea9bc407fd4ad150`. Original `index.html` blob: `62db6d5c172bbf2028d3a1d6782163d7dbb746fc`. Selected glue `end_game.js` SHA-256: `17ddb8517c9d27fd89cb3dc03e3445d1be640b1f3d58fcc9af8f3774b57dedf2`. Selected wasm `end_game_bg.wasm` SHA-256: `445f6344c0d3b62cb23defc7d11b8cc1865055a453ec0e152c9f38aa64d3556e`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v5

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 18434 / 21584 / 18464 / 16904. The per-slot refusal and realm results are described above.

Original `main.js` blob: `899c571a44e54ebce49f81115380cd6f7e5022ff`. Original `index.html` blob: `a84a5fdce04c190ba9d099d048bcbdbf7ec9e2d9`. Selected glue `end_game.js` SHA-256: `f3f53c28b2f1da4b0fc331dfd1c6bd01b3be3409647c9606fb758c3383a6f4cd`. Selected wasm `end_game_bg.wasm` SHA-256: `b1b42ec11d95de9b7000c413999a6cacddf0136f4ada08bd421c856352ecacac`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v6

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 25138 / 22670 / 14868 / 16621. The per-slot refusal and realm results are described above.

Original `main.js` blob: `0b7c7158a505b3b3a66ef906da57cc8d93f9d19e`. Original `index.html` blob: `a86b375a1fdc33c21ad042886eda115ad098db21`. Selected glue `end_game.js` SHA-256: `3ffcf4540aecb658308f2a79e3ad8e765d09d79d58768801b13e0e195e198b98`. Selected wasm `end_game_bg.wasm` SHA-256: `d065f18b76e5fa897cebd4398cff625a8d913b3301a121f7c942f741c2c62a9a`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v7

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 16350 / 28236 / 12632 / 14290. The per-slot refusal and realm results are described above.

Original `main.js` blob: `0b7c7158a505b3b3a66ef906da57cc8d93f9d19e`. Original `index.html` blob: `1c1160c186d8e79a16103e9857f3b904d2dfed0b`. Selected glue `end_game.js` SHA-256: `608aedbb290220f08093a6d3a1baec78272d70cbbe3cf18c27ae56f4e15cd490`. Selected wasm `end_game_bg.wasm` SHA-256: `e47f68ca1ba8fa49ff75b242a862c94689e6644e53dce45e639551dfc04e1689`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v8

The whole chapter was played by keyboard; floorboard, key, cell door, greatsword and gate responded. The cell led to the dungeon gate and the end screen “The first chains fall”. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 21182 / 15653 / 13043 / 13150. The per-slot refusal and realm results are described above.

Original `main.js` blob: `8e292142343d767b3a43f67b8d36f903d66fd7df`. Original `index.html` blob: `0a7b7883127b7a26fabeda0eaf18ec1949d97272`. Selected glue `end_game.js` SHA-256: `b1687f9814a53202e446b9a4d0847fbd113b9327facf4e36d3c5d9648c2b94a4`. Selected wasm `end_game_bg.wasm` SHA-256: `ebc179d300b360f4f5531101dd5943c34d6f8d724c5fd1b4c82f7be7a4d5d3c5`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v9

The chapter and warden fight were played by keyboard; sword strikes killed the warden and broke the chain. The basement led to the castle's lower passage; death restarted play in the cell. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 23224 / 17563 / 17467 / 19816. The per-slot refusal and realm results are described above.

Original `main.js` blob: `64cf7794a2d9e7f5bfb31f63ec9f783ae206e6e2`. Original `index.html` blob: `c5201ff5bd908f20c6d3f0f862ce01fb9793b278`. Selected glue `end_game.js` SHA-256: `6e95c7e4a958964e1042c634d2a9b2d3d194772370e754658b8b5ffbc9d074c9`. Selected wasm `end_game_bg.wasm` SHA-256: `10d57f29562222ff4f53080e5d9b8616aacd99f8f46c6b166dad091982ad0e02`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v10

The chapter and warden fight were played by keyboard; sword strikes killed the warden and broke the chain. The basement led to the castle's lower passage. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 16712 / 19903 / 22628 / 14625. The per-slot refusal and realm results are described above.

Original `main.js` blob: `fb11ef21e97ff503d3fef919543d113684e978ba`. Original `index.html` blob: `9d1b9a77fa0b1494e84855a7f4b7fc7bb5ddd31d`. Selected glue `end_game.js` SHA-256: `6bb368044dcf19a8a5d0b8a795c38905bc075d9f353c7ba86110b4bd45adc964`. Selected wasm `end_game_bg.wasm` SHA-256: `48e2ad4e3ad6849b9bc9ecaa7017b3e0e454500f664017484a4a4a7f754d531d`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## End Game v11

The chapter and warden fight were played by keyboard; sword strikes killed the warden and broke the chain. The basement led to the castle's lower passage; death restarted play in the cell, and a sword soldier appeared in the castle. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 11497 / 26017 / 37035 / 19786. The per-slot refusal and realm results are described above.

Original `main.js` blob: `0538b7ede29b252a2a91e212f1dc703131ffc363`. Original `index.html` blob: `d07204c83624471107fa2f8b0990c585c89501c0`. Selected glue `end_game.js` SHA-256: `29dd179816be48d0876b5e0366462f8bdf69dbf46523b93534c36ce1ab3613bc`. Selected wasm `end_game_bg.wasm` SHA-256: `47c13412a84d77db8d5973cd76686750ab714aff8cb57c2e034044ba821bdc14`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## League v1

Offline practice 1v1 against a bot; champion draft and three runes responded. The draft scene changed to the lane, which rendered and accepted walking by real pointer clicks. The champion later died, counted down to respawn and returned to the fountain at full health. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 3219 / 895 / 2945 / 947. The per-slot refusal and realm results are described above.

Original page blob: `ab250cf75bde7bc9391ab71d30d22938e028e97d`. Selected glue `league.js` SHA-256: `f127801e11b0453ee2c1a2646ca25171e9b563228e9d6b9574f77a1bbd993ca1`. Selected wasm `league_bg.wasm` SHA-256: `efd3b625aa2d414d27182b2e5f14a005fc9711a8e1ecf7ec238ce9d3c1517f3b`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## League v2

Offline practice 1v1 against a bot; champion draft and three runes responded. The draft scene changed to the lane, which rendered and accepted walking by real pointer clicks. The champion later died, counted down to respawn and returned to the fountain at full health. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 3534 / 2197 / 6930 / 5128. The per-slot refusal and realm results are described above.

Original `ui.js` blob: `d241441d5ccaf33e9b2f5f0094164a2df9a8215b`. Original `index.html` blob: `a880b9c8fe96b707e7874e1223843818873fb732`. Selected glue `league.js` SHA-256: `809550ca5a853f5aab60da02ef79581a5f1044a7d812f590d7b2769e61cfee3f`. Selected wasm `league_bg.wasm` SHA-256: `deb7b3424a4d9fb2b4ab3e953573ec85eeaa36596cc6d5627171e8a0058b73c2`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## League v3

Offline practice 1v1 against a bot; champion draft and three runes responded. The draft scene changed to the lane, which rendered and accepted walking by real pointer clicks. The champion later died, counted down to respawn and returned to the fountain at full health. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 2465 / 2143 / 7902 / 8393. The per-slot refusal and realm results are described above.

Original `ui.js` blob: `e8c9882f8578a426691242ff8ce8e87a68caf015`. Original `index.html` blob: `dc3b4fa25d81edfc6dd2a6fd8e8be194b4171928`. Selected glue `league.js` SHA-256: `1eb4ab7f77ea0620b248a4bd40a793bb581571c03df2b513d158c7c71d72c053`. Selected wasm `league_bg.wasm` SHA-256: `a71887d82711fc96bf1151a4dcf50c441a51a1a05664d82639a809dfb1222700`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Pong v1

Local match against the computer; both paddles moved. A match was won and another started. This release's WebGL2 colours are lighter than its WebGPU picture because it predates colour correction `7e8c4914`; the WebGL2 picture is the intended one. The page does not log the selected backend; its WebGL2 draws and contexts were recorded.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 2670 / 94 / 2011 / 497. The per-slot refusal and realm results are described above.

Original page blob: `3d5e372c17daf5c04b59653d5f8848c96ad351e2`. Selected glue `pong.js` SHA-256: `eaf9ec3b4a864012cba78c7cc7948badb86431c2aad31bc3f3c64f46d26c155a`. Selected wasm `pong_bg.wasm` SHA-256: `396e679130aee906b929cc73a02af8940bcb4fc5df48930752f7115a84f9cf9e`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Pong v2

Local match; paddles moved and points were scored. A round restarted after a point. The page logged `backend=Gl`.

First WebGL2 draw after load start, in milliseconds (first/repeat with WebGPU offered, then first/repeat with it absent): 10562 / 13503 / 6163 / 4245. The per-slot refusal and realm results are described above.

Original page blob: `5ca491283e59127b8ae1ff297f8019048855e5eb`. Selected glue `pong.js` SHA-256: `f83f68314cab4ea7014d31bff268f225aa92dadd6a395deec4bcfd5925b60d5f`. Selected wasm `pong_bg.wasm` SHA-256: `5a99b4aabe0a8f901ce59424210625e0b861bf1d7a3a2869f01cb5b4e7d60581`. [Preservation inventory](plans/download-progress.md#evidence-and-inventory).

## Fire v1: disclosure retained

This page rendered on WebGL2 and logged `backend=Gl`, but play could not be established on either backend. The release's acceleration rule is `speed = min(speed, max_speed)` with speed initially zero, so no key moved a car; its log also counted a completed lap for each car every frame from the start. The untouched WebGPU page showed the same still picture under the same input. It therefore remains disclosed rather than admitted.
