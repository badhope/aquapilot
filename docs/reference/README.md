# AquaPilot 开源对标笔记索引

总计划见 [`../OPEN-SOURCE-BENCHMARK-PLAN.md`](../OPEN-SOURCE-BENCHMARK-PLAN.md)。

参考仓不进入本仓库：只读浅克隆放在仓库外 `../aquapilot-refs/<repo>`。本目录只放原创分析、映射表、差距清单和验收记录，不复制上游代码。

| 参考项目 | 仓库 / commit | LICENSE | 批次 | 状态 | 笔记 |
|---|---|---|---|---|---|
| QSDsan | `github.com/QSD-Group/QSDsan` · `fbf33d4` | NCSA（宽松） | Batch 1 工艺/基准 | ✅ 已完成（P0 v0.2.39 + P1 v0.2.40） | [`qsdsan.md`](qsdsan.md) |
| EXPOsan | `github.com/QSD-Group/EXPOsan` · `df66d18` | NCSA（已核对） | Batch 1 工艺/基准 | ✅ BSM1 约定 + BSM2 全厂/评价已对照（v0.2.41） | [`bsm2.md`](bsm2.md) |
| WaterTAP | `github.com/watertap-org/WaterTAP` · `091dccd` | BSD-3 风格（已核对） | Batch 1 | ✅ BSM2 TEA + TEA 明细 + scaling + ElectroNP 单元（v0.2.47） | [`watertap.md`](watertap.md) |
| wwtmodels/BSM | `github.com/wwtmodels/Benchmark-Simulation-Models` · `4695b14` | 无独立 LICENSE（发布包含学术协议） | Batch 1 | ✅ 官方评价 + 动态统计 + fuzzy 风险 + 动态进水 55 周窗口 CLI（v0.2.45） | [`wwtmodels-bsm.md`](wwtmodels-bsm.md) |
| BSM2-Python | `github.com/FAU-EVT/bsm2-python` · `0.0.19` 源码 | BSD-3-Clause（已核对） | Batch 1 | ✅ 评价指标/ADM2ASM 接口已对齐（v0.2.41） | [`bsm2.md`](bsm2.md) |
| diffsol / SUNDIALS / procr | 待克隆/评估 | 待核对 | Batch 2 数值 | 排队 | 待建 |
| do-mpc / acados / IDAES / pyPESTO | 待克隆 | 待核对 | Batch 3 控制/估计 | 排队 | 待建 |
| MLflow / DVC / Optuna / Evidently / MLRun | 待克隆 | 待核对 | Batch 4 ML | 排队 | 待建 |
| Dagster / Prefect / Kestra 等 | 待按需克隆 | 待核对 | Batch 5 DAG | 排队 | 待建 |
| FUXA / BaSyx / Ditto / DWSIM | 待克隆 | 待核对（DWSIM GPL-3 只看设计） | Batch 6 工业/孪生 | 排队 | 待建 |

## 命名映射约定

每条映射写成：`参考项目术语/字段/函数` → `AquaPilot 术语/文件::函数`，并注明单位、默认值、边界条件差异。新增映射先写进对应 `<project>.md`，再改代码。

## 非采纳原则

- 不引入 Python/Java 运行时到 AquaPilot 主链路；参考项目只做 oracle、离线验证或设计参考。
- 不复制 GPL/AGPL/商业版代码；只吸收公式、接口约定与交互设计，并按 AquaPilot 架构重写。
- 不因为“参考项目有”就堆功能；只有能落到真实模型、真实数据或真实用户流程的能力才进入实现队列。

## 能力覆盖矩阵（QSDsan，v0.2.40）

