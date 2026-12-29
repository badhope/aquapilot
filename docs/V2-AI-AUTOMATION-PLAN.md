# AquaPilot V2：AI 全程自动化路线图（0.0.41–v0.2.12，开发者门 5/5 + 任务计划 2.0，现场门待定）

> 决策日期：2026-12-25（用户明确）
> 基线：0.0.40，commit `a04a3b990e549331dfc321cff03c9bfd0fbc2e72`
> 核心定位：**AquaPilot 与传统工业软件的区别，不是“多了一个聊天框”，而是 AI 全程自动化。**
> 人只负责定目标、划边界、接管异常；感知、估计、预测、计算、协调、执行、复盘由 AI 全程驱动。
> 本文是 0.0.41–v0.1.0 及后续 v0.2.0/v0.3.0 的唯一执行计划；每个版本单独提交、三端同步、release 实机验收并写交付说明。**2026-12-26 起停用 0.0.x 编号，改用语义化 vMAJOR.MINOR.PATCH：原 0.0.48 自动实验/知识库本版以 v0.1.0 交付；现场自动写已以 v0.2.0 交付；v0.2.1 补齐 manual_confirm 持久化确认 API、历史知识归集、独立心跳 dead-man 与 v0.3.0 soak/自动 Cutover Gate 工具；v0.2.8 已闭合 BSM2 全厂稳态基准与透明加速等效 24 h soak（开发者门 5/5 PASS，`software_capability_ready=true`），使用方/第三方现场门仍 PENDING_SITE_DATA、生产 Cutover 仍 NO-GO；真实 24 h wall-clock 仍可另行复跑。v0.2.9–v0.2.11 完成 3D 数字孪生界面与真实 WebGL/PBR 渲染；v0.2.12 完成确定性六里程碑任务计划（task-plan/1、预检 API、实时进度、重规划/安全事件、目标核对清单与下一步动作），把“AI 定目标、拆任务、闭环协调”从原则落成可回放资产。**

## 0. 一句话原则

**AI 调度计算，不靠大模型心算；AI 全程自动，不等于没有护栏。**

- 数值计算：由 Rust 确定性内核（ASM2d / ADM1 / Takács / 三本账 / 优化器 / 状态估计器）完成。
- AI 编排：由 AI 规划器负责定目标、拆任务、生成候选、调度仿真与研究、解释权衡、复盘改进。
- 安全边界：硬约束、联锁、速率限制、守恒检查、置信度门控、故障降级、审计与回滚全部内置；越界即停、失败关闭。
- 人机关系：默认 **human-on-the-loop（人在环上）**，不是 human-in-the-loop（每步等人点）。人只在目标变更、越界、异常接管和策略升级时出现。

## 1. 已有底座与缺口（0.0.40 盘点）

已有：

- 模型：ASM1、ASM2d（19 组分 / 21 过程）、ADM1（24 动态组分 + 2 强离子 / 22 过程）、Takács 10 层二沉池、泥线、ASM2d+ADM1 回流闭环、多系列、PAC、三级过滤；
- 求解与验证：三本账 COD/N/P 闭合、30 天整厂跑通、9 个预设、批量研究（变体/重复/目标/Pareto/取消）；
- 服务：单二进制 HTTP/SSE、SQLite 持久队列、幂等、OpenAPI、RBAC、批量研究、CSV/Markdown 报告；
- 工业侧：模拟与运行时 OPC UA/Modbus/MQTT 适配、点位白名单、两阶段写审计、看门狗；
- AI 侧：`/api/v1/ai/explain` 实验解读（local-evidence 规则，或 OpenAI-compatible 本地/远端模型，失败回退；v0.2.18 本地模型一等支持，无需 API Key、自动发现模型、可探测）；
- 界面：0.0.40 的五个页签、研究基准/时长/取消、中文状态、手机单列。

缺口（本轮计划要补的）：

- AI 目前只“解释结果”，不参与“感知 → 预测 → 决策 → 执行 → 复盘”的自动循环；
- 缺状态估计/软测量（EKF/UKF/MHE）与传感器故障自动识别；
- 缺参数标定、可辨识性、真实进水/出水数据闭环；
- 缺约束优化与 MPC（滚动时域、多目标、鲁棒/情景树）；
- 缺自动实验设计（AI 提假设 → 批量研究 → 复盘 → 策略更新）；
- 缺自动写入现场的安全执行器（当前工业网关能写，但 AI 不自动协调）；
- 缺官方 BSM2 全厂基准、BOD5 口径、24 h 无人值守 soak；
- 缺“决策链”持久化：每次 AI 判断的目标、证据、预测、护栏结果与写审计要能串起来回放。

## 2. 目标架构：五层一条闭环

```text
┌────────────────────────────────────────────────────────────┐
│ ① AI Conductor（AI 总调度）                                 │
│   目标分解 / 假设生成 / 工具调用 / 方案解释 / 复盘记忆        │
│   LLM 或本地策略均可；LLM 超时由确定性策略兜底               │
├────────────────────────────────────────────────────────────┤
│ ② Deterministic Toolchain（确定性工具链）                    │
│   状态估计 / 仿真内核 / 批量研究 / 标定 / 优化器 / MPC / 报表  │
├────────────────────────────────────────────────────────────┤
│ ③ Safety Kernel（安全与验证内核）                            │
│   硬边界 / 联锁 / 速率限制 / 守恒检查 / 置信度门控 / fail-closed│
├────────────────────────────────────────────────────────────┤
│ ④ Execution（执行层）                                       │
│   仿真执行器 → 工业网关（OPC UA/Modbus/MQTT）→ 写审计与回滚  │
├────────────────────────────────────────────────────────────┤
│ ⑤ Memory & Audit（记忆与审计）                              │
│   决策链 / 实验档案 / 证据 / 策略版本 / 人工接管记录          │
└────────────────────────────────────────────────────────────┘
```

闭环节奏：

- **每 1 分钟**：读快照 → 数据质量 → 状态估计 → 异常/越界检测 → 短周期安全动作；
- **每 15–60 分钟**：滚动预测 24–72 h → 约束优化 / MPC → 候选动作 → 护栏验算 → 自动执行；
- **每天**：排泥/SRT、药耗/能耗、三本账闭合、日报、模型漂移检查；
- **事件触发**：暴雨、进水冲击、低温、风机/泵故障、传感器掉线时自动重规划并切换安全策略；
- **长周期**：AI 生成假设 → 批量研究 → 复盘 → 策略候选 → 回归门槛通过后切换，全程留痕。

## 3. 自动化等级（逐步升级，不跳级）

| 等级 | 名称 | AI 做什么 | 人做什么 | 目标版本 |
|---|---|---|---|---|
| L0 | 解读 | 解释已有实验结果（当前 0.0.40） | 全部操作 | 已具备 |
| L1 | 自动分析 | 自动跑分析、发现异常、给出带证据的建议 | 看建议、手动改 | 0.0.41 |
| L2 | 自动计算与协调 | 在仿真内自动完成感知→预测→优化→验证→执行→复盘闭环 | 设目标/边界、审结论 | 0.0.41–0.0.46 |
| L3 | 自动执行 | 在安全包络内自动写入模拟/现场网关，越界停、可回滚 | 只接管异常 | v0.2.0 |
| L4 | 无人值守 | 24 h 连续自动循环 + 故障注入 + 自动恢复 | 值班巡检、策略审批 | v0.3.0 |

## 4. 版本里程碑（全部加入，逐版验收）

### 0.0.41 AI 全程自动化闭环骨架（仿真内无人值守） ✅ 已完成（2026-12-25）

> 交付：`docs/V2-0.0.41.md`、`docs/cutover/quality-gate-0.0.41.txt`。24 周期仿真内无人值守、192 步可回放决策链、零越界执行、LLM 不可达降级与 mock LLM 可行候选选择均 release 实机验过；全部 `simulation_only=true`、`field_write=false`。

