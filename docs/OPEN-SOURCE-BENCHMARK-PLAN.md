# AquaPilot 开源对标学习计划

> 目标：逐个克隆参考项目，逐行阅读与对照，把有用的能力按 AquaPilot 自己的命名、数据结构和 Rust 单二进制架构重新实现；缺什么补什么，哪里有问题改哪里，不照搬代码，不强塞参考项目的技术栈。
>
> 开始日期：2026-12-30；当前进度：v0.2.43（`b922d68`），本计划书包含全部未完成待办，后续按第 7 节自主推进，不需要用户逐轮回复“继续”。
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

---

## 6. 全量待办清单（v0.2.43 后，按优先级排序）

> 状态：`待做` / `进行中` / `完成`；每个条目都是可落到代码、API/UI、测试或基准报告的任务，不设“只写文档算完成”的占位项。`P0` 为错误修正/核心缺口，`P1` 为参考已有且值得补齐的能力，`P2` 为边界增强，`P3` 为域外研究项。

### Batch 1 — 工艺模型与基准

| ID | 优先级 | 参考来源 | 要补齐/优化的能力 | 落点 | 验收标准 |
|---|---|---|---|---|---|
| B1-Q1 | P2 | QSDsan ASM1 | 增加可选的 14 组分 `S_N2` 显式状态/速率输出（保持现有气相 N 账本等价）；双约定 iwa_15c/bsm1_15c 不回归 | `aquapilot-model/src/lib.rs` | N2 质量账闭合；QSDsan oracle 不回归；BSM1 Table 6 门控不回归 |
| B1-Q2 | P1 | QSDsan `AnaerobicCSTR` | 固定顶空压/水蒸气分压（H2O）、`retain_cmps`/`fraction_retain`、`pH_ctrl`、`algebraic_h2` 变体；默认不改变现有 ADM1 路径 | `aquapilot-model/src/adm1.rs`、`bsm2_plant.rs` | 各变体单测 + 默认 BSM2 数值不回归 + QSDsan ADM1 oracle 不回归 |
| B1-Q3 | P2 | QSDsan process_models | 通用过程模型 trait/接口（PM2/ASM2d/ADM1p 抽象）评估；只抽象本产品需要的统一接口，不引入 Python 运行时 | `aquapilot-model/src/` | 接口单测、现有 ASM1/ASM2d/ADM1 通过 trait 调用不回归 |
| B1-E1 | P1 | EXPOsan BSM2P | 分三步补齐 BSM2P：ADM1p 的 P/S/Fe 化学计量与沉淀；mASM2d 生物除磷扩展；BSM2P 全厂装配（含 P 回收） | `aquapilot-model`、`aquapilot-service/bsm2_plant.rs` | 与 EXPOsan/WaterTAP P-extension 公共值对照；P 账闭合；新增 BSM2P 基准报告门控 |
| B1-E2 | P2 | EXPOsan `create_subsys` | BSM1P/BSM2P 子流程诊断系统（仅用于隔离生化段），或明确文档化为不适用并记录原因 | `bsm2_plant.rs`、`docs/reference/bsm2.md` | 若落地：子流程单测；不落地：写明边界而非遗漏 |
| B1-E3 | P1 | EXPOsan / wwtmodels | 609 天动态进水回放与全厂动态耦合；支持 dry/rain/influent 三类进水片段 | `service/src/bsm2_dynamic.rs`、fixtures | 跑通 609 d 工况；输出 55 周评价；与官方/bsm2-python 对照在容差内 |
| B1-P1 | P1 | BSM2-Python `bsm2_base.py` / `plantperformance.py` | 609 天动态评价窗口（245–609 d）、流量加权、违规 occasions/time/percent、95 分位、EQI/IQI/OCI 时间平均（在 `bsm2_stats` 基础上接动态序列） | `bsm2_stats.rs`、`bsm2_dynamic.rs`、benchmark | 动态评价结果写入报告；统计单元测试用公开/独立 oracle 锁定 |
| B1-P2 | P2 | BSM2-Python `energy_management/`、`bsm2_olem.py` | 对照吸收能源管理：CHP、沼气储罐、压缩机、发酵罐、需氧量/曝气优化；评估哪些适合 AquaPilot | `service/src/energy.rs`、MPC 成本函数 | 能源优化场景单测/对比；不降低出水约束 |
| B1-P3 | P1 | BSM2-Python / EXPOsan | BSM2P（mASM2d + ADM1p）与能耗模型在 Rust 中实现并与 B1-E1 合并验收 | 同上 | 与 B1-E1 同一套门控 |
| B1-W1 | P1 | wwtmodels `perf_plant_bsm2.m` | 官方 609 天动态进水/污泥序列读取（外部可配置导入，不入公开仓；支持压缩分片/哈希校验），跑 245–609 d 55 周评价窗口 | `service/src/bsm2_dynamic.rs`、CLI/API 场景 | 导入 fixture 校验、时间窗统计与官方字段一一对应；缺失数据明确报错 |
| B1-W2 | P1 | wwtmodels `perf_risk_bsm2.m` + `risk_calculation/*.fis` | 实现通用 Mamdani 模糊推理引擎（tri/trap MF、min/max、centroid）与可解释风险模块：N 缺乏膨胀、低 DO 膨胀、低 F/M 膨胀、高 RBOM 浮渣/浮沫、起泥 risk、overall_Risk；3 日平滑/最长严重段统计、平均风险/占比；不复制 `.fis` 文件进仓，按公开规则用 Rust 数据配置重建 | `service/src/fuzzy.rs`、`service/src/bsm2_risk.rs`、benchmark/UI | 通用 FIS 引擎单测 + 6 类风险曲线/阈值测试；与独立 Python/MATLAB 网格 oracle 对齐；风险摘要进报告/API |
| B1-W3 | P2 | wwtmodels `perf_risk_bsm2.m` | 官方风险字段与 95 分位/违规字段的导出格式兼容（CSV/JSON schema），并接入前端展示 | API、UI bench/资产页 | 导出字段一致性测试；页面截图验收 |
| B1-W4 | P2 | wwtmodels | 动态 55 周评价和风险摘要的 UI 可视化（时间序列/95 分位线/告警热区） | `web/src/app.js`、`app.css` | 真实截图桌面/移动端验收 0 error |
| B1-T1 | P1 | WaterTAP `scale_system` / `CustomScalerBase` | 参数/变量自动缩放与 Jacobian 条件数诊断；接入标定/MPC 前置诊断，输出条件数与建议缩放因子 | `calibration.rs`、`mpc.rs`、`standards.rs` | 条件数对照测试（构造矩阵 oracle）；BSM2/标定回归通过；新增诊断输出 |
| B1-T2 | P2 | WaterTAP `WaterTAPCosting` | TEA 明细化：逐设备 capex 拆分、年化资本/OPEX/电耗/维护/LCOW 分解报表，并接入 API/UI | `bsm2_tea.rs`、API、UI | 明细求和等于现有 5 行总值；单测/截图验收 |
| B1-T3 | P1 | WaterTAP `BSM2_P_extension.py` / `electroNP` | 与 B1-E1 合并实现 BSM2P；增加 electroNP/P 回收单元（电化学除磷/回收）配置、成本与出水影响 | `bsm2_plant.rs`、`bsm2_tea.rs` | P 回收物料平衡、成本/能耗与参考趋势对照；基准报告门控 |
| B1-T4 | P3 | WaterTAP 膜法/RO/NF/ED/MD/IX/消毒等 | 域外水处理单元扩展研究：仅在产品需要“再生水/海水淡化”模块时另开项目；当前不混入污水厂主链路 | 评估文档 | 明确不采纳结论已记录，不复制代码、不增加依赖 |
| B1-WT | P1 | EXPOsan / WaterTAP / wwtmodels | 统一 BSM2 全厂基准的版本化证据：恒定态 + 动态 55 周 + 风险 + TEA 一页汇总 | `benchmarks.rs`、docs | `bsm2-full-plant` 与动态/风险/成本报告全过；文档/截图同步 |

