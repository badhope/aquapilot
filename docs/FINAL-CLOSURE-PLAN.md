# AquaPilot 开源对标最终收口计划（v0.2.52 → v1.0.0）

日期：2026-12-31。基线：`8993e4b`（v0.2.52，workspace 369 passed，三端同步）。
本计划把 `docs/OPEN-SOURCE-BENCHMARK-PLAN.md` 第 6–8 节里**所有尚未完成项**合并成一份单一收口清单，不再按“一个版本等一次继续”的节奏推进；后续按本文件 Wave A→G 连续执行，直到全部条目有落点、测试、截图、文档与三端推送，或明确标为不采纳/外部依赖阻塞。

## 1. 已完成基线（不再重做）

- v0.2.39–v0.2.48：QSDsan P0/P1/P2（ASM1/ASM2d/ADM1 参数与矩阵、S_N2 显式状态、AnaerobicCSTR 变体、通用过程接口）。
- v0.2.41–v0.2.47：EXPOsan/BSM2/WaterTAP 对齐（IQI/EQI/OCI、动态 60 d 统计、7 个 fuzzy 风险、TEA 明细、scaling、ElectroNP 单元）。
- v0.2.49–v0.2.50：diffsol/SUNDIALS/license spike、ASM1 自适应 RK45、批量并行 runner。
- v0.2.51：标定 profile likelihood + Laplace MCMC + 报告/API/UI。
- v0.2.52：9 个主 tab 桌面/移动端全量巡检与移动端 3D 标签去重叠、tab 即时高亮。

## 2. 剩余条目总表（唯一清单）

### Batch 1 — 工艺模型与基准剩余

| ID | 剩余能力 | 落点 | 完成门禁 | 状态 |
|---|---|---|---|---|
| B1-E1 | BSM2P：ADM1p 的 P/S/Fe 化学计量与沉淀；mASM2d 生物除磷；BSM2P 全厂装配 | `aquapilot-model`、`bsm2_plant.rs` | EXPOsan/WaterTAP P 公共值对照、P 账闭合、`bsm2p-full-plant` 报告门控 | 进行中：`bsm2p.rs` 铁盐投加/生物除磷账/P 闭合账核心与单测完成；ADM1p/mASM2d 全状态与全厂装配待做 |
| B1-E2 | BSM1P/BSM2P 子流程诊断系统（或文档化不适用） | `bsm2_plant.rs`、`docs/reference/bsm2.md` | 子流程单测或明确不适用结论 | 待做 |
| B1-P3 | BSM2P 与能耗模型合并验收 | 同上 | 与 B1-E1 同门控 | 待做 |
| B1-E3/B1-W1/B1-P1 | 609 d 动态进水回放全厂耦合（245–609 d，55 周评价，dry/rain/influent） | `bsm2_dynamic.rs`、`benchmarks.rs` | 外部 fixture 哈希校验、全厂动态闭环耗时/误差门禁、55 周统计与官方字段一致 | 待做（目前只完成进水解析 CLI 与 60 d 恒定进水） |
| B1-P2 | 能源管理：CHP、沼气储罐、压缩机、需氧/曝气优化 | `energy.rs`、MPC 成本 | 能源场景单测/对比，不降低出水约束 | 进行中：`energy.rs` CHP/储气/压缩机/曝气优化核心与单测完成；全厂/MPC 接线待做 |
| B1-W3/B1-W4 | 动态/风险导出 schema（CSV/JSON）与 55 周时间序列/95 分位/告警热区 UI | API、`app.js`、`app.css` | 导出字段测试、桌面+移动端真实截图 | 待做 |
| B1-WT | 统一 BSM2 全厂基准版本化证据页（恒定 + 动态 55 周 + 风险 + TEA 一页汇总） | `benchmarks.rs`、docs | `bsm2-full-plant`/动态/风险/成本全过 + 截图 | 待做 |
| B1-T4 | 膜法/RO/NF/ED/MD/IX 域外扩展 | — | 已记录不采纳结论，不占主线 | 不采纳 |

### Batch 2 — 数值求解器剩余

| ID | 剩余能力 | 落点 | 完成门禁 | 状态 |
|---|---|---|---|---|
| B2-N2 | ADM1/ASM2d/全厂刚性隐式自适应（BDF/Radau/DAE）与求解器可选配置，保留固定步回退 | `sim.rs`、`adm1.rs`、`asm2d_plant.rs` | QSDsan/BSM2/ADM1 oracle 全回归；刚性场景精度/耗时改善或持平 | 待做（ASM1 RK45 已完成） |
| B2-N3 | `study.rs` 批量研究/标定切换确定性并行 runner 与幂等测试 | `study.rs`、`calibration.rs`、`worker` | 吞吐不降级、顺序/并行结果一致 | 待做（引擎层并行已完成） |