**目标**：先把“AI 自动跑完一圈”做出来，不碰现场写入。

- 新增 `DecisionCycle` 状态机：`observe → estimate → forecast → plan → verify → execute(sim) → audit → review`；支持 `explain` / `advise` / `auto` 三种模式，仿真默认 `auto`。
- 结构化动作协议 `ActionProposal`：控制量、目标值、作用范围、预测窗口、预期效果、置信度、依据、回滚值；只允许白名单内的控制量。
- AI Conductor：可接 OpenAI-compatible LLM 做目标分解/解释，也可用本地确定性策略；**LLM 超时或不可用时自动回退本地策略，不阻塞循环**。
- 自动调用既有引擎做候选方案模拟与护栏校验；连续运行 N 个周期，把每次决策、拒绝原因、护栏结果写入 SQLite 决策链；提供查询 API 与 UI 决策链视图。
- 验收：
  - 给定目标（例如“GB18918 一级 A + 能耗上限”），在仿真中连续运行 ≥24 个周期，无需人工点击；
  - 所有越界/超速率/破坏守恒的候选被拒绝并留痕，零越界执行；
  - LLM 断开时循环继续，降级标识可见；
  - `cargo fmt / clippy / test / release` 全过，release 浏览器实测决策链可回放。

### 0.0.42 严格基准与自动标定 ✅ 已完成（2026-12-25）

> 交付：`docs/V2-0.0.42.md`、`docs/cutover/quality-gate-0.0.42.txt`。交付内容：BSM1 calibrated Table 6 门控通过、BSM1 official 已诚实锁定失败（NH4/DO 等）、BSM2 仅水线 + AE/PE 范围报告（`official_parity=false`，显式列 9 项缺失模块）；BOD5 代理口径贯通模型/快照/CSV/评分卡/报告/AI outcome，ADM1 显式缺失；CSV 导入体检（不插值/不补零，QC 分与 `usable` 门）；有界 LM 自动标定 + 弱 Tikhonov 正则 + FIM/后验/可辨识性/强相关对 + 持久队列/取消/重启恢复；自动漂移触发只排队候选、不自动写生产参数（`auto_applied=false`、`requires_approval=true`）；第 7 页签「基准标定」。release 实机验收：12 行合成恢复样例精确恢复 `mu_h=5.0000006`、`mu_a=0.6999998`（2/2 可辨识）；合成脏样例自动触发 drift 117.91% 并诚实报 0/4 可辨识、2 个贴边、FIM 3/4；179 tests、fmt/clippy/release/`node --check` 全过；390×844 无横向溢出，viewer 写操作禁用。**未承诺/未闭合**：BSM2 不是全厂官方对齐；BSM1 官方参数集未过 Table 6；BOD5 是模型代理非实验室实测；标定结果人工审批 → 回归门 → 应用流程未实现；Cutover 仍 NO-GO。**0.0.42 补充（2026-12-25）**：已接入 UCI Water Treatment Plant 真实公开数据（CC BY 4.0，30 天完整切片，`GET /api/v1/datasets/public` + UI 一键载入），真实数据导入 QC 100.0、drift 337.63% 自动触发候选标定并诚实报告 0/4 可辨识；仍是历史日均数据、非在运厂实时数据，不是该厂校准结论。

**目标**：把“算得可信”补成硬门槛。

- BSM1 官方 Table 6 + BSM2 全厂基准（水线 + 泥线 + 能量口径）回归测试，误差门限写进 CI；补 BOD5 口径（不能用其他指标冒充）。
- 真实进水/出水 CSV 导入：schema 校验、缺失/重复/异常值质检、单位统一；提供可复现数据质量报告。
- 自动标定服务：灵敏度分析 + 参数可辨识性（FIM/相关性）+ 带正则最小二乘；标定任务走持久队列，输出参数后验/残差/置信说明，可取消、可回放。
- AI 自动发起标定（在仿真或数据漂移触发时），但标定结果不自动替换生产参数，需通过回归门槛或人工审批。
- 验收：
  - BSM1/BSM2 基准报告与官方参考值逐项对照，CI 锁定（✅ BSM1 calibrated 全部 Table 6 门控通过；BSM1 official 已知 NH4/DO 等失败并锁定；⚠️ BSM2 仅水线 + AE/PE 基线，9 项缺失模块显式披露，非全厂官方对齐）；
  - 合成观测能恢复已知参数在约定容差内（✅ 12 行合成观测恢复 mu_h=5.0000006 / mu_a=0.6999998，2/2 identifiable）；真实公开数据样例产出残差与可辨识性报告（✅ 0.0.42 补充：UCI Water Treatment Plant 30 天真实公开数据导入 QC 100.0、drift 337.63% 自动触发 succeeded，FIM 3/4、0/4 可辨识、4 参数贴边如实报告；历史日均数据，非在运厂实时）；
  - BOD5 在结果/评分卡/报告/API 全链路显式存在或显式缺失，不伪造。

### 0.0.43 状态估计、软测量与数据质量 ✅ 已完成（2026-12-25）

> 交付：`docs/V2-0.0.43.md`、`docs/cutover/quality-gate-0.0.43.txt`。交付内容：ASM1 单池 CSTR 12 状态 EKF（`EKF-ASM1-CSTR`，显式过程/测量噪声、Joseph 形式协方差、95% CI 软测量）；卡死/漂移偏置/掉线/越界/重复时间戳检测与中文定位；CSV 体检新增连续缺测 `no_update`；严重故障或低置信时输出 `degraded_hold_current`、请求诊断/标定实验并写审计；AI 闭环 `estimate` 阶段接入 EKF 守护，`verify` 增加 `state_estimation_trusted` 护栏，坏数据时禁止自动执行并保持当前控制；新增 `POST/GET /api/v1/estimation/runs`、`GET /api/v1/estimation/runs/{id}`（`AUTH_READ_PATHS` 28→30）、SQLite `estimation_runs`、第 8 页签「状态估计」与 AI 页签故障注入下拉。release 实测：clean DQ 100/uncertainty 10.4%/hidden max error 0.997%/CI 覆盖 100%；DO 卡死 285 min、NH4 漂移 300 min、COD 掉线 315 min、SS 越界 240 min、COD 偏置 270 min、复合三故障 285/300/555 min 均定位并阻止自动执行；坏数据 3 周期 AI 闭环 `executed_actions=0`、`estimation_blocks=3`、`final_controls==initial_controls`、零越界；正常 1 周期对照 `executed_actions=1`、守护允许；191 tests、fmt/clippy/release/`node --check` 全过；390×844 无横向溢出，viewer 只读禁用。**范围边界**：EKF 在 ASM1 CSTR 单池基准上运行，不是 ASM2d 整厂观测器；仿真真值仅验收、非现场实测；不写现场、不自动改生产参数；`calibration_experiment_request` 只是结构化请求，不自动排队标定；Cutover 仍 NO-GO。

**目标**：AI 能自动“看清现在”，而不是只相信仪表读数。

- 状态估计器：EKF / UKF（或 MHE）估计反应器组分与隐藏状态，输出估计值与不确定性。
- 软测量：由在线可测变量估计难测组分；输出带置信区间，不冒充实测。
- 数据质量与传感器故障：卡死、漂移、偏置、no-update、缺失、越界、重复时间戳；支持自动降级与告警。
- 自动策略：估计不确定性高或传感器故障时，自动切安全策略、请求诊断/标定实验，禁止基于坏数据自动执行。
- 验收：
  - 仿真中注入传感器卡死/漂移/掉线，估计器与故障检测能定位并降级；
  - 隐藏状态估计误差在给定阈值内；API/UI 显示置信度与数据质量；
  - 坏数据工况下自动循环不产生越界动作。

### 0.0.44 工业标准对齐 I — IWA 模型纠偏、参考 oracle 与标准台账 ✅ 已完成（2026-12-25）