### Batch 2 — 数值求解器（先做 spike 再替换）

| ID | 优先级 | 参考来源 | 要补齐/优化的能力 | 落点 | 验收标准 |
|---|---|---|---|---|---|
| B2-N1 | P1 | diffsol / SUNDIALS / procr | 逐仓克隆、许可证核对、功能测绘；与现有 Rust 固定步长积分器做刚性 ODE/DAE spike（精度-步数-耗时-质量守恒） | `docs/reference/solvers.md`、临时 benchmark | 基准表、许可证记录、是否替换明确结论 |
| B2-N2 | P1 | diffsol / SUNDIALS | 引入/自研自适应步长、误差控制、事件与代数约束（DTE/DAE）到 ASM2d/ADM1/全厂；保留现有求解器作为回退 | `aquapilot-engine/src/sim.rs`、`adm1.rs`、`asm2d_plant.rs` | BSM1/BSM2/QSDsan/ADM1 oracle 全回归；刚性场景精度/耗时改善或持平；求解器可选配置 |
| B2-N3 | P2 | procr | 对照过程/参数灵敏度与并行批处理能力，接入批量研究/标定 | `study.rs`、`calibration.rs`、worker | 批量吞吐不降级；并发/幂等测试通过 |

### Batch 3 — 控制、状态估计与标定