| 参考能力 | AquaPilot 对应 | 覆盖状态 |
|---|---|---|
| ASM1 13/14 组分、异养氨限制、2.86/4.57 与精确电荷 S_ALK 双约定 | `Asm1State` / `Asm1Params::{iwa_15c,bsm1_15c}` + QSDsan oracle 测试 | ✅ 覆盖；额外有 BSM1 Table 6 门控、EKF-ASM1-CSTR、`S_N2` 等价气相 N 账 |
| ASM2d 18 组分、底物竞争、参数化 N/P/S_I/lolysis/S_ALK、线性化学沉淀 | `Asm2dState` / `Asm2dParams` / `asm2d_plant.rs` | ✅ 覆盖；额外有 PAC 配置、三级过滤、A2O 全厂三本账、多系列、plant 正性保护 |
| ADM1 22 过程、Hill pH、Ka/Henry Van't Hoff、液气传质、分菌群衰减、全部化学计量参数 | `Adm1State` / `Adm1Params` / `Adm1StoichParams::matrix()` | ✅ 覆盖；额外有隐式传质、pipe resistance、sludge line 闭环、BSM2 全厂 |
| QSDsan `AnaerobicCSTR`（pipe resistance / external pressure / gas headspace） | `Adm1Config` + `apply_gas_transfer` | ✅ 覆盖；固定压强/保流/蒸气分压如需可在下一轮补充（QSDsan 的 headspace 变体） |
| QSDsan 动态单元（CSTR/PFR、clarifier、sludge treatment） | `settler.rs` / `asm2d_plant.rs` / `bsm2_units.rs` | ✅ 核心已覆盖；更细的动态单元逐行对照列入 EXPOsan/BSM 批次 |
| QSDsan 过程模型 PM2/ASM2d/ADM1p 接口 | 本产品聚焦 ASM1/ASM2d/ADM1/BSM；PM2 通用生化接口列为未来扩展 | ◐ 评估后不引入重型生态，保持 Rust 单二进制 |

超出项：BSM1/BSM2 基准门禁、EKF 状态估计、MPC 鲁棒优化、AI 自动化闭环、工业网关与安全审计、完整 REST/UI 控制台。


## 能力覆盖矩阵（EXPOsan / BSM2-Python，v0.2.41）

| 参考能力 | AquaPilot 对应 | 覆盖状态 |
|---|---|---|
| BSM2 恒定进水全厂（初沉 + 5 池 ASM1 + 10 层二沉 + 浓缩 + 脱水 + 储泥 + 回流） | `bsm2_plant::simulate_bsm2_full_plant` / `bsm2_units` | ✅ 18 个门控（含 16 项出水 + DO 控制器 + IQI） |
| BSM2 默认 PI DO 控制与能耗因子 | `simulate_bsm2_closed_loop_controller`、`Bsm2PerformanceWeights` | ✅ |
| `PlantPerformance` 高级量 + IQI/EQI（含 bypass） | `bsm2_eval::advanced_quantities` / `influent_quality_index` / `effluent_quality_index` | ✅ 与 bsm2-python oracle 1e-5 |
| OCI（污泥、曝气、混合、泵送、外碳源、热需求、甲烷收益） | `bsm2_eval::operational_cost_index` / `evaluate_bsm2_result` | ✅ |
| 消化池热需求、甲烷质量、出水限值超标判定 | `bsm2_eval::{digester_heat_demand_kwh_d,methane_mass_kg_d,effluent_limit_violations}` | ✅ |
| ADM2ASM 电荷平衡 S_ALK | `bsm2_plant::adm_to_asm_effluent`（pKa 温度修正、VFAs/IC/IN 平衡） | ✅ 替换硬编码 |
| 609 天动态进水、BSM2P 全厂 | 后续场景批次 | ◐ 明确记录，不虚报 |


## 能力覆盖矩阵（WaterTAP，v0.2.42）

| 参考能力 | AquaPilot 对应 | 覆盖状态 |
|---|---|---|
| BSM2 flowsheet 五池 ASM1 + 初沉/二沉/浓缩/脱水/ADM1 | `bsm2_plant.rs` / `bsm2_units.rs` | ✅ 已有，超出：全厂外回流闭合、18 门控、IQI/EQI/OCI、MPC/自动化 |
| 6 项 WaterTAP 设备资本成本相关性（CSTR/初沉/二沉/浓缩/脱水/AD） | `bsm2_tea::{cstr,primary_clarifier,circular_clarifier,thickener,centrifuge,anaerobic_digester}_capital_cost_usd` | ✅ 公式 oracle 测试 1e-3 USD |
| WaterTAPCosting OPEX/annualization/LCOW/SEC | `bsm2_tea::{Bsm2TeaParams,evaluate_bsm2_tea}` | ✅ TIC/维护/电耗/利用率/WACC/CRF 全落地；BSM2 报告 6 行 |
| BSM2 scaling 诊断、BSM2-P/electroNP、膜法/RO/ED/MD/IX | 后续 Batch 2/场景扩展；膜法域外不采纳 | ◐/❌ 已记录边界，不虚报 |