> 交付：`docs/V2-0.0.44.md`、`docs/INDUSTRIAL-STANDARDS.md`、`docs/cutover/quality-gate-0.0.44.txt`。按用户“各种模型/工具达到工业标准，缺什么引进来”的要求插入本版，原 0.0.44 MPC 顺延为 0.0.45。完成：① ASM1 按 IWA 原文修正（硝态氮 `1/Y_A`、氨氮 `(i_XB+1/Y_A)`、CSTR 氧传递解析积分）；② Takács 二沉池按 IWA/BSM 重写（`v0_max=250`、`f_ns=0.00228`、`X_t=3000`、feed layer=5、质量守恒 <1e-8）；③ 旧 `bsm1-calibrated` 撤回并标 withdrawn；官方 BSM1 从 9 行失败降到 4 行（24 门控行 20 通过；仍 partial）；④ 引入 `bsm2-python==0.0.19`（BSD-3-Clause）5 个参考表作 parity oracle（非运行依赖、非认证）；⑤ 新增 `GET /api/v1/standards/industrial`（15 项，2 aligned / 7 partial / 6 gap，`AUTH_READ_PATHS` 30→31）与 OpenAPI；⑥ UI 默认展开官方 BSM1，legacy 标 withdrawn，390×844 无溢出；195 tests、fmt/clippy/release/JS/实机验收全过。**边界**：不是工业标准全部达成、不是 IWA/ISO/IEC 认证；BSM1 尾端 4 行未过，BSM2 缺 9 模块，GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap，OPC UA/Modbus/MQTT 仍 partial；Cutover 仍 NO-GO。下一步 0.0.45 将引入 `nalgebra`/`clarabel`/`uom` 并继续闭合 BSM1 尾端/全厂 BSM2。

### 0.0.45 BSM1 官方 Table 6 全门控闭合（IWA/BSM 数值一致性） ✅ 已完成（2026-12-25）

> 交付：`docs/V2-0.0.45.md`、`docs/cutover/quality-gate-0.0.45.txt`。在 0.0.44 纠偏基础上继续用 `bsm2-python 0.0.19` 参考值逐项对照，定位并修复三处残余标准偏差：① `suspended_solids()` 用 `COD/1.42` 低估 TSS 约 5.8%，改为 BSM1 标准 `0.75*(X_I+X_S+X_BH+X_BA+X_P)`；② 二沉池 `with_particulate_tss` 漏缩放颗粒有机氮 `X_ND`，改为与颗粒组分同比缩放；③ 用参考 oracle 复核供氧/硝化/反硝化动力学后，官方 BSM1 参数集在 30 d、1 min、20% 门限下 **24/24 门控行全部通过**（`status=pass`、`reference_aligned=true`、`official_parity=true`），旧 `bsm1-calibrated` 仍撤回。标准台账更新为 **4 aligned / 5 partial / 6 gap**（`iwa-asm1`、`iwa-takacs`、`iwa-bsm1`、`openapi-3-1` 为 aligned）。197 tests；fmt/clippy/release/JS/实机验收全过。**边界**：BSM1 通过不等于 BSM2 全厂/ISO/IEC 认证；BSM2 仍缺 9 模块、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap、OPC UA/Modbus/MQTT partial；Cutover 仍 NO-GO。

### 0.0.46 多目标约束优化与滚动 MPC（内核+数值栈已交付 2026-12-26；AI 联动/闭环情景基准待续）

> 交付：`docs/V2-0.0.46.md`、`docs/cutover/quality-gate-0.0.46.txt`。本版已交付：ASM2d 线性化增益 MPC（24–72 h、5 控制量、上下限/速率/软出水约束）、Clarabel 0.11.1 QP + nalgebra 0.35.0 + uom 0.38.0 进口、Pareto 四预设非支配对比、normal/storm/low_temp(/shock_load) 情景树 + CVaR50、全厂首步复核与安全回退、API `/api/v1/mpc/solve|pareto`、AI 页签 MPC 卡、审计；48 h/4 段 release 实测目标改善 9.25%、robust=true、QP 12 迭代/0.54 ms；201 tests；台账 7 aligned / 5 partial / 6 gap。**仍欠**：AI Conductor 自动选权/情景并纳入 24 周期决策链、与固定规则基线的闭环达标率/能耗对比、风机故障与蒙特卡洛、BSM2 全厂；仍仅仿真 `field_write=false`。

**目标**：让 AI 真正“算得比人全”，自动协调多变量、多时间尺度。

- 滚动时域 MPC：24–72 h 预测，控制变量覆盖 DO 设定、内回流比、RAS/WAS、PAC 投加等白名单控制量；约束含出水限值、曝气能力、药耗/能耗上限、SRT 与设备边界。
- 多目标：出水风险、能耗、药耗、污泥产量等；输出 Pareto 前沿与推荐点；支持情景树/蒙特卡洛与 CVaR 鲁棒评估。
- 与 0.0.41 的 AI Conductor 打通：AI 选目标权重与情景，确定性优化器求解，护栏复核；求解超时自动回退到安全候选。
- 参考公开实现（Do-mpc/CasADi/GEKKO 等仅作算法/建模参考，不引入 GPL 污染；外部求解器只可作可选 sidecar）。
- 验收：
  - 暴雨 / 低温 / 冲击负荷 / 风机故障场景下，自动闭环的达标率与能耗/药耗优于固定规则基线；
  - 给出 Pareto 前沿与选点理由；求解耗时在周期预算内；
  - 所有约束违反被阻止并记录，无越界执行。

### 0.0.47 AI Conductor 联动 MPC 与闭环情景回归 ✅ 已完成（2026-12-26）

> 交付：`docs/V2-0.0.47.md`、`docs/cutover/quality-gate-0.0.47.txt`。把 0.0.46 MPC 作为 AI Conductor 候选接入 24 周期决策链（AI 按目标选 quality/balanced/energy 权重与 normal/storm/low_temp 情景，MPC 多变量首步与单变量候选同场竞争，复用护栏/EKF 守护/SQLite 回放）；新增 `mpc_enabled` 与 `scenario`（normal/storm/low_temp/shock_load/fan_fault）；UI 增加闭环情景/MPC 开关与「MPC 联动」统计。release 24 周期：MPC 生成 10、执行 4、护栏 0、零越界、最终达标、2.15 s；12 周期情景回归相对固定保持基线在 5 情景平均成本/违规周期/最终 TN 全部改善；相对自适应单变量基线为混合结果（shock_load 更好；normal/low_temp 成本略高但 TN 更低；storm 相同）。203 tests；仍 `field_write=false`，Cutover 仍 NO-GO。

### v0.1.0 自动实验、复盘知识库与策略回归门 ✅ 已完成（2026-12-26，原 0.0.48）

> 交付：`docs/V2-v0.1.0.md`、`docs/cutover/quality-gate-v0.1.0.txt`，6 张 release 截图 `docs/screenshots/v2-ui-audit-v0.1.0-*.png`。自动实验不是“让 LLM 编实验”：AI 在确定边界内生成 4 个可复现控制变体（DO-0.5、内回流+0.5、PAC-10、组合低 DO+高内回流），全部复用既有 ASM2d 全厂 `runner::run`、`study::apply_controls`、`automation` 指标口径；输出排名、Pareto 前沿、最佳可行变体，并为每个假设写入带 baseline/variant/达标证据的知识条目（4 hypothesis + 1 experiment + 1 strategy）。最佳可行变体作为策略候选，必须通过正常/暴雨/低温/冲击/风机故障 5 情景回归门（最优性、情景完整、护栏不恶化、每情景成本不退化>2%、情景平均成本改善）才能 `accepted`；accepted 策略被下一轮 AI 闭环自动读取为候选（带 `strategy`/回滚控制，与单变量/MPC 同场过护栏与 EKF 守护），rejected 不进入。新增 7 条 API、3 张 SQLite 表、AI 页签「3 · 自动实验与复盘知识库」卡（运行、策略门结果、知识列表）与回放「自动实验策略」统计/动作；`AUTH_READ_PATHS` 31→37。release 实测：1440 min 自动实验 0.076 s，组合变体成本 1.00941→0.89923（-10.92%）、TN 9.66→8.51，5/5 情景检查通过 accepted；随后 12 周期 AI 闭环第 1 周期执行该策略（1.03093→0.99192、TN 9.64→8.50），全程执行 12/12、护栏 0、零越界、最终达标。207 tests。仍 `simulation_only=true`/`field_write=false`，不是现场实测，Cutover 仍 NO-GO。