| ID | 优先级 | 参考来源 | 要补齐/优化的能力 | 落点 | 验收标准 |
|---|---|---|---|---|---|
| B3-C1 | P1 | do-mpc / acados | 克隆、许可证测绘；对照 MPC 约束、鲁棒多情景、QP 结构，与现有 MPC 做性能/约束满足对比 | `mpc.rs`、`docs/reference/control.md` | 基准对比报告；不引入 Python 运行时；保留现有 Rust 求解器回退 |
| B3-C2 | P1 | acados / do-mpc | 增强鲁棒/多情景 MPC：扰动情景、软约束、终端约束、计算时间上限；可选出厂参数 | `mpc.rs` | 故障/扰动场景闭环测试；约束违反率、cost 改善；24–72 h 滚动回归 |
| B3-C3 | P2 | IDAES | DAE 代数约束与初始化流程对照；改进状态估计/标定的约束处理 | `estimation.rs`、`calibration.rs` | 约束测试与初始化回归 |
| B3-C4 | P1 | pyPESTO | 对标 profile likelihood/MCMC 参数不确定性：后验区间、profile 置信区间、收敛诊断；接入标定报告/API | `calibration.rs`、UI | 参数可辨识性测试；置信区间与独立 oracle 对比；报告输出 |
| B3-C5 | P2 | pyPESTO / IDAES | 估计器增强（约束 MHE/多噪声模型/传感器故障联合估计） | `estimation.rs` | 故障注入回归；EKF 现有能力不回归 |

### Batch 4 — ML 实验室与 MLOps

| ID | 优先级 | 参考来源 | 要补齐/优化的能力 | 落点 | 验收标准 |
|---|---|---|---|---|---|
| B4-M1 | P1 | MLflow / DVC / Optuna / scikit-learn / Evidently / MLRun | 克隆/核对许可证；形成 ML 能力覆盖矩阵（已有 vs 缺） | `docs/reference/mlops.md` | 每项有采纳/不采纳结论与落点 |
| B4-M2 | P1 | scikit-learn / MLflow | K 折/分层/时间序列交叉验证与重复随机种子；统一指标汇总和置信区间 | `ml.rs` | 单测与 UI 训练报告；与 sklearn 计算结果 oracle 对照 |
| B4-M3 | P1 | Optuna | 超参搜索（随机/TPE、剪枝、早停）与试验记录；选择最优模型回注册表 | `ml.rs`、workflow | 搜索可复现、最佳 trial 记录、剪枝生效；耗时上限 |
| B4-M4 | P1 | Evidently | 特征/预测漂移检测（PSI/KS/均值漂移）与告警报告；按训练集基线对比 | `ml.rs`、API/UI | 漂移/稳定数据集测试；报告展示 |
| B4-M5 | P2 | MLflow / DVC | 数据集哈希、模型 alias/lineage（父实验/数据版本/特征 schema）、可追溯注册表 | `ml.rs`、store | lineage 查询 API 测试；UI 截图 |
| B4-M6 | P2 | MLflow / scikit-learn | 自动预处理流水线（缺失/标准化/编码）、特征重要性、模型卡（模型卡 JSON/Markdown） | `ml.rs` | 端到端训练/推理测试；模型卡字段完整 |