### Batch 3 — 控制、状态估计与标定剩余

| ID | 剩余能力 | 落点 | 完成门禁 | 状态 |
|---|---|---|---|---|
| B3-C1 | do-mpc/acados 许可证与能力测绘；对照 MPC 约束/鲁棒/QP 结构 | `docs/reference/control.md` | 基准对比表与采纳结论 | v0.2.53 已完成 |
| B3-C2 | 终端约束/终端成本（在已有扰动情景、软约束、5 s 时间上限基础上） | `mpc.rs` | 终端参数校验与闭环测试，现有 MPC 回归不降级 | v0.2.53 已完成 |
| B3-C3 | IDAES DAE 代数约束与初始化流程对照，改进估计/标定约束 | `estimation.rs`、`calibration.rs` | 约束测试与初始化回归 | 进行中：EKF 状态投影、`dae_init.rs` 一致性初始化与标定边界诊断核心已完成；标定/估计流水线接线与 oracle 对照待做 |
| B3-C5 | 约束 MHE/多噪声模型/传感器故障联合估计 | `estimation.rs` | 故障注入回归，EKF 现有能力不回归 | 进行中：`mhe.rs` 约束 MHE + 偏置联合估计核心已完成；多噪声/故障切换与 API 接线待做 |

### Batch 4 — ML 实验室与 MLOps（全部待做）

| ID | 能力 | 落点 | 完成门禁 |
|---|---|---|---|
| B4-M1 | MLflow/DVC/Optuna/sklearn/Evidently/MLRun 许可证与能力覆盖矩阵 | `docs/reference/mlops.md` | 每项采纳/不采纳结论与落点 | 文档已完成 |
| B4-M2 | K 折/分层/时间序列 CV、重复种子、指标汇总与置信区间（sklearn oracle） | `ml.rs` | 单测 + UI 训练报告 | 进行中：划分接口、重复 seed 汇总/95% CI 核心已完成；训练报告/UI 待接 |
| B4-M3 | 随机/TPE 超参搜索、剪枝早停、试验记录、最优模型回注册表 | `ml.rs`、`workflow` | 可复现、剪枝生效、耗时上限 | 进行中（mlops 连续减半/剪枝/随机搜索/报告/减半搜索闭环已完成） |
| B4-M4 | 特征/预测漂移（PSI/KS/均值漂移）告警报告 | `ml.rs`、API/UI | 漂移/稳定数据集测试 + 界面 | 核心算法 + `POST /api/v1/ml/drift` 已完成；UI 待接 |
| B4-M5 | 数据集哈希、模型 alias/lineage（父实验/数据版本/特征 schema） | `ml.rs`、store | lineage API 测试 + UI 截图 |
| B4-M6 | 自动预处理（缺失/标准化/编码）、特征重要性、模型卡 JSON/Markdown | `ml.rs` | 端到端训练/推理 + 模型卡字段 | 进行中：ModelCard + 模型卡 API + 预处理/特征重要性核心已完成；训练接线/UI 待做 |

### Batch 5 — DAG 编排与节点编辑器 UX（全部待做）

| ID | 能力 | 落点 | 完成门禁 |
|---|---|---|---|
| B5-D1 | 节点重试、超时、退避、缓存/幂等、失败恢复 resume | `workflow.rs`、worker | 失败注入测试：超时/重试/缓存/恢复 |
| B5-D2 | typed ports 校验、运行前校验、部分重跑、运行历史版本化 | `workflow.rs`、API/UI | 非法连接拒绝、部分重跑正确 |
| B5-D3 | 定时触发、backfill、手动调度与通知（不重复执行） | `workflow.rs`、cron | 调度/回填单测 |
| B5-D4 | 右侧参数面板、画布拖拽/缩放/框选/撤销重做/状态徽标（保持 Cytoscape） | `app.js`、`app.css` | 桌面/移动端截图与键盘焦点验收 |
| B5-D5 | DAG 模板导入导出、版本对比、校验报告 | `workflow.rs`、UI | 往返等价与版本对比测试 |

### Batch 6 — 工业网关、SCADA 与数字孪生（全部待做）