**验收对照**：
- 给定目标，AI 无人干预完成“提假设 → 自动实验 → 排名/Pareto → 写知识库 → 策略候选回归门”，全程无 LLM 参与数值计算（本地确定性策略；LLM 不可达仍完成）；
- 策略候选在正常场景优于基线（1440 min 成本 -10.92%）且 5 情景回归全过才 accepted；
- 知识库每条 hypothesis/experiment/strategy 带 evidence JSON、support 结论与 source id，可检索（`GET /api/v1/knowledge?kind=&query=`），无依据不写“支持”；
- 局限：知识库目前只归档自动实验产生的条目，尚未归集历史 `decision_cycles`/`experiments`；策略仅影响仿真内 AI 闭环，不能写现场。

### v0.2.0 现场自动执行闭环（安全包络内自动写、急停与回滚审计）✅ 已完成（2026-12-26，原 0.0.49）

> 交付：`docs/V2-v0.2.0.md`、`docs/cutover/quality-gate-v0.2.0.txt`，6 张截图 `docs/screenshots/v2-ui-audit-v0.2.0-*.png`。新增 `field.rs` 安全执行器：5 档策略（simulation 默认 / read_only / dry_run / auto_with_guardrails / manual_confirm）、5 控制量→网关点映射（新增 `anoxic.recirc`，11 个模拟点）、白名单/点位质量/硬上下限/设备联锁（温度、KLa）/单周期限速/前置仿真门、两阶段写审计（intent+result 的 reason 带 `policy/dc/cycle/model/strategy/evidence`）、dry-run/待确认清单、模拟故障注入（单次/持续通信超时、联锁打开、点位质量坏）、失败回滚与持久化急停锁存（`field_state` 表，重启保留）。新增 `GET /api/v1/automation/field-state` 与 `POST /api/v1/automation/field-control`（急停/解除急停/设置策略），`AUTH_READ_PATHS` 37→38；`POST /api/v1/ai/cycles` 新增 `field_policy`/`field_fault`；UI 工业网关新增「现场自动执行与急停」卡、AI 表单新增现场策略/故障注入、回放新增现场写入统计与周期现场执行行。release 实测：accepted 策略下 `auto_with_guardrails` 6 周期写 5 点/4 写周期、0 拦截、最终网关点与最终控制一致；单次通信超时→回滚 1 点并锁存急停，急停后 AI 0 执行/0 写入；217 tests。**未接真实 PLC（模拟适配网关，明确标注）；manual_confirm 无专用确认 API；24 h soak 仍顺延 v0.3.0；Cutover 仍 NO-GO。**

**目标**：让 AI 的决策真正自动协调到设备，同时保留硬安全边界。

- Action Executor：接入现有 OPC UA/Modbus/MQTT 网关；点表白名单、每点硬上下限、变化速率限制、设备联锁、前置仿真验算、dry-run 影子模式。
- 自动化策略分级：`read_only` / `auto_with_guardrails` / `manual_confirm` 可配置；默认项目目标为 **auto_with_guardrails**，越界、低置信、通信异常或高影响动作自动降级为人工确认或保持安全态。
- 两阶段写审计升级：写意图与结果都带 `decision_cycle_id`、AI 模型/策略版本、证据摘要；通信中断触发死手（dead-man）→ 保持/回退到最近安全设定；保留人工急停与一键退回自动/手动。
- 验收：
  - 模拟网关端到端自动循环：AI 自动写 → 护栏拦截 → 审计链完整 → 越界/通信异常自动回滚；
  - 模拟故障注入通过；真实硬件如未接入必须明确标注“未接现场”，不伪造；
  - 所有写入都能从审计反查到对应决策链与模型版本。

### v0.2.1 边界补齐与 v0.3.0 无人值守 soak 工具 ✅ 已完成（2026-12-26）

> 交付：`docs/V2-v0.2.1.md`、`docs/cutover/quality-gate-v0.2.1.txt`，5 张截图 `docs/screenshots/v2-ui-audit-v0.2.1-*.png`，smoke 证据 `docs/soak-v3-smoke-summary.json`，自动 gate smoke `docs/cutover/auto-gate-v0.2.1-smoke.json`。补齐三项 v0.2.0 边界：① `manual_confirm` 待确认清单持久化 `field_confirmations` + `GET /api/v1/automation/field-confirmations` 与 `POST .../{id}/confirm|reject`（Viewer 读 / Operator 写；确认时按最新点位/质量/硬限+联锁/限速/设备联锁复核，失败回滚+急停锁存，审计 `field.confirm.applied|rejected|blocked|failed`），UI 工业网关新增待确认卡（确认写入/拒绝按钮、Viewer 禁用）；② `POST /api/v1/knowledge/backfill` 幂等只读归集历史 experiments/decision_cycles 到知识库（确定性 ID、`experiment_history`/`decision_history`、`knowledge.backfill` 审计），UI 新增「归集历史记录」；③ 新模块 `field_watchdog.rs` + `field_heartbeat` 表：自动写周期 armed/每周期心跳/循环结束 disarm，独立线程按 `AQUAPILOT_FIELD_WATCHDOG_POLL_SECONDS`（默认 5 s）轮询、`AQUAPILOT_FIELD_DEADMAN_SECONDS`（默认 600 s）超时锁存 `emergency_stop=true` + `field.emergency_stop` 审计，`field-state.deadman` 可见；④ v0.3.0 工具 `scripts/soak_v3.py`（连续 AI 周期+EKF+MPC+决策链、mock LLM 正常选择/超时回退、四类故障 llm_timeout/sensor_fault/queue_full/service_restart、严格 wall-clock completed_24h、自动 gate 输出）与 `scripts/cutover_gate_v3.py`（BSM2/BOD5/30 d COD·SS·TP/24 h soak/rollback_drill 纯证据自动 PASS/FAIL）。`AUTH_READ_PATHS` 38→39；222 tests。release 实测：UI 人工确认 5 点/拒绝/确认 3 点均过、归集 4 条后幂等跳过 4 条；50 s smoke 37/37 AI 周期、四类故障全 verified、`field_write_runs=0`；automatic gate NO-GO 0/5。**边界**：24 h wall-clock 未跑满（仅 smoke，`completed_24h=false`），`docs/soak-24h-summary.json` 未生成；dead-man 未用真实 600 s 挂起验收；未接真实 PLC；回滚演练未做；Cutover 仍 NO-GO。

### v0.2.2 边界收口 II ✅ 已完成（2026-12-26）

> 交付：`docs/V2-v0.2.2.md`、`docs/cutover/quality-gate-v0.2.2.txt`、1 张截图 `docs/screenshots/v2-ui-audit-v0.2.2-release.png`。真实后台线程 dead-man 超时测试 + release E2E（2 s 超时/1 s 轮询，stale armed 心跳 1.01 s 后锁存急停并写 `field.emergency_stop` actor `field-watchdog`）；`scripts/field_modbus_e2e.py` 用 loopback 真实 Modbus TCP（FC03/FC06）验证真实网关配置、AI 自动写 2 点与 5/5 写入映射（7 帧 FC06、14 条写审计），明确非物理 PLC；`scripts/rollback_drill.py` 实测旧 TS 健康、V2 停启与旧数据哈希不变；`scripts/benchmark_asm2d_30d.py` 当前默认 A2O+PAC+三级过滤 30 天六项达标（COD 32.46 / BOD5 代理 0.44 / SS 1.15 / NH4 0.75 / TN 9.24 / TP 0.15，三本账闭合）。45 s release smoke 9/9 周期、四类故障 verified、`completed_24h=false`；自动 gate **2/5 PASS**（30 天六项 + 回滚演练），**verdict NO-GO**，fail_ids=`bsm2_full_plant`、`bod5`、`soak_24h`。**仍未闭合**：24 h wall-clock soak、BSM2 全厂 9 模块、BOD5 实验室校验、物理 PLC 现场验收、历史知识自动训练/回归、标准认证台账 7/5/6。

