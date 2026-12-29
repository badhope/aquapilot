# AquaPilot 开源对标学习计划

> 目标：逐个克隆参考项目，逐行阅读与对照，把有用的能力按 AquaPilot 自己的命名、数据结构和 Rust 单二进制架构重新实现；缺什么补什么，哪里有问题改哪里，不照搬代码，不强塞参考项目的技术栈。
>
> 开始日期：2026-12-30；基线版本：v0.2.38（`cdd6f59`）。
> 规则：参考仓只读放在仓库外 `../aquapilot-refs/<repo>`，**不提交到公开仓**；仓库内只保留分析文档、差距清单、本项目的 Rust 实现与测试。

## 1. 工作原则

1. **先映射，再动手**：先写清参考项目概念 → AquaPilot 概念/文件/函数的映射表，再谈差距。
2. **逐行对照，不照搬**：参考项目是 Python/Julia/MATLAB 的，把算法、边界条件、参数默认值、守恒关系读懂后，用 Rust 按 AquaPilot 的 `State/Params/Rates` 结构重写；不复制代码、不引入参考技术栈。
3. **只做有落点的改动**：每条差距必须能落到具体模块、接口、测试或文档；不做假动作，不写“占位能力”冒充完成。
4. **先测试后代码**：P0 修正先写能复现差距/锁定契约的测试，再改实现；改完跑全量门禁。
5. **许可证边界**：宽松许可（如 NCSA/BSD/MIT）可学习参考；GPL/AGPL/企业版目录只看设计思路，不拷代码；每个参考仓记录 LICENSE 与 commit。
6. **能力只多不少**：凡是参考项目已有、且对 AquaPilot 场景有价值的能力，逐项列出并补齐；暂不落地的写进 P1/P2，不悄悄略过。
7. **独立提交、版本推进**：每批改动独立 commit；达到发布门后单独 bump 版本、同步 GitHub/Gitee/GitCode 三端，公网验收后再标“已做完”。

## 2. 单个参考仓的标准流程