| ID | 能力 | 落点 | 完成门禁 |
|---|---|---|---|
| B6-I1 | 组态图元、报警列表/确认/抑制、趋势图与历史回看 | `industrial.rs`、UI | 状态机测试 + 真实截图 |
| B6-I2 | AAS 资产模型导出/导入（BaSyx/Ditto）与设备—资产—测点映射 | `assets.rs`、`standards.rs` | AAS JSON 校验与导出测试 | 导出/解析/预校验 API 已完成；导入落库/UI 待接 |
| B6-I3 | MQTT topic 映射、Webhook/OPC UA browse/subscription 与 DWSIM 接口评估 | `gateway.rs`、`opcua.rs` | 回环集成测试、安全审计不回归 |
| B6-I4 | SWaT/WADI 异常检测验证（切片/注入、precision/recall/F1/延迟） | `analysis.rs`、ML/工业页 | 公开数据导入与指标测试，不入仓大数据 |
| B6-I5 | 告警—资产—控制联锁：定位设备、维护工单、ESD 状态回读 | `assets.rs`、`gateway.rs`、UI | 端到端测试 + 截图 |

### Batch 7 — 3D 与可视化表现（全部待做）

| ID | 能力 | 落点 | 完成门禁 |
|---|---|---|---|
| B7-V1 | 设备—流程实时数据联动 3D（液位、泵/阀状态、管流颜色/粒子、仪表数值） | `scene3d.js`、`app.js` | 数据变化驱动视觉变化 + 对比截图 |
| B7-V2 | 告警空间定位：3D 高亮、相机飞行、列表点击联动 | `scene3d.js`、`app.js` | 告警→点击→相机/高亮 + 截图 |
| B7-V3 | 3D 导览：预设视点/自动巡游/暂停、移动端手势适配 | `scene3d.js`、`app.css` | 桌面/移动端截图与交互验收 |
| B7-V4 | 动态物理细节：液位波动、阀门开度、管流粒子、性能档位自适应 | `scene3d.js`、`app.js` | 低/高/极致档截图与帧率守护回归 |

### 跨批次 X1–X6

- X1 真实代码/API/UI + 单测，不占位；
- X2 `cargo fmt --check`、clippy `-D warnings`、`cargo test --workspace --locked`、`web/build.py --check` 全绿；
- X3 桌面 1600×1000 + 移动 390×844 截图，0 console error、无横向溢出；
- X4 版本号/CHANGELOG/V2 文档/README/CITATION/metrics 同步，每主题独立 commit 并三端推送；
- X5 参考仓只读在仓库外，公开仓不放源码/凭据/大体积数据；
- X6 覆盖矩阵/进度表/对照笔记同步，未做写边界不虚报。

## 3. 一次性收口执行波次（Wave A–G）

后续连续执行，不等待逐版本确认；每个 Wave 内部条目一次完成，只有遇到账号/线上权限等外部阻塞才停该子项。

- **Wave A（控制收尾，v0.2.53）**：B3-C1、B3-C2 终端参数/文档，B3-C3/C5 约束与 MHE 故障注入。
- **Wave B（ML 实验室，v0.2.54）**：B4-M1–M6 一次落地：CV、搜索/剪枝、漂移、lineage、预处理/模型卡、UI/API 与截图。
- **Wave C（DAG 编排，v0.2.55–v0.2.56 合并）**：B5-D1–D5 重试/超时/缓存/恢复、typed ports/部分重跑、调度/模板、画布 UX。
- **Wave D（工业与数字孪生，v0.2.57–v0.2.58 合并）**：B6-I1–I5 组态/报警/趋势、AAS、连接器、SWaT/WADI 验证、联锁。
- **Wave E（3D 表现，v0.2.59–v0.2.60 合并）**：B7-V1–V4 数据联动、告警空间定位、导览、动态物理与画质档位。
- **Wave F（BSM2P 与 609 d 全厂，v0.2.61–v0.2.62）**：B1-E1/E2/P3/T3、B1-E3/W1/P1、B1-P2、B1-W3/W4/WT；外部官方 20 MB 数据只做 `/tmp` fixture，不入仓。
- **Wave G（求解器与批量/发布，v0.3.0 → v1.0.0）**：B2-N2/N3，release 二进制重建、tag、按 `INFRA-OPS-NOTICE.md` 部署与公网回读验收。

## 4. 完成判定

一个条目仅在具备 Rust 实现（或真实 UI/API 落点）、自动测试/oracle、必要截图、文档和推送后才从本表移除；否则保留为“待做/阻塞/不采纳”并说明证据。此文件是后续唯一收口清单。
