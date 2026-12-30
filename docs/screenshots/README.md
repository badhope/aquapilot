- `v2-ui-v0.2.52-all-tabs-desktop.png` — v0.2.52 all 9 main tabs desktop 1600×1000 contact sheet (run, results, topology, studies, AI, estimation, benchmark, industrial, ML), 0 console error.
- `v2-ui-v0.2.52-all-tabs-mobile.png` — all 9 tabs mobile 390×844 contact sheet, no horizontal overflow, 0 console error.
- `v2-ui-v0.2.52-ai.png` — AI 闭环 desktop full screenshot.
- `v2-ui-v0.2.52-mobile-bench-clean.png` — mobile benchmark hero after hiding overlapping 3D labels (only selected pillar label shows).
- `v2-ui-v0.2.52-mobile-est-clean.png` — mobile estimation hero after hiding overlapping sensor labels (only anomalous/selected shows); tab highlight now switches instantly.
- `v2-ui-v0.2.51-cal-uncertainty.png` — v0.2.51 自动标定页新增「计算不确定性：profile 置信区间 + MCMC 收敛诊断」开关，桌面 1600×1000，0 console error。
- `v2-ui-v0.2.51-cal-mobile.png` — 移动端 390×844 标定页截图，无横向溢出。
- `v2-ui-v0.2.50-bench.png` — v0.2.50 version/benchmark regression after AdaptiveRk45 solver option (6 reports 4/6 通过, 2/6 部分, 0 console error).
- `v2-ui-v0.2.50-bench-mobile.png` — mobile 390×844 regression (no overflow, 0 console error).
- `v2-ui-v0.2.49-bench.png` — v0.2.49 version/benchmark regression after solver spike (6 reports intact, 4/6 通过, 2/6 部分, 3D labels correct).
- `v2-ui-v0.2.49-bench-mobile.png` — mobile 390×844 benchmark regression (no overflow, 0 console error).
- `v2-ui-v0.2.48-bench-six-pillars.png` — v0.2.48 benchmark hero 3D scene now renders all 6 reports (BSM1 official/legacy, BSM2 full/waterline/units, ElectroNP) with dynamic 3D·VERIFY 4/6 and readout 通过 4 / 部分 2 / 未过 0.
- `v2-ui-v0.2.48-bench-mobile.png` — mobile 390×844 benchmark regression (no overflow, 0 console error).
- `v2-ui-v0.2.47-electro-np.png` — v0.2.47 ElectroNP benchmark report expanded: 2 gated WaterTAP test rows (treated flow / PO4) + P recovery/MgCl2/electricity/capital/OPEX/annualized rows; partial-scope badge because full BSM2P ADM1p coupling remains.
- `v2-ui-v0.2.47-bsm2-mobile.png` — mobile 390×844 benchmark view (no overflow, console 0 error).
- `v2-ui-v0.2.46-bsm2-tea-detail.png` — v0.2.46 BSM2 report expanded with per-unit TEA rows (`tea.capex.*` 6 units, `tea.opex.electricity/maintenance`, `tea.capital_recovery_factor`); console 0 error.
- `v2-ui-v0.2.46-bsm2-mobile.png` — mobile 390×844 benchmark view (no overflow, console 0 error).
- `v2-ui-v0.2.45-bsm2.png` — v0.2.45 benchmark overview (version visible, BSM2 report + dynamic influent CLI release; console 0 error).
- `v2-ui-v0.2.45-bsm2-mobile.png` — mobile 390×844 benchmark view (no overflow, console 0 error).
- `v2-ui-v0.2.44-bsm2-risk.png` — v0.2.44 BSM2 report expanded with LEQUIA settling-risk rows: N-deficiency, low-DO, low-F/M bulking, low-F/M/high-RBOM foaming, rising, overall risk mean/severe percent/max severe days.
- `v2-ui-v0.2.44-bsm2-mobile.png` — mobile 390×844 benchmark view (no overflow, console 0 error).
- `v2-ui-v0.2.43-bsm2-dynamic.png` — v0.2.43 BSM2 report expanded with official-style `dynamic.*` rows: SNH/TN/TSS/COD/BOD5 p95, total-N violation days/percent/occasions, flow-weighted mean flow.
- `v2-ui-v0.2.43-bsm2-mobile.png` — mobile 390×844 benchmark view (no overflow, console 0 error).
- `v2-ui-v0.2.42-bsm2-tea.png` — v0.2.42 BSM2 report expanded with WaterTAP-correlated TEA rows: capital $19,645,392, OPEX $692,215/yr, annualized $2,656,754/yr, LCOW $0.392/m3, SEC $0.217 kWh/m3; console 0 error.
- `v2-ui-v0.2.42-bsm2-mobile.png` — mobile 390×844 benchmark view after TEA rows added (no horizontal overflow, console 0 error).
- `v2-ui-v0.2.41-bsm2-benchmark.png` — v0.2.41 benchmark tab: BSM2 full-plant expanded card (18/18 gated rows, 3D benchmark bars, corrected BSM2 scope copy).
- `v2-ui-v0.2.41-bsm2-evaluation.png` — BSM2 evaluation rows in the live report: `evaluation.iqi` (gated vs bsm2-python oracle), `evaluation.eqi`, `evaluation.oci`, TSS production, heat demand, methane production, energy rows.
- `v2-ui-v0.2.41-bsm2-mobile.png` — mobile 390×844 benchmark view after compacting the floating graphics FAB (no horizontal overflow; desktop/mobile console errors = 0).
# Screenshots & promotional assets

