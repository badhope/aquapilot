# Screenshots & promotional assets

This repository tracks only a curated set of images:

- `v2-ui-v0.2.34-{desktop,mobile}-default-rules.png` — default (no-account) acceptance screenshots for the current release (v0.2.34, light console with render-quality FAB).
- `v2-ui-v0.2.34-render-dialog.png` — GPU adaptive render-quality dialog: GPU diagnostics, 5 presets and live resolution/FPS/Draw stats (software WebGL auto→low).
- `v2-ui-v0.2.34-render-custom.png` — custom mode via advanced `<details>` parameters (geometry detail changed to 1.25×; scene rebuilt with 73,194 hero vertices).
- `v2-ui-v0.2.34-render-high.png` — high preset: SSAO + FXAA, 2048 shadows, 1.5× pixel ratio (1833×717), 1.5× geometry.
- `v2-ui-v0.2.34-render-ultra.png` — ultra preset: GTAO + SMAA, 4096 shadows, 16× anisotropy, 2× pixel ratio (2444×956), 1.8× geometry.
- `v2-ui-v0.2.34-mobile-render-dialog.png` — mobile 390×844 render-quality dialog (353 px wide, no document overflow, internal scroll).
- `v2-ui-v0.2.34-desktop-graph.png` — AI-loop process knowledge graph (Cytoscape.js) with live process chain, controls, KPIs, eight AI stages and knowledge entries.
- `v2-ui-v0.2.34-desktop-guest.png` — guest read-only banner and read-only launch state.
- `v2-ui-v0.2.34-desktop-register.png` — account dialog register tab (username/email/password, no email code).
- `v2-ui-v0.2.34-mobile-account-dialog.png` — mobile signed-in account dialog (390×844, no overflow).
- `aquapilot-sparrow-v0.2.34-public.png` — public PC Place deployment (v0.2.34) render-quality dialog over gzip with software-renderer auto→low.
- `01-overview.jpg` … `11-scorecard.jpg` — curated promotional concept images.

Historical verification screenshots and a wider
promotional shortlist are archived outside Git in the local promotion asset
library for marketing and provenance lookups. Older release notes and UI
history still mention the archived filenames as records; those images are not
uploaded to the public repository.

New screenshots produced by acceptance scripts are ignored by the root
`.gitignore`; only explicitly curated current-release or promotional images
should be force-added.