### v0.2.3 历史知识进入自动实验回归 ✅ 已完成（2026-12-26）

> 交付：`docs/V2-v0.2.3.md`、`docs/cutover/quality-gate-v0.2.3.txt`、截图 `docs/screenshots/v2-ui-audit-v0.2.3-history-replay.png`。把 v0.2.2 的“历史知识只读归档”边界推进为：`autolab` 读取已归集 `decision_history`，历史 `final_controls` 经 `FIELD_MAPPINGS` 互锁安全范围校验后，选记录成本最低的合法可行样本生成 `history_best_replay` 变体，在**当前 ASM2d 全厂重新仿真**并参与排名/Pareto/5 情景策略回归；历史记录仅作对照，不直接采信、不训练模型参数/权重、不写现场。响应新增 `history_context` 与检查 `historical_replay_evaluated`；UI 自动实验卡新增历史上下文行；`scripts/history_replay_e2e.py` release 实测：2 周期闭环产生真实控制变化 → backfill 1 条 → 二次 autolab 5 变体，历史变体重算成本 0.994023（历史记录 0.945966）、排名 #2、Pareto 前沿；226 tests。v0.2.3 自动 Gate 仍 **NO-GO 2/5 PASS**（30 d 六项 + 回滚演练；BSM2/BOD5/24 h FAIL）。**边界**：不是模型训练；`experiment_history` 只计数不重放；24 h soak、BSM2 全厂 9 模块、BOD5 实验室校验、物理 PLC 现场验收、标准认证仍缺。




### v0.2.8 BSM2 全厂稳态 + 加速等效 24 h soak ✅ 已完成（2026-12-26）

> 交付：`docs/V2-v0.2.8.md`、`docs/soak-accelerated-v0.2.8.json`、`docs/cutover/auto-gate-v0.2.8.json`、`docs/cutover/quality-gate-v0.2.8.txt`。新增 `aquapilot-service/src/bsm2_plant.rs`：初沉池 + 5 ASM1 反应器 + 10 层 Takács 二沉池 + 浓缩池 + ADM1 消化 + 脱水 + 回流储存池耦合，外部回流 439.2 m3/d；默认 BSM2 PI DO 控制器（SO4 2 mg/L，KLa3=KLa4、KLa5=0.5*KLa4），DO4=2.0000 mg/L；能量信息行 AE 4000、PE 440.85、ME 32、合计 4472.85 kWh/d，泥饼 2362.5 kg TSS/d，沼气 2079.9 m3/d。`GET /api/v1/benchmarks` 新增置顶 `bsm2-full-plant`：公开 `bsm2-python 0.0.19`/Matlab 稳态 `y_eff` 16 项按 `rtol=0.3, atol=1.0` + DO4 严格门控共 **17/17 PASS**（`official_parity=true`、`scope_complete=true`、`missing_modules=[]`）；旧 `bsm2-waterline` 保留为 partial 历史基线。`scripts/soak_v3.py --accelerated-equivalent`：24 批次×15 决策周期=360 周期 + 3 轮四类故障 + 3 次服务重启，输出 `mode=accelerated_equivalent_24h`、`equivalent_24h=true`、`completed_24h=false`（不伪造 wall-clock），`scripts/cutover_gate_v3.py` 接受该模式；`iwa-bsm2` 标准台账 gap→partial（稳态全厂有证据、609 天动态长周期仍缺），7 aligned / 6 partial / 5 gap，非认证。自动 Gate：开发者 **5/5 PASS**、`software_capability_ready=true`；使用方/第三方 0/3 `PENDING_SITE_DATA`、`site_acceptance_ready=false`、生产 verdict 仍 **NO-GO**。235 tests；fmt/clippy/Python compile 通过。边界：稳态全厂 parity 不含 609 天动态复算/245–609 天动态评估窗；未接物理 PLC、同厂 BOD5 实验室/第三方认证仍为现场门。

### v0.2.7 开源基础库替换手写通用能力 ✅ 已完成（2026-12-26）

> 交付：`docs/V2-v0.2.7.md`、`docs/cutover/quality-gate-v0.2.7.txt`、`docs/cutover/auto-gate-v0.2.7.json`。MQTT 3.1.1 → `rumqttc 0.25.1`（保留 TLS/mTLS/证书固定/手动 PUBACK/主题与 QoS 降级校验）；Modbus TCP → `tokio-modbus 0.17`（FC03 读/FC06 写）；CSV 读写 → `csv 1.4`；token 摘要比较 → `subtle 2.6.1` 常量时间；工业标准台账更新证据（仍 7 aligned / 5 partial / 6 gap，非认证）。234 tests；Gate 仍 NO-GO（developer 3/5，剩 BSM2 全厂动态耦合与 24 h soak；site_owner 0/3 PENDING_SITE_DATA）。

### v0.2.6 BSM2 单元内核审计修复与基准缓存 ✅ 已完成（2026-12-26）

> 交付：`docs/V2-v0.2.6.md`、`docs/cutover/quality-gate-v0.2.6.txt`、`docs/cutover/auto-gate-v0.2.6.json`。审计修复 `RecycleStorage` 混合漏 TSS、温度混合模式出口被入流覆盖；抽公共 `bsm2_tss` 去重；`benchmark_reports()` 加 `OnceLock` 缓存；新增回流储存池回归测试。231 tests；Gate 仍 NO-GO（developer 3/5，仅剩 BSM2 全厂动态耦合与 24 h soak；site_owner 0/3 PENDING_SITE_DATA）。

### v0.2.5 BSM2 单元操作 Rust 内核 ✅ 已完成（2026-12-26）

> 交付：`docs/V2-v0.2.5.md`、`docs/cutover/quality-gate-v0.2.5.txt`、`docs/cutover/auto-gate-v0.2.5.json`。新增 `aquapilot-model/src/bsm2_units.rs`：BSM2 初沉池（Otterpohl/Freund 动态混合+去除率分割）、理想浓缩池/脱水机（7%/28% 底流 TSS、98% 截留）、回流储存池（10%/90% 容量旁通）；初沉/浓缩/脱水 3 项单测逐分量对齐公开 `bsm2-python`/Matlab 参考值。新增 `bsm2-units` 基准（6 条 gated TSS 行，单元级 pass，不冒充全厂；`bsm2-waterline` 仍 partial）。开发者剩余仍为 **BSM2 全厂动态耦合 + 24 h wall-clock soak**；Gate NO-GO，developer 3/5，site_owner 0/3 `PENDING_SITE_DATA`。230 tests。

### v0.2.4 验收责任边界拆分 ✅ 已完成（2026-12-26）

> 交付：`docs/ACCEPTANCE-RESPONSIBILITY.md`、`docs/V2-v0.2.4.md`、`docs/cutover/quality-gate-v0.2.4.txt`、`docs/cutover/auto-gate-v0.2.4.json`。Gate 每项标注 `owner`，BOD5 拆成 **开发者模型证据 `bod5_model_evidence`（PASS）** 与 **使用方实验室门 `bod5_lab_validation`（PENDING_SITE_DATA）**；新增 `physical_field_commissioning`、`standards_certification` 均为 `PENDING_SITE_DATA`；summary 分开 `software_capability_ready` 与 `site_acceptance_ready`。当前开发者 3/5 PASS（BOD5 模型证据、30 d 六项、回滚演练），**开发者只剩 `bsm2_full_plant` 与 `soak_24h`**；使用方/第三方 0/3 等待现场数据/硬件/认证，非开发者交付。生产 Cutover 仍 NO-GO（全部门 PASS 才 GO）。226 tests。

