# 开源对标进度

更新：2026-12-30；基线 v0.2.40，本轮交付 v0.2.41。

| 批次 | 参考项目 | 克隆 | 逐行对照 | P0 落地 | 验收 | 备注 |
|---|---|---|---|---|---|---|
| Batch 1 | QSDsan `fbf33d4` | ✅ `../aquapilot-refs/QSDsan`（NCSA） | ✅ ASM1 / ASM2d / ADM1 已逐行比对 | ✅ ASM1 双约定、ASM2d 竞争分母/线性沉淀/守恒计量、ADM1 Hill pH/Henry+Van't Hoff/隐式气液传质、分菌群衰减、全化学计量参数化 | ✅ v0.2.40 63 model tests + QSDsan oracle；workspace 320 tests | 详见 [`qsdsan.md`](qsdsan.md) |
| Batch 1 | EXPOsan `df66d18` | ✅ `../aquapilot-refs/EXPOsan`（NCSA） | ✅ BSM1 约定 + BSM2 全厂装配/控制/评价逐项对照 | ✅ v0.2.41：BSM2 全厂、默认 PI 控制、IQI/EQI/OCI、热需求/甲烷/限值判定 + ADM2ASM 电荷平衡 S_ALK | ✅ v0.2.41 新增 6 个评价 oracle 测试；BSM2 全厂 18 门控 | 笔记 [`bsm2.md`](bsm2.md) |
| Batch 1 | WaterTAP | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 1 | wwtmodels/BSM | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 1 | BSM2-Python `0.0.19` | ✅ 只读源码 `../aquapilot-refs/bsm2-python-0.0.19`（BSD-3-Clause） | ✅ `plantperformance.py`、`adm1_bsm2.py`、`bsm2_base.py` 已核对 | ✅ 评价指标、泵送/曝气/混合能耗、ADM2ASM 电荷平衡 | ✅ oracle 测试 + 全厂回归 | 不纳入产品运行时，只作对照/oracle |
| Batch 2 | diffsol / SUNDIALS / procr | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 3 | do-mpc / acados / IDAES / pyPESTO | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 4 | MLflow / DVC / Optuna / Evidently / MLRun | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 5 | Dagster / Prefect / Kestra 等 | 未开始 | 未开始 | 未开始 | 未开始 | |
| Batch 6 | FUXA / BaSyx / Ditto / DWSIM | 未开始 | 未开始 | 未开始 | 未开始 | |