1. **克隆与建档**：`git clone --depth 1` 到 `../aquapilot-refs/<repo>`；记录 commit、LICENSE、语言/技术栈、体积；在 `docs/reference/<repo>.md` 建档。
2. **目录测绘**：列出与 AquaPilot 相关的核心文件，排除 enterprise/ee/示例噪音，标注每个文件解决的问题。
3. **逐行对照**：按物理/数值/接口/UI 四类，逐文件读核心实现，做概念与命名映射。
4. **差距清单**：分 `P0（错误或核心缺失）`、`P1（高价值缺口）`、`P2（可选增强）`、`不采纳（写理由）`；每条写清参考依据、AquaPilot 落点文件、验收方式。
5. **测试先行**：为 P0 写失败测试/对照数据；能跑参考 oracle 的用 oracle 生成夹具，不能跑的用公开公式与手算值。
6. **按自身架构实现**：先在 `aquapilot-model`/`aquapilot-engine` 落内核，再到 `aquapilot-service` 的 API/DAG/UI。
7. **门禁与交付**：
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets --locked -- -D warnings`
   - `cargo test --locked --workspace`
   - `cargo audit`
   - 涉及前端：`python3 rust-v2/crates/aquapilot-service/web/build.py --check`
   - 涉及 API：`python3 scripts/auth_probe_v2.py --out docs/cutover/auth-probe-v<version>.json`
   - 更新 `docs/reference/PROGRESS.md`、`CHANGELOG.md`、相关 docs；独立 commit。

## 3. 批次顺序与范围

### Batch 1 — 工艺模型与基准（先做）

| 参考项目 | 重点对照 | AquaPilot 落点 | 状态 |
|---|---|---|---|
| QSDsan (`QSD-Group/QSDsan`) | ASM1/ASM2d/ADM1 化学计量与速率、动态池/二沉池/污泥处理、单元操作约定 | `crates/aquapilot-model/src/{lib.rs,asm2d.rs,adm1.rs,settler.rs,bsm2_units.rs}` | **已完成（v0.2.39）** |
| EXPOsan (`QSD-Group/EXPOsan`) | BSM1/BSM2 系统装配、进水/初沉/二沉/污泥线、评估指标与场景 | `benchmarks.rs`、`bsm2_plant.rs`、`bsm2_units.rs` | 已克隆，排队 |
| WaterTAP (`watertap-org/watertap`) | BSM2 全厂 flowsheet、变量缩放、TEA、优化约束 | 全厂配置、优化/对标证据 | 排队 |
| wwtmodels/Benchmark-Simulation-Models + IWA-MIA | 官方 BSM1/BSM2 进水、场景、EQI/OCI/风险指标 | 基准 fixtures 与回归门 | 排队 |
| BSM2-Python | BSM2 能源/污泥线/CHP 参考实现 | 能耗、成本、污泥线能力 | 排队 |

### Batch 2 — 数值求解器

- `diffsol`、SUNDIALS、`procr`：对照刚性 ODE/DAE 求解、自适应步长、误差控制、事件/代数约束；做当前手写积分器 spike 对比（精度/步数/耗时），通过后再替换。
- 落点：`aquapilot-engine/src/sim.rs`、`asm2d_plant.rs`、`adm1.rs`。

### Batch 3 — 控制、状态估计与标定

- `do-mpc`、`acados`、IDAES、`pyPESTO`：MHE、鲁棒 MPC、约束与 DAE、参数估计/profile likelihood/MCMC。
- 落点：`mpc.rs`、`estimation.rs`、`calibration.rs`、`asm2d_adm1_loop.rs`。

### Batch 4 — ML 实验室与 MLOps

- MLflow、DVC、Optuna/scikit-learn、Evidently、MLRun：K 折交叉验证、超参搜索与剪枝、漂移检测、模型版本/alias/lineage、特征存储。
- 落点：`ml.rs`、`workflow.rs`、第 9 页签「ML 实验室」。

### Batch 5 — DAG 编排与节点编辑器 UX

- Dagster、Prefect、Temporal/Kestra、React Flow/Rete.js/n8n/Node-RED：重试/超时/缓存/校验节点/回填/定时触发、右侧参数面板与运行状态呈现。
- 落点：`workflow.rs`、`web/src/app.js`、`web/src/app.css`；画布保持离线 Cytoscape.js，不重写。

### Batch 6 — 工业网关、SCADA 与数字孪生

- FUXA、Eclipse BaSyx、Eclipse Ditto、Node-RED、DWSIM：组态图元/报警/趋势、AAS 资产模型、MQTT/OPC UA 连接、流程到 3D 厂区；SWaT/WADI 作为异常检测验证数据。
- 落点：`gateway.rs`、`opcua.rs`、`industrial.rs`、`assets.rs`、`standards.rs`、3D 场景。

### Batch 7 — 3D 与可视化表现

- DWSIM 3D、Three.js/Babylon.js 示例：设备—流程数据联动、3D 导览、告警空间定位、动态液位/阀门/仪表、性能档位。
- 落点：`web/src/scene3d.js`、`app.js`。保持 Three.js r160 + cannon-es，不换引擎。

## 4. QSDsan 当前已列出的 P0（详见 `docs/reference/qsdsan.md`）

- ASM1：异养菌好氧/缺氧生长缺少 `S_NH/(K_NH+S_NH)` 营养限制项。
- ASM2d：默认 `i_n_xs` 误为 0.08（QSDsan/IWA 为 0.04）；`f_si`、`f_xi_h/pao/aut`、`i_n_*`、`i_p_*` 等参数字段未进入反应速率；沉淀速率把 `k_PRE*S_PO4*X_MeOH` 写成了 Monod 形式。
- ADM1：pH 抑制用高斯截断式，非 QSDsan/IWA 的 Hill 式；气相 Henry 常数与温度修正缺失/偏离。
- 以上每项都要落到 AquaPilot 的命名与结构，并用 Rust 单测 + QSDsan oracle 夹具验证。

## 5. 进度与产出

- 索引：`docs/reference/README.md`
- 进度表：`docs/reference/PROGRESS.md`
- 逐仓笔记：`docs/reference/<project>.md`