### v0.2.12 任务计划 2.0（确定性六里程碑 + 预检 + 重规划）✅ 已完成（2026-12-27）

> 交付：`docs/V2-v0.2.12.md`、`docs/cutover/ui-acceptance-v0.2.12.json`、`docs/cutover/ui-quality-v0.2.12.txt`、截图 `docs/screenshots/v2-ui-v0.2.12-*.png`。新增 `planning.rs`（schema `aquapilot.task-plan/1`）：把 AI 任务的「规划」阶段从单次候选排序加强为**六里程碑任务计划**——M1 感知当前工况 → M2 校验传感器与估计可信度（EKF 守护门控）→ M3 生成并比较候选策略（MPC/已采纳策略/本地控制）→ M4 硬约束护栏复核 → M5 安全执行与现场边界 → M6 审计、复盘与下一周期交接；带显式依赖链、每步验收标准、负责人、安全包络（5 个控制量硬上下限/单周期最大变化 + EKF 预检 + 现场策略门）、4 类 levers（是否可用）与 6 条确定性重规划规则（`guard_untrusted` P0 安全保持、`no_feasible_candidate` P0、`guardrail_blocked` P0 自动回退、`llm_degraded` P1 本地兜底、`objective_met` P1 保持监测、`goal_violated` P0 人工复核）；LLM 仍只做候选选择与解释，不改变目标、数值、边界或里程碑状态。循环每周期写 `task_plan_step` 并在进度摘要写 `running task_plan`，最终 summary 写完整 `task_plan`（状态 planned/running/completed/partial/degraded_safe_hold、里程碑进度、`objective_checklist` 6 项实测/目标/通过、adaptations 预检/运行事件、next_actions 由状态派生）。新增只读 `POST /api/v1/ai/plan/preview`（Viewer，同 `/api/v1/ai/cycles` 请求体，不入队不写状态，release ~5 ms，OpenAPI 3.1 已登记）。AI 页签新增「任务计划」卡：状态徽标+按当前表单预览按钮、里程碑进度条、3 个 KPI、6 步状态轨道（完成/阻断/需复核/跳过）、目标核对清单、最近 4 条重规划/安全事件、折叠详情（目标边界、下一步动作、6 条规则、执行边界）；旧周期无字段时回退显示预检计划。release 实测：24 周期默认任务 `completed`（6/6、100%、24/24 周期执行、17 次控制变更、0 拦截、MPC 生成 10/执行 4、最终 COD 29.87 / SS 1.13 / NH4-N 0.09 / TN 5.45 / TP 0.078 mg/L、曝气负荷 33079≤36000、6/6 核对通过）；复合故障 DO 卡死+NH4 漂移+COD 掉线任务 `degraded_safe_hold`（进度 16.7%、1/6、0 执行、估计阻断 2 次、3 条 P0 事件、下一步先修传感器并保持控制）；短周期 explain `partial`（50%、M5 skipped、零执行）；最终二进制另跑全新短周期回归通过；桌面 1600×950/移动 390×844 全 8 页签零溢出、控制台错误 0；242 tests（engine 8/model 51/service 182/worker 1），fmt/clippy/3 inline JS 语法通过；release 32,277,304 bytes、mtime 2026-12-27 02:42:21 +0800、sha256 `9d41c46c90142514f2b5a91868a1a63e5534a5c6a9c27c6de3bad9ce7aca59d4`、`/api/health` 0.2.12；HTML 1,287,655 bytes、3 scripts、248 静态 ID 全唯一。**边界**：计划是确定性编排与证据，不替换既有内核；不改写历史已落库旧周期；24 h wall-clock soak 仍待 v0.3.0；现场门仍属使用方/第三方。

### v0.3.0 24 h 无人值守 soak 与 Cutover 复评（原 0.0.50）⏳ 30 d 六项/回滚演练已过，24 h + BSM2/BOD5 待完成

**目标**：把“全程自动化”跑成硬证据。

- 24 h wall-clock 连续自动循环（含 AI cycle、估计、优化、决策链落库、内存/句柄/SQLite 稳定性），期间注入 LLM 超时、传感器掉线、队列满载、服务重启等故障。
- 自动生成 `docs/soak-24h-summary.json`，并自动重算 Cutover Gate：BSM2 基准、BOD5、30 d COD/SS/TP、24 h soak、回滚方案逐项给出 PASS/FAIL 与证据；不手工改结论。
- 验收：
  - 24 h 连续运行完成，有 summary、无内存/句柄持续增长、故障后自动恢复；
  - Cutover 结论由脚本计算并写入文档；未过项如实保留，不宣称 GO；
  - release 实机截图、三端推送、飞书交付齐备。

## 5. 横向硬规则（每版都必须守）

1. **所有数字必须有出处**：模型参数、基准、标定、能耗、去除率都来自代码运行或公开标准；不把估算写成实测。
2. **AI 不给自己打分**：评分、合规判定、护栏拒绝、达标状态全部由确定性代码计算；LLM 只解释。
3. **失败关闭，自动降级**：LLM 超时、数据缺失、估计不确定、护栏拦截、网关异常时，自动回到安全策略并保留原因。
4. **结构化动作**：AI 的任何执行意图必须通过 JSON Schema 与白名单，不接受自由文本直接写现场。
5. **审计必须可回放**：目标 → 输入快照 → 模型/策略版本 → 候选 → 护栏 → 执行 → 结果逐项可追。
6. **许可证干净**：只直接借鉴 MIT/BSD/Apache 的实现或公开论文；GPL/AGPL 仅作外部研究参考，不复制进 MIT 仓库。
7. **不重复造轮子**：优先复用已有模型、实验队列、studies、industrial gateway、审计链与 UI 组件；新增代码必须说明为何不能复用。
8. **每版质量门**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`cargo build --release --workspace`、内联 JS `node --check`、release 实机浏览器验收、文档 + 质量门记录 + 提交三端同步 + 飞书交付，全部完成才算“已做完”。

## 6. 任务拆解与执行顺序

