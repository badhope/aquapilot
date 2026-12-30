# 开源对标进度

更新：2026-12-30；基线 v0.2.42，本轮交付 v0.2.43。

> 全部未完成条目、验收标准与后续版本队列见 [`../OPEN-SOURCE-BENCHMARK-PLAN.md`](../OPEN-SOURCE-BENCHMARK-PLAN.md) 第 6–8 节；后续按该队列自主推进。

| 批次 | 参考项目 | 克隆 | 逐行对照 | P0 落地 | 验收 | 备注 |
|---|---|---|---|---|---|---|
| Batch 1 | QSDsan `fbf33d4` | ✅ `../aquapilot-refs/QSDsan`（NCSA） | ✅ ASM1 / ASM2d / ADM1 已逐行比对 | ✅ ASM1 双约定、ASM2d 竞争分母/线性沉淀/守恒计量、ADM1 Hill pH/Henry+Van't Hoff/隐式气液传质、分菌群衰减、全化学计量参数化 | ✅ v0.2.40 63 model tests + QSDsan oracle；workspace 320 tests | 详见 [`qsdsan.md`](qsdsan.md) |
| Batch 1 | EXPOsan `df66d18` | ✅ `../aquapilot-refs/EXPOsan`（NCSA） | ✅ BSM1 约定 + BSM2 全厂装配/控制/评价逐项对照 | ✅ v0.2.41：BSM2 全厂、默认 PI 控制、IQI/EQI/OCI、热需求/甲烷/限值判定 + ADM2ASM 电荷平衡 S_ALK | ✅ v0.2.41 新增 6 个评价 oracle 测试；BSM2 全厂 18 门控 | 笔记 [`bsm2.md`](bsm2.md) |
| Batch 1 | WaterTAP `091dccd` | ✅ `../aquapilot-refs/WaterTAP`（BSD-3 风格，已核对） | ✅ BSM2 flowsheet + costing 单元 + WaterTAPCosting 参数逐项对照 | ✅ v0.2.42：`bsm2_tea` 落地 CSTR/初沉/二沉/浓缩/脱水/AD/OPEX/LCOW/SEC，6 个 TEA 报告行 | ✅ 4 个 TEA oracle 单测 + BSM2 18 门控全过 | 笔记 [`watertap.md`](watertap.md)；膜法/RO/ED 域外明确不采纳 |
| Batch 1 | wwtmodels/BSM `4695b14` | ✅ 仅 README + Release；`BSM2_R2019b.zip` 临时只读核对（不入仓） | ✅ `perf_plant_bsm2.m`、`perf_risk_bsm2.m` 已核对 | ✅ v0.2.43：官方 95 分位/流量加权/违规统计落地 `bsm2_stats`，60 d 闭环 series 自检接入报告；风险 fuzzy 规则列后续 | 待后续 | 笔记 [`wwtmodels-bsm.md`](wwtmodels-bsm.md)；无独立 LICENSE，发布包不入仓 |
| Batch 1 | BSM2-Python `0.0.19` | ✅ 只读源码 `../aquapilot-refs/bsm2-python-0.0.19`（BSD-3-Clause） | ✅ `plantperformance.py`、`adm1_bsm2.py`、`bsm2_base.py` 已核对 | ✅ 评价指标、泵送/曝气/混合能耗、ADM2ASM 电荷平衡 | ✅ oracle 测试 + 全厂回归 | 不纳入产品运行时，只作对照/oracle |
| Batch 2 | diffsol / SUNDIALS / procr | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 3 | do-mpc / acados / IDAES / pyPESTO | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 4 | MLflow / DVC / Optuna / Evidently / MLRun | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 5 | Dagster / Prefect / Kestra 等 | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 6 | FUXA / BaSyx / Ditto / DWSIM | 未开始 | 未开始 | 未开始 | 未开始 | |