This repository tracks only a curated set of images:

- `v2-ui-v0.2.38-data.png` — v0.2.38 ML lab overview with 训练设备状态条 showing CPU fallback warning「GPU 不可用 · MLP 已自动降级为 CPU 训练」.
- `v2-ui-v0.2.38-gpu-fallback.png` — CUDA-requested MLP run degraded to CPU: device selector, warning toast, `CPU 降级` badge and detail warning「请求 cuda → 实际 CPU · 已降级 CPU」.
- `v2-ui-v0.2.38-mobile-train.png` — mobile 390×844 ML train view with device policy selector (no horizontal overflow).
- `aquapilot-sparrow-v0.2.38-public.png` — public PC Place deployment (v0.2.38) guest view showing the GPU-unavailable / CPU-fallback device bar.
- `v2-ui-v0.2.37-data-split.png` — v0.2.37 ML lab: datasets & split (quality stats, preview, feature checks, 630/135/135 split preview).
- `v2-ui-v0.2.37-train-mlp.png` — MLP champion training detail (metrics cards, loss curve, predicted vs actual, permutation importance, test rows).
- `v2-ui-v0.2.37-registry.png` — model registry (champion cards, candidates, prediction panel).
- `v2-ui-v0.2.37-flow-run.png` — visual DAG workflow editor (7-node gated MLP template) with per-node run results.
- `v2-ui-v0.2.37-mobile-train.png` — mobile 390×844 ML train view (no horizontal overflow).
- `aquapilot-sparrow-v0.2.37-public.png` — public PC Place deployment (v0.2.37) guest view of ML lab.
- `v2-ui-v0.2.35-{desktop,mobile}-default-rules.png` — default (no-account) acceptance screenshots for the v0.2.35 release (light console with physics tracers and render-quality/FX FAB).
- `v2-ui-v0.2.35-{desktop,mobile}-default-rules.png` — default (no-account) acceptance screenshots for the v0.2.35 release (light console with physics tracers and render-quality/FX FAB).
- `v2-ui-v0.2.35-physics-low.png` — low/auto hero: 12 cannon-es tracer buoys settled in the 5 reactors + clarifier (lightweight physics, cinematic FX off).
- `v2-ui-v0.2.35-physics-dialog.png` — `#render-dialog` with the new 「物理引擎与高级效果」 panel: `cannon-es 0.20.0`, live `hero · 刚体 12/12 · 池 6`, FX status, drop/impulse/reset buttons and cinematic checkbox.
- `v2-ui-v0.2.35-physics-impulse.png` — after「脉冲扰动」: buoyant bodies kicked, splash rings/droplets, camera kick and water surge (dialog closed).
- `v2-ui-v0.2.35-fx-high.png` — high preset: SSAO + FXAA + cinematic grade/vignette/grain + enhanced Fresnel water + 3 volumetric beams + 18 buoyancy tracers.
- `v2-ui-v0.2.35-fx-ultra.png` — ultra preset: GTAO + SMAA + 4096 shadows + 1.8× geometry + full cinematic FX + 24 tracers.
- `v2-ui-v0.2.35-physics-topology.png` — topology scene with its own cannon-es world (24 bodies / 6 pools under ultra).
- `v2-ui-v0.2.35-mobile-physics-dialog.png` — mobile 390×844 physics/FX panel (353 px wide, no document overflow, internal scroll).
- `v2-ui-v0.2.35-desktop-graph.png` — AI-loop process knowledge graph (Cytoscape.js) with live process chain, controls, KPIs, eight AI stages and knowledge entries.
- `v2-ui-v0.2.35-desktop-guest.png` — guest read-only banner and read-only launch state.
- `v2-ui-v0.2.35-desktop-register.png` — account dialog register tab (username/email/password, no email code).
- `v2-ui-v0.2.35-mobile-account-dialog.png` — mobile signed-in account dialog (390×844, no overflow).
- `aquapilot-sparrow-v0.2.35-public.png` — public PC Place deployment (v0.2.35) physics/FX panel with `cannon-es 0.20.0` over gzip (software WebGL auto→low).
- `01-overview.jpg` … `11-scorecard.jpg` — curated promotional concept images.

Historical verification screenshots and a wider
promotional shortlist are archived outside Git in the local promotion asset
library for marketing and provenance lookups. Older release notes and UI
history still mention the archived filenames as records; those images are not
uploaded to the public repository.

New screenshots produced by acceptance scripts are ignored by the root
`.gitignore`; only explicitly curated current-release or promotional images
should be force-added.
