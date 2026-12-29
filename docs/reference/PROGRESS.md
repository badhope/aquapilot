# 开源对标进度

更新：2026-12-30；基线：v0.2.38（`cdd6f59`），本批交付 v0.2.39。

| 批次 | 参考项目 | 克隆 | 逐行对照 | P0 落地 | 验收 | 备注 |
|---|---|---|---|---|---|---|
| Batch 1 | QSDsan `fbf33d4` | ✅ `../aquapilot-refs/QSDsan`（NCSA） | ✅ ASM1 / ASM2d / ADM1 已逐行比对 | ✅ ASM1 营养限制 + 双约定、ASM2d 竞争分母/线性沉淀/守恒计量、ADM1 Hill pH/Henry+Van't Hoff/隐式气液传质 | ✅ 61 model tests + QSDsan 1.5.5 oracle；workspace 318 tests 全绿 | 详见 [`qsdsan.md`](qsdsan.md) |
| Batch 1 | EXPOsan `df66d18` | ✅ `../aquapilot-refs/EXPOsan`（NCSA） | ◐ BSM1 README/`_asm1_bsm1.tsv` 已对照（2.86/4.57、去异养氨限制、12 g C/14 g N 碱度）；BSM2 全厂装配待逐行 | ◐ BSM1 约定已落到 `Asm1Params::bsm1_15c` | 待后续单独一轮 | LICENSE 已核对：University of Illinois/NCSA |
| Batch 1 | WaterTAP | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 1 | wwtmodels/BSM | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 1 | BSM2-Python | 未开始（本轮只读 PyPI 0.0.19 源码核对 ADM1/ASM1 方程，用作交叉参考，不纳入仓库） | 未开始 | 未开始 | 未开始 | |
| Batch 2 | diffsol / SUNDIALS / procr | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 3 | do-mpc / acados / IDAES / pyPESTO | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 4 | MLflow / DVC / Optuna / Evidently / MLRun | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 5 | Dagster / Prefect / Kestra 等 | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 6 | FUXA / BaSyx / Ditto / DWSIM | 未开始 | 未开始 | 未开始 | 未开始 | |