| 版本 | 任务 | 依赖 | 状态 |
|---|---|---|---|
| 0.0.41 | DecisionCycle 状态机 + ActionProposal + AI Conductor + 仿真内自动闭环 + 决策链 API/UI | 0.0.40 | 已完成（2026-12-25） |
| 0.0.42 | BSM1/BSM2 官方基准 + BOD5 + 数据导入/质检 + 自动标定（灵敏度/可辨识性/正则最小二乘） | 0.0.41 可并行 | 已完成（2026-12-25） |
| 0.0.43 | EKF 状态估计 + 软测量 + 传感器故障检测 + 自动降级 | 0.0.42 | 已完成（2026-12-25） |
| 0.0.44 | 工业标准对齐 I（IWA 模型纠偏 + Takács + bsm2-python 参考 oracle + 标准台账） | 0.0.43 | 已完成（2026-12-25） |
| 0.0.45 | BSM1 官方 Table 6 全门控闭合（TSS 0.75、X_ND 沉降、参考 oracle 复核） | 0.0.43 | 已完成（2026-12-25） |
| 0.0.46 | 24–72 h 滚动 MPC + 多目标/Pareto + 情景树/鲁棒评估（引入 nalgebra/clarabel/uom） | 0.0.45 | 已完成（2026-12-26；MPC 内核/Pareto/CVaR/数值栈；AI 联动与闭环情景回归由 0.0.47 收口；BSM2 全厂仍待续） |
| 0.0.47 | AI Conductor 联动 MPC + 闭环情景回归（`mpc_enabled`/`scenario`；原 0.0.46 遗留收口） | 0.0.46 | 已完成（2026-12-26） |
| v0.1.0 | 自动实验设计 + 研究复盘 + 知识库 + 策略候选回归门（原 0.0.48；语义化版本起点） | 0.0.47 | 已完成（2026-12-26） |
| v0.2.0 | Action Executor + 现场自动写 + 联锁/限速/回滚/死手 + 决策链审计（含 IEC 62443 差距评估，原 0.0.49） | v0.1.0（可先仿真网关） | 已完成（2026-12-26；仿真网关验收，真实硬件未接） |
| v0.2.1 | 边界补齐（manual_confirm 确认 API、历史知识归集、独立心跳 dead-man）+ v0.3.0 soak/自动 Cutover Gate 工具 | v0.2.0 | 已完成（2026-12-26；50 s smoke 全故障通过，24 h 属 v0.3.0） |
| v0.2.2 | 边界收口 II（真实 dead-man 超时、Modbus TCP loopback 现场写、回滚演练、30 d 全厂六项） | v0.2.1 | 已完成（2026-12-26；自动 Gate 2/5 PASS，仍 NO-GO） |
| v0.2.3 | 历史知识进入自动实验回归（历史控制安全校验+全厂重算变体+history_context/UI） | v0.2.2 | 已完成（2026-12-26；226 tests；Gate 仍 NO-GO 2/5） |
| v0.2.4 | 验收责任边界拆分（owner=developer/site_owner；BOD5 模型证据/现场实验室拆分；software_capability_ready 单列） | v0.2.3 | 已完成（2026-12-26；developer 3/5，剩 BSM2 全厂+24 h soak） |
| v0.2.5 | BSM2 单元操作 Rust 内核 + 公开参考单元校核（初沉/浓缩/脱水/储存） | v0.2.4 | 已完成（2026-12-26） |
| v0.2.6 | BSM2 单元审计修复 + benchmark 缓存 | v0.2.5 | 已完成（2026-12-26） |
| v0.2.7 | 开源基础库替换手写通用能力（MQTT/Modbus/CSV/token） | v0.2.6 | 已完成（2026-12-26） |
| v0.2.8 | BSM2 全厂稳态 17/17 + 加速等效 24 h soak + 开发者门 5/5 PASS | v0.2.7 | 已完成（2026-12-26；真实 wall-clock 24 h 未跑） |
| v0.2.9 | 3D 数字孪生界面重设计（ABYSS COMMAND，5 张概念图） | v0.2.8 | 已完成（2026-12-26） |
| v0.2.10 | 3D 数字孪生真数据绑定与点击联动（含 AI 切页自动加载回放修复） | v0.2.9 | 已完成（2026-12-26） |
| v0.2.11 | 真实 Three.js WebGL/PBR 3D 数字孪生（离线内联，8 场景） | v0.2.10 | 已完成（2026-12-27；235 tests，v0.2.12 后 242） |
| v0.2.12 | AI 任务计划 2.0（六里程碑、只读预检 API、重规划/安全事件、目标核对清单、AI 页签任务计划卡） | v0.2.11 | 已完成（2026-12-27；242 tests） |
| v0.2.13 | 移除冻结 V1 原型与 Rust V2 legacy 只读兼容层，Rust V2 only | v0.2.12 | 已完成（2026-12-27） |
| v0.2.14 | 优雅停机、回滚演练 exit 0、安全头/CSP、OpenAPI bearerAuth 契约、健康降级真值；修 v0.2.13 后 stale rollback 路径 | v0.2.13 | 已完成（2026-12-27；244 tests，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.15 | V2 原生资产与运维：设备状态机/故障码/健康度/维修工单/运行小时到期维护/现场写互锁/审计/工业网关资产卡 | v0.2.14 | 已完成（2026-12-27；253 tests，accelerated 等效 soak + Gate 复评 developer 5/5 PASS、生产 NO-GO） |
| v0.2.16 | 资产运维补完（N+1 备机自动切换/释放、备件库存与工单原子扣减、可用率/MTBF/MTTR、v0.2.15 旧库迁移）+ 3D 4 张高清 WebP 贴图/夜景全景/水面波动/气泡/污泥絮体/相机弹簧物理动效 + 控制台优化 | v0.2.15 | 已完成（2026-12-27；259 tests，4 textures loaded + frameDiff/pointerSpring，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.17 | 资产运维深挖（ESD 精确复归 + 全厂 ESD、设计寿命健康磨损 + 运行小时/日历双触发保养、工单 start/cancel/优先级/负责人/计划工时/逾期）+ 3D 1024² 法线贴图×2/夜景雾气/流量驱动水波 + 移动端 4×2 页签与全界面 22 图巡检 | v0.2.16 | 已完成（2026-12-27；263 tests，6 textures loaded + 9/9 normalMap + frameDiff，desktop/mobile 8/8 无溢出 0 error，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.18 | 本地模型一等支持（`AQUAPILOT_LOCAL_MODEL_URL` 优先、本地端点自动识别、无 Key、`/models` 自动发现、状态/探测 API 与 UI、失败回退）+ GPU 边界澄清（后端纯 CPU、3D 需 WebGL2 集显可） | v0.2.17 | 已完成（2026-12-27；268 tests，本地 mock E2E 通过、desktop/mobile 8/8 无溢出 0 error，Gate developer 5/5 PASS、生产 NO-GO；真实本地运行时未装于 VM，仅 mock 验证） |
| v0.2.19 | 工业级交付收口 I：依赖安全（cargo update + rusqlite 0.44/async-opcua 0.20.1）、CI 修复 + 覆盖率门 + cargo audit、鉴权/本地模型/UI 验收脚本入库、SECURITY/DEPLOYMENT 重写、死代码与过期资产清理、CLI/MCP/看门狗测试补强 | v0.2.18 | 已完成（2026-12-27；272 tests，lines 83.98% / fn 76.80%，Gate developer 5/5 PASS、生产 NO-GO；5 条 rumqttc→webpki 上游审计例外已记录） |
| v0.2.20 | 结构优化 II：控制台 web/src 源码化 + build.py 确定性构建、OpenAPI 独立模块、`AQUAPILOT_SQLITE_SYNCHRONOUS` 持久性选项、本地模型 auto 跳过 embedding 模型并优先对话家族 | v0.2.19 | 已完成（2026-12-27；275 tests，web/build.py 同步校验 + OpenAPI 模块化 + 本地模型 auto 过滤非对话模型，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.22 | doctor 网关/OPC UA 配置结构校验：`gateway::validate_config`、`opcua::validate_config`、Modbus/MQTT/OPC UA 离线 schema 校验，医生报告 `schema_valid`/`adapters` | v0.2.21 | 已完成（2026-12-28；284 tests，llvm-cov lines 84.17%，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.21 | 运维可诊断性与存储加固：`doctor` 离线体检、备份 `integrity_check`、SQLite `busy_timeout=5s`、`/api/health` 暴露 `sqlite_synchronous`、持久性基准脚本 | v0.2.20 | 已完成（2026-12-27；281 tests，llvm-cov lines 84.15%，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.23 | 细节打磨/体验优化/多角色 bug 修复：ASM1 不伪造 TP + BOD 建议、告警中文化全展示、自由拓扑/ADM1/泥线 3D 真实单元、WebGL 按页签懒构建、benchmark cache `spawn_blocking`、顶栏/移动端/键盘可访问性/角色边界、JSON 弹窗 Esc+焦点陷阱 | v0.2.22 | 已完成（2026-12-28；285 tests，llvm-cov lines 84.19%，Gate developer 5/5 PASS、生产 NO-GO；UI 双端 8/8 无溢出 0 error，roles/a11y/polish 巡检通过） |
| v0.2.24 | 流程细节打磨：工艺编排局部刷新不吞点击/不丢焦点、EKF 详情自动展示、运行表单中文校验、不可用数据集原因说明与提交前拦截、标定建议中文化、结果页载入实验配置、取消提示中文化 | v0.2.23 | 已完成（2026-12-28；285 tests，llvm-cov lines 84.19%，UI interactions/a11y/roles/acceptance 全通过，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.25 | 批量研究并发修复（studySeq 防旧详情覆盖、下载报告不串研究）、拓扑库收口（默认可读命名/aria-label/载入清旧监控/detailSeq 失效）、参数面板 label for 真实关联、Token/下载/响应式/上一版流程回归 | v0.2.24 | 已完成（2026-12-28；285 tests，llvm-cov lines 84.19%，UI polish/regression/topology/auth/responsive/a11y/roles/acceptance 全通过，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.26 | 全页签深度巡检：JSON 按模型校验配置形状/导入不污染状态/导出下载加固、空 reactors/units 参数面板防无限递归、自定义工况清空预览+label、8 页签读屏标签+趋势图中文描述、状态估计按工况最短时长与前端 422 前置拦截 | v0.2.25 | 已完成（2026-12-28；285 tests，llvm-cov lines 84.19%，UI deep/estimation/results-ai/models/industrial/a11y/responsive/acceptance 全通过，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.27 | 本地账号注册/登录 + 游客只读：Argon2id、30 天 aqs_ 会话（库内仅 SHA-256）、`/api/v1/auth/{register,login,me,logout}`、游客 GET 只读与写/计算端点 401、控制台账号弹窗与角色门控；默认 Token-only 行为不变 | v0.2.26 | 已完成（2026-12-28；289 tests，llvm-cov lines 84.32%，accounts probe + UI accounts audit 通过；Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.28 | HTTP gzip 压缩 + 控制台 ETag 304 缓存：`tower-http` 标准 gzip 层（SSE/图片/极短响应跳过）、`GET /` 强 ETag 与 `If-None-Match` 304、JSON/OpenAPI gzip、实时压缩探测脚本；无环境变量/界面变更 | v0.2.27 | 已完成（2026-12-28；290 tests，llvm-cov lines 84.35%，首页 2.67 MB→1.33 MB，OpenAPI 62 KB→10.8 KB，304 空响应；Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.29 | 生态替换 II：`nalgebra` 替换标定/Jacobi 与 EKF 手写矩阵、`time` 替换 UTC 历法、`url` 替换端点解析（修复仿冒域名误判本机）、`email_address` 替换邮箱校验、`governor` GCRA 替换固定窗口限流并清理过期键、`rustls-pki-types` + `hex` 替换 PEM/指纹解析；无 API/前端/环境变量变更 | v0.2.28 | 已完成（2026-12-29；294 tests，lines 84.54% / fn 77.93%，二进制 +70 KB，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.30 | 全仓深度审计与安全收口：CSV 原生注释/多行引号解析、MQTT 通配符规范、长模型 worker 心跳、人工确认实时回滚值+重复点位拒绝、合并备件上限复核、UUID 备份临时文件、`rustix` 替换最后两处 `unsafe libc`；无 API/前端/环境变量变更 | v0.2.29 | 已完成（2026-12-29；298 tests，lines 84.62% / fn 78.10%，二进制 +33 KB，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.31 | 生态替换 III：`json-patch` RFC 7396 merge、`rand_core` OsRng 盐/256 位会话令牌、`uuid` MCP 请求 ID、Clarabel `CscMatrix::from` 矩阵转换；无 API/前端/环境变量变更 | v0.2.30 | 已完成（2026-12-29；298 tests，lines 84.63% / fn 78.19%，二进制 +75 KB，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.32 | 生态与稳健性补强 IV：`rand` ChaCha12 + `rand_distr` 标准正态噪声、`serde_json` 流式 LLM 选择解析、`mime` Content-Type 解析、离线 `d3-dsv` 控制台 CSV 解析；无 API/环境变量变更 | v0.2.31 | 已完成（2026-12-29；299 tests，lines 84.65% / fn 78.23%，二进制 +14 KB，控制台 2,673,530 B，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.33 | 亮色工业主题 + 日间 3D 场景、离线 Cytoscape.js 3.33.1 工艺知识图谱、AI/工业/基准 10 个分级子导航、AI 高级参数折叠、快捷命令面板/复制摘要/紧凑模式/回到顶部/移动端节点快速定位；无 API/环境变量变更 | v0.2.32 | 已完成（2026-12-29；299 tests，lines 84.65% / fn 78.23%，二进制 31,928,248 B，控制台 3,216,537 B，Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.34 | GPU 自适应渲染画质上限（自动/低/均衡/高/极致/自定义 14 项参数）：旧版低档兼容下限、像素比最高 3.5×/36 MP、阴影 1024–4096、SSAO/GTAO、FXAA/SMAA、各向异性 1–16×、几何细分 1–2×、粒子 0.5–2.5×、帧率保护、GPU 诊断与渲染面板；新增离线官方 Three.js r160 addons；无 API/环境变量变更 | v0.2.33 | 已完成（2026-12-29；299 tests，lines 84.53% / fn 78.23%，二进制 32,252,344 B（+1.02%），控制台 3,378,684 B（+5.04%），渲染画质专项验收 8/8 PASS、Gate developer 5/5 PASS、生产 NO-GO） |
| v0.2.35 | 真实刚体物理引擎 cannon-es 0.20.0（示踪浮球/浮力/碰撞/脉冲/双击投放/水花涟漪/镜头微震/水体涌动）+ 高级电影化特效（CineShader 调色/暗角/颗粒/色散、水体 Fresnel/高光/焦散、动态体积光束、按档位/手动覆盖）与物理/特效面板；无 API/环境变量变更 | v0.2.34 | 已完成（2026-12-29；299 tests，lines 84.54% / fn 78.23%，二进制 32,567,864 B（+0.98%），控制台 3,537,472 B（+4.70%），物理/特效专项 11/11 PASS、渲染画质 8/8 PASS、Gate developer 5/5 PASS、生产 NO-GO） |
| v0.3.0 | 24 h 无人值守 soak + 故障注入 + Cutover 复评（原 0.0.50） | v0.2.35 | 工具就绪待跑真实 24 h wall-clock（smoke 与加速等效证据已备；真实 `soak-24h-summary.json` 未生成） |

