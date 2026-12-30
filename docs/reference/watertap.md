# WaterTAP 对照笔记（Batch 1）

- 参考：`watertap-org/WaterTAP` commit `091dccdf`（2026-12-22，v1.9.0），目录 `../aquapilot-refs/WaterTAP`，38 MB；LICENSE 为 BSD-3-Clause 风格（保留版权与免责声明，见 `LICENSE.md`）。
- 相关 BSM2 文件：`watertap/flowsheets/full_water_resource_recovery_facility/{BSM2.py,BSM2_P_extension.py}`、`watertap/costing/unit_models/{clarifier,thickener,dewatering,anaerobic_digester,cstr}.py`、`watertap/costing/watertap_costing_package.py`、`test/test_full_WRRF_with_ASM1_ADM1.py`。
- AquaPilot 落点：`rust-v2/crates/aquapilot-service/src/bsm2_tea.rs` + `benchmarks.rs`（BSM2 报告）。

## 逐项对照

| WaterTAP 能力 | WaterTAP 位置 | AquaPilot 对应 | 状态 |
|---|---|---|---|
| BSM2 五池 ASM1 + 初沉/二沉/浓缩/脱水/ADM1 | `BSM2.py` | `bsm2_plant.rs` / `bsm2_units.rs` | ✅ 已有，并比 WaterTAP 恒定稳态多出全厂闭环、BSM2 门控、评价指标、MPC/自动化 |
| 设备资本成本：CSTR/曝气池 `TIC*1246.1*V^0.71`（USD_1990） | `costing/unit_models/cstr.py` | `bsm2_tea::cstr_capital_cost_usd` | ✅ 本版落地，CPI-U 折到 USD_2020 |
| 初沉池 `TIC*(120000/2776*12463)*(Q_gpd/1e6)^0.7`（USD_2021） | `costing/unit_models/clarifier.py::cost_primary_clarifier` | `bsm2_tea::primary_clarifier_capital_cost_usd` | ✅ |
| 圆形二沉池 `TIC*(-6e-4*A_ft2^2+98.952*A_ft2+191806)`（USD_2011） | `costing/unit_models/clarifier.py::cost_circular_clarifier` | `bsm2_tea::circular_clarifier_capital_cost_usd` | ✅ |
| 重力浓缩池 `TIC*(4729.8*D_ft+37068)`（USD_2007） | `costing/unit_models/thickener.py` | `bsm2_tea::thickener_capital_cost_usd` | ✅ 默认 D=10 m（同 WaterTAP BSM2 设定） |
| 离心脱水 `TIC*(328.03*Q_gph+751295)`（USD_2007） | `costing/unit_models/dewatering.py::cost_centrifuge` | `bsm2_tea::centrifuge_capital_cost_usd` | ✅ |
| 厌氧消化池 `TIC*19.3552312e6*(Q_m3h/911.054)^0.6`（USD_2012） | `costing/unit_models/anaerobic_digester.py` | `bsm2_tea::anaerobic_digester_capital_cost_usd` | ✅ |
| WaterTAPCosting：TIC=2.0、total_investment_factor=1.0、maintenance=3%/yr、electricity=0.07 USD/kWh、utilization=0.9、WACC=0.09307、life=30 yr、CRF≈0.1、LCOW / SEC | `watertap/costing/watertap_costing_package.py` | `bsm2_tea::{Bsm2TeaParams,evaluate_bsm2_tea}` | ✅ 5 个审计行：`tea.total_capital_cost_usd`、`tea.total_operating_cost_usd_yr`、`tea.total_annualized_cost_usd_yr`、`tea.lcow_usd_per_m3`、`tea.specific_energy_kwh_per_m3` |
| 参数缩放 / 自动 scaling 诊断 | `BSM2.py::scale_system`、`CustomScalerBase` | 本产品数值求解器为自研 Rust 整数/定步长栈；列入 Batch 2 数值求解器对照 | ◐ 记录为后续，不伪装已覆盖 |
| BSM2-P（ASM2d + ADM1p 除磷）与 electroNP | `BSM2_P_extension.py`、`electroNP/` | 本产品已有 ASM2d/ADM1 全厂与 PAC 除磷；BNR/电化学磷回收列入后续 P-extension 场景 | ◐ 记录为后续 |
| RO/纳滤/电渗析/MD/离子交换/消毒等膜法与水处理单元 | `watertap/unit_models/*` | 不在 AquaPilot 污水厂数字孪生主链路 | ❌ 明确不采纳（域外），不复制代码 |

## 验收

- 4 个 `bsm2_tea` 单测：6 项资本公式对独立 Python 公式 oracle（1e-3 USD 容差）、OPEX/CRF/LCOW/SEC oracle、零流量有界、从全厂结果提取输入。
- BSM2 基准报告新增 6 个 TEA 行（5 个成本/能耗 + 泥饼干固体）；既有 18 个门控保持全通过。
- 参考公式与默认值只作只读对照，不复制 WaterTAP 代码、不引入 Pyomo/IDAES 运行时；全部用 Rust 重写。