### Batch 5 — DAG 编排与节点编辑器 UX

| ID | 优先级 | 参考来源 | 要补齐/优化的能力 | 落点 | 验收标准 |
|---|---|---|---|---|---|
| B5-D1 | P1 | Dagster / Prefect / Temporal | 节点重试、超时、退避、缓存/幂等与失败恢复（resume） | `workflow.rs`、worker | 失败注入测试：超时/重试/缓存命中/恢复 |
| B5-D2 | P1 | Dagster / Kestra | 节点 typed ports 校验、运行前校验、部分重跑、运行历史版本化 | `workflow.rs`、API/UI | 非法连接拒绝；部分重跑结果正确；单测 |
| B5-D3 | P2 | Prefect / Kestra | 定时触发、backfill、手动调度与运行状态通知 | `workflow.rs`、cron | 调度/回填单测；不重复执行 |
| B5-D4 | P1 | React Flow / Rete.js / n8n / Node-RED | 右侧参数面板 + 画布拖拽/缩放/框选/撤销重做/状态徽标（保持离线 Cytoscape.js，不换框架） | `web/src/app.js`、`app.css` | 交互真实截图桌面/移动端；键盘/焦点/无溢出 |
| B5-D5 | P2 | n8n / Dagster | DAG 模板导入导出、版本对比、校验报告 | `workflow.rs`、UI | 往返导出导入等价；版本对比测试 |

### Batch 6 — 工业网关、SCADA 与数字孪生

| ID | 优先级 | 参考来源 | 要补齐/优化的能力 | 落点 | 验收标准 |
|---|---|---|---|---|---|
| B6-I1 | P1 | FUXA | 组态图元、报警列表/确认/抑制、趋势图与历史回看；复用现有工业页签 | `web/src/app.js`、`app.css`、`industrial.rs` | 真实截图+交互验收；报警状态机测试 |
| B6-I2 | P1 | Eclipse BaSyx / Ditto | AAS 资产模型导出/导入（Asset Administration Shell submodels）与设备—资产—测点映射；对标 Ditto digital twin JSON | `assets.rs`、`standards.rs` | AAS JSON schema 校验；API/导出测试 |
| B6-I3 | P2 | Node-RED / DWSIM | 流程节点连接器/数据转发规则（MQTT topic 映射、Webhook/OPC UA browse/subscription）与 DWSIM/工艺交换接口评估 | `gateway.rs`、`opcua.rs` | 回环集成测试；安全边界/审计不回归 |
| B6-I4 | P1 | SWaT/WADI（公开研究数据） | 异常检测验证：数据切片/注入场景、模型评估指标（precision/recall/F1/延迟） | `analysis.rs`、ML/工业页 | 公开数据导入与指标测试；不把大数据集提交公开仓 |
| B6-I5 | P2 | FUXA / Ditto | 统一工业告警—资产—控制联锁：告警定位到设备、维护工单联动、ESD 状态回读 | `assets.rs`、`gateway.rs`、UI | 端到端场景测试 + 截图 |

### Batch 7 — 3D 与可视化表现

