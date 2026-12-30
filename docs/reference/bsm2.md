# EXPOsan / bsm2-python 对照笔记（Batch 1）

- 参考：`EXPOsan df66d18`（NCSA）`exposan/bsm2/{system.py,README.rst}`；`bsm2-python 0.0.19`（BSD-3-Clause，`FAU-EVT/bsm2-python`，只读源码放 `../aquapilot-refs/bsm2-python-0.0.19`）。
- 对应实现：`rust-v2/crates/aquapilot-service/src/{bsm2_plant.rs,bsm2_eval.rs}`、`rust-v2/crates/aquapilot-model/src/bsm2_units.rs`、`Adm1StoichParams::matrix()`。

## 逐项对照

| 参考能力 | 参考位置 | AquaPilot 对应 | 状态 |
|---|---|---|---|
| BSM2 全厂恒定进水（20648.361 m3/d，14.858 °C） | `bsm2/bsm2.py` / `asm1init_bsm2.py` | `bsm2_plant::bsm2_constant_influent` + `bsm2-waterline.json` | ✅ 已对齐并用 `bsm2-python` 稳态 y_eff 门控 |
| 初沉池、二沉池 10 层、浓缩、脱水、储泥、外回流 | `bsm2_units.rs` / `bsm2_plant.rs` | 五池 ASM1 + Takacs + 初沉/浓缩/脱水/储泥 + 两次外回流闭合 | ✅ |
| BSM2 默认 PI DO 控制（DO4=2 mg/L，K=25，Ti=0.002 d，KLa3=KLa4，KLa5=0.5KLa4） | `aerationcontrol.py` / `bsm2_cl.py` | `simulate_bsm2_closed_loop_controller` | ✅ 门控 DO4 2.0±0.5 |
| 评价指标 `PlantPerformance`：advanced quantities（TKN/TN/COD/BOD5/BOD5e/XTSS）、IQI/EQI（含 bypass 流量加权） | `bsm2/plantperformance.py` | `bsm2_eval::{advanced_quantities,influent_quality_index,effluent_quality_index}` | ✅ 与 bsm2-python 逐公式 oracle（1e-5） |
| OCI：`3*TSS + AE + ME + PE + 3*CM + max(0, HE - 7*CH4) - 6*CH4` | `plantperformance.py::oci` | `bsm2_eval::operational_cost_index` + `evaluate_bsm2_result` | ✅ |
| 泵送/曝气/混合能耗公式与默认权重（PF_QINTR 0.004…ME_AD 0.005） | `plantperformanceinit_bsm2.py` | `Bsm2PerformanceWeights`、`pumping_energy_kwh_d`、`aeration_energy_kwh_d`、`mixing_energy_kwh_d` | ✅ |
| 消化池热需求、CH4 质量换算、出水限值（COD 100/TN 18/NH4 4/TSS 30/BOD5 10） | `heat_demand_step`、`gas_production`、`violation_step` | `digester_heat_demand_kwh_d`、`methane_mass_kg_d`、`effluent_limit_violations` | ✅ |
| ADM2ASM 电荷平衡 S_ALK（VFAs/IC/IN/NO3/NH4 酸碱分布，pKa 温度修正） | `adm1_bsm2.py::adm2asm` lines 1324-1335 | `bsm2_plant::adm_to_asm_effluent` | ✅ 替换硬编码 4.0；并接入 snapshot 的真实 CH4 流量 |
| 609 天动态进水/动态仿真、BSM2P（mASM2d + ADM1p 除磷全厂） | `bsm2/system.py::_create_bsm2p`、`dyninfluent_bsm2.csv` | 本产品以恒定进水稳态与可配置工况为核心；动态进水回放与 BSM2P 作为后续场景批次 | ◐ 记录为后续，不伪装已覆盖 |


## v0.2.43 追加：官方动态评价统计

- 对照官方 `perf_plant_bsm2.m`（245–609 d，55 周评价窗口）：`prctile(...,95)` 对 SNH/TN/TSS；违规按“严格大于限值”的样本计数，违规天数 `min(total_time, count*sample_time)`，百分比 `min(100, days/total*100)`，occasions = 连续违规段数。
- AquaPilot 落地 `bsm2_stats.rs`：`percentile_linear`、`flow_weighted_average_stream`、`violation_stats`、`evaluate_bsm2_series`；新增 `simulate_bsm2_closed_loop_series` 每 6 h 采集 60 d 闭环恒定进水出水，报告输出 `dynamic.SNH_p95/TN_p95/TSS_p95/COD_p95/BOD5_p95` 与 total-N 违规天数/百分比/次数、`dynamic.flow_weighted_q`。
- 边界：这是真实模型运行上的统计自检，不是官方 609 天动态进水的 55 周评价；官方动态进水与 LEQUIA fuzzy 风险模块仍列后续，`dynamic.*` 行为 info 行不冒充门控。


## v0.2.44 追加：LEQUIA 风险模块

- 通用 Mamdani FIS 引擎落地 `fuzzy.rs`，六类官方风险 FIS（N 缺乏、低 DO、低 F/M 膨胀、低 F/M 浮渣、高 RBOM 浮渣、起泥）落地 `bsm2_risk.rs`；`overall = max(bulking, foaming, rising)`。
- `Bsm2ClosedLoopSeries` 增加 `risk_inputs`，BSM2 报告新增 `risk.*` 平均值/严重占比/最长严重段；`risk.rising_mean` 使用末池 XBH 近似底部 XBH，明确文档化。