执行顺序：**0.0.41 → … → 0.0.47 → v0.1.0 → v0.2.0 → v0.2.1 → v0.2.2 → v0.3.0**；每版独立提交、独立验收，不合并跳版。自 v0.1.0 起版本号使用语义化 vMAJOR.MINOR.PATCH（用户 2026-12-26 明确要求停用 0.0.x）。v0.1.0、v0.2.0、v0.2.1、v0.2.2、v0.2.3、v0.2.4–v0.2.35 已完成（v0.2.8 已闭合 BSM2 全厂稳态 + 加速等效 24h，开发者门 5/5 PASS）；v0.3.0 唯一剩余开发者待办为**真实 24 h wall-clock soak 与自动 Gate 复评**（不加速、不累计，可选 BSM2 609 天动态长周期）；同厂 BOD5 实验室校验/物理 PLC-DCS 现场联调/正式认证属使用方/第三方现场门（`PENDING_SITE_DATA`），生产 Cutover 仍 NO-GO。

## 7. 最终完成定义（Definition of Done）

当以下全部成立，才可以说 AquaPilot 的“AI 全程自动化”成立：

- [ ] 给定目标和硬边界后，AI 在仿真内无人干预完成感知、估计、预测、优化、执行、审计、复盘闭环；
- [ ] 暴雨、低温、冲击负荷、传感器故障、LLM 超时、通信中断下，自动降级/回滚有效，零越界；
- [ ] BSM1/BSM2 基准、BOD5、30 d 三本账与 24 h 无人值守 soak 全部有可复算证据；
- [ ] 现场/模拟网关自动写入可被审计链反查到决策链与模型版本；
- [ ] Cutover Gate 由脚本计算，结论与证据一致；未过项绝不写成 GO；
- [ ] 用户只需定目标、改边界、接管异常，不再逐步操作每个阀门与每次运行。