| ID | 优先级 | 参考来源 | 要补齐/优化的能力 | 落点 | 验收标准 |
|---|---|---|---|---|---|
| B7-V1 | P1 | DWSIM 3D / Three.js | 设备—流程数据联动：实时液位、泵/阀状态、进出流颜色/粒子、仪表数值到 3D 场景 | `web/src/scene3d.js`、`app.js` | 数据变化驱动视觉变化；真实截图对比 |
| B7-V2 | P1 | WeasTop/工业组态参考 | 告警空间定位：3D 高亮设备、视角飞行定位、告警列表点击联动 | `scene3d.js`、`app.js` | 告警触发→点击→相机/高亮测试 + 截图 |
| B7-V3 | P2 | Three.js 示例 | 3D 导览：预设视点/自动巡游/暂停、移动端手势适配 | `scene3d.js`、`app.css` | 桌面/移动端截图与交互验收 |
| B7-V4 | P2 | Three.js / cannon-es | 动态物理细节：液位波动、阀门开度、管流粒子与性能档位自适应；低端降级可用 | `scene3d.js`、`app.js` | 画质档位/帧率守护回归；截图低/高/极致档 |

### 跨批次交付与验证（每个版本必须满足）

| ID | 要求 | 验收 |
|---|---|---|
| X1 | 真实代码/API/UI 落点 + 单测；禁止占位/假数据冒充 | 相关测试数、oracle 证据 |
| X2 | `cargo fmt --check`、`clippy -D warnings`、`cargo test --workspace --locked`、`web/build.py --check` | 全绿，测试数字写进版本文档 |
| X3 | 真实浏览器截图（桌面 1600×1000 + 移动端 390×844），检查 0 console error、无横向溢出、无遮挡/裁切 | 截图保存 `docs/screenshots/` 并随回复展示；发现问题先修再重截 |
| X4 | 版本号、CHANGELOG、V2-vX.Y.Z.md、README 链接、CITATION、metrics 同步；每个版本独立 commit | git log 可追溯，三端 GitHub/Gitee/GitCode 推送成功 |
| X5 | 参考仓只读在 `../aquapilot-refs/`；公开仓不放参考源码/凭据/大体积原始数据 | `git status` 干净，仓库检查通过 |
| X6 | 覆盖矩阵/进度表/对照笔记同步；未做项写边界不虚报 | `docs/reference/*` 更新 |

## 7. 自主执行队列（后续按此顺序推进，无需用户重复说“继续”）

> 原则：每一版只攻一个清晰主题（或同主题的紧密子项），完成代码、测试、真实截图、文档、三端推送后再进入下一项；若遇到需要用户提供账号/凭据/线上部署权限的阻塞，只停该子项并在计划书标记，不阻塞其余可做项。

| 版本 | 主题 | 对应条目 | 完成定义 |
|---|---|---|---|
| v0.2.44 | 官方 BSM2 风险模块 I：通用 Mamdani 模糊引擎 + 风险输入指标（F/M、SRT、BOD5/N、Ss/Xs、DO、SNO）+ N 缺乏/低 DO/低 F/M/foaming/rising 风险曲线 + 60d series 风险摘要 | B1-W2 | 引擎单测/oracle + 风险测试 + 报告行 + 截图 |
| v0.2.45 | 官方 BSM2 动态评价 II：609 d 动态进水导入器 + 55 周评价窗口（245–609 d）与 95 分位/违规/风险完整摘要；必要时压缩分片外部 fixture | B1-E3, B1-W1, B1-W2, B1-P1, B1-W3, B1-W4 | 609 d 跑通；55 周报告与官方公式一致；截图/API/导出 |
| v0.2.46 | WaterTAP TEA 明细 + scaling/条件数诊断 | B1-T1, B1-T2 | 细化 TEA 分解与 scaling 诊断输出、测试、截图 |
| v0.2.47 | BSM2P 磷回收：ADM1p + mASM2d + 全厂/electroNP 对照 | B1-E1, B1-E2, B1-T3, B1-P3, B1-P2 | P 账/全厂门控；参考对照；截图 |
| v0.2.48 ✅ | QSDsan P2 收口：S_N2 显式状态、AnaerobicCSTR 变体（固定顶空/水蒸气/retain/pH_ctrl/algebraic_h2）、统一过程接口 | B1-Q1, B1-Q2, B1-Q3 | QSDsan oracle 不回归；新增 8 个变体/trait 测试，workspace 362 passed |
| v0.2.49 ✅ | Batch 2 数值求解器 spike（diffsol/SUNDIALS/procr）：克隆/许可证核对 + RK45 自适应 spike（124 步 vs 24000 步） | B2-N1 | 基准报告 + 采纳结论写入 `docs/reference/solvers.md`；未改生产路径 |
| v0.2.50 ◐ | 自适应求解器接入：ASM1 可选 RK45（23×精度）+ 并行批量 runner；ADM1/全厂刚性隐式与 study worker 并行待后续 | B2-N2（ASM1）, B2-N3（引擎层） | engine 12 测试；固定/并行/自适应全回归通过 |
| v0.2.51 ◐ | B3-C4 完成：profile likelihood + Laplace MCMC 诊断 + 标定报告/API/UI；MPC 已有鲁棒情景/软约束/5s 时间上限，`control.md` 对照与终端约束待补 | B3-C4（完成）; B3-C1/C2（已有实现待补文档/终端项） | uncertainty 3 单测 + 标定恢复断言；workspace 369 passed |
| v0.2.52 | Batch 3 收尾：IDAES 约束/初始化 + 估计器增强 | B3-C3, B3-C5 | 故障注入/回归 |
| v0.2.53 | Batch 4 ML：CV + 超参搜索/剪枝 | B4-M1, B4-M2, B4-M3 | 可复现实验 + UI/API |
| v0.2.54 | Batch 4 收尾：漂移/lineage/特征流水线/模型卡 | B4-M4, B4-M5, B4-M6 | 漂移/lineage 测试 + 截图 |
| v0.2.55 | Batch 5 DAG：重试/超时/缓存/typed ports/部分重跑 | B5-D1, B5-D2 | 失败注入/恢复测试 |
| v0.2.56 | Batch 5 收尾：参数面板/画布 UX/调度/模板 | B5-D3, B5-D4, B5-D5 | 桌面/移动端截图 + 交互验收 |
| v0.2.57 | Batch 6 工业：组态/报警/趋势 + AAS 资产模型 | B6-I1, B6-I2 | 截图 + schema/状态机测试 |
| v0.2.58 | Batch 6 收尾：连接器/异常检测/告警联动 | B6-I3, B6-I4, B6-I5 | 回环/端到端 + 截图 |
| v0.2.59 | Batch 7 3D：数据联动 + 告警空间定位 | B7-V1, B7-V2 | 联动/定位截图 |
| v0.2.60 | Batch 7 收尾：3D 导览 + 动态物理细节 + 全量验收 | B7-V3, B7-V4 | 全界面/全档位截图；全仓回归 |
| 后续 | release 二进制重建、版本 tag、公网/预发部署与线上回读验收（按项目部署规则执行，涉及线上环境先读 INFRA-OPS-NOTICE） | X4 延伸 | 线上版本可见、健康检查、公网截图 |

## 8. 完成判定与不采纳边界

- 一个条目只有同时具备：Rust 实现（或公开 API/UI 落点）、单元/oracle/端到端测试、真实截图（如涉及 UI）、文档与三端推送，才算 `完成`。
- QSDsan 的 `S_N2` 用气相 N 账本等价不意味着不做 B1-Q1；B1-Q1 是可选显式状态增强，仍保留在队列中。
- WaterTAP 的膜法/RO/NF/ED/MD/IX 等属于“域外水处理扩展”，不阻塞污水厂主线；只有用户明确要求扩展再生水/海淡域时才立项。
- 官方 BSM 发布包/20 MB 动态数据不提交公开仓，只以外部 fixture/压缩包/哈希校验方式提供导入；许可证/协议边界继续遵守。
- 任何无法在当前环境完成的验证，必须写明原因和已实际验证的范围，不能把“未跑”写成“通过”。
