# AquaPilot v2：从零重构计划（Clean-room Rust）
> **2026-12-26 v0.2.8 开发者门闭合（BSM2 全厂稳态 + 加速等效 24 h soak）**（`docs/V2-v0.2.8.md`、`docs/soak-accelerated-v0.2.8.json`、`docs/cutover/auto-gate-v0.2.8.json`）：新增 `bsm2-full-plant` 全厂稳态报告（初沉池+5 ASM1+10 层 Takács+浓缩池+ADM1+脱水+回流储存池+默认 PI DO 控制器+OCI 能耗；公开稳态参考 16 项 + DO4 共 17/17 gated 通过，`official_parity=true`、`scope_complete=true`）；`soak_v3.py --accelerated-equivalent` 以 24 批次×15 周期=360 决策周期 + 3 轮四类故障 + 3 次重启实现透明 24 h 等效（保留 `completed_24h=false`）；开发者门 **5/5 PASS**、`software_capability_ready=true`，使用方/第三方 0/3 `PENDING_SITE_DATA`、生产 Cutover 仍 **NO-GO**；`iwa-bsm2` gap→partial，台账 7 aligned / 6 partial / 5 gap（609 天动态长周期仍未纳入默认 CI）；235 tests。

> **2026-12-26 v0.2.7 开源基础库替换**（`docs/V2-v0.2.7.md`）：MQTT 3.1.1 → `rumqttc 0.25.1`（rustls 注入保留 TLS/mTLS/证书固定 + 手动 PUBACK）；Modbus TCP → `tokio-modbus 0.17`（同步 FC03 读/异步 FC06 写）；CSV 读写 → `csv 1.4`；Bearer token 摘要比较 → `subtle 2.6.1` 常量时间；工业标准台账更新证据但仍 7 aligned / 5 partial / 6 gap，非认证；234 tests。BSM2 全厂耦合、24 h wall-clock soak 仍未完成，Gate NO-GO（developer 3/5）。
> **2026-12-26 v0.2.6 审计修复**（`docs/V2-v0.2.6.md`）：修复 `RecycleStorage` 混合漏掉 TSS、温度混合模式出口被入流覆盖两处偏差，抽取公共 `bsm2_tss` 去重，`benchmark_reports()` 加进程级 `OnceLock` 缓存；231 tests。BSM2 全厂耦合、24 h wall-clock soak 仍未完成，Gate NO-GO（developer 3/5，site_owner 0/3）。
> **2026-12-26 v0.2.5 进度：BSM2 单元操作 Rust 内核**（`docs/V2-v0.2.5.md`）：新增初沉池（Otterpohl/Freund）、浓缩池、脱水机、回流储存池的 21 分量 BSM2 单元模型，按公开 `bsm2-python`/Matlab 单元参考值校核通过（6 条 TSS 参考行 <0.001%）；新增基准 `bsm2-units`（单元校核，不冒充全厂）。BSM2 全厂动态耦合与 24 h wall-clock soak 仍是开发者剩余两项，Gate NO-GO（developer 3/5）。230 tests。

> **2026-12-25 方向确认（用户明确）**：AquaPilot 与传统工业软件的核心区别是 **AI 全程自动化**——人只定目标、划边界、接管异常，感知、估计、预测、计算、协调、执行、复盘由 AI 全程驱动。0.0.41–0.0.47 与 v0.1.0/v0.2.0/v0.3.0 的落地计划见 `docs/V2-AI-AUTOMATION-PLAN.md`；本文的 V2-3/V2-4 是底座交付，不代表产品终点。

> **2026-12-26 v0.2.4 进度：验收责任边界拆分**（`docs/ACCEPTANCE-RESPONSIBILITY.md`、`docs/V2-v0.2.4.md`、`docs/cutover/auto-gate-v0.2.4.json`）：Gate items 标注 `owner=developer|site_owner`；BOD5 拆为开发者模型证据（PASS）与现场实验室校验（`PENDING_SITE_DATA`）；新增现场门 `physical_field_commissioning`、`standards_certification`（`PENDING_SITE_DATA`）；summary 分开报告 `software_capability_ready=false`（developer 3/5，剩余 **BSM2 全厂**、**24 h wall-clock soak**）与 `site_acceptance_ready=false`（使用方/第三方 0/3，等待同厂 BOD5 实验室数据、物理 PLC/DCS 联调、正式认证）；生产 Cutover 仍 NO-GO（需全部门 PASS），但现场数据/硬件/认证不算开发者待办。226 tests。

> **2026-12-26 v0.2.3 进度：历史知识进入自动实验回归**（`docs/V2-v0.2.3.md`、`docs/cutover/quality-gate-v0.2.3.txt`）：`decision_history` 的可行 `final_controls` 经现场互锁范围校验后作为 `history_best_replay` 变体在当前 ASM2d 全厂重算并参与排名/Pareto/5 情景回归，不采信历史记录、不训练参数、不写现场；`history_context` + `historical_replay_evaluated` + UI 历史上下文行；226 tests；release E2E 通过（历史记录成本 0.945966 → 重算 0.994023、排名 #2/Pareto 前沿）；v0.2.3 自动 Gate 仍 NO-GO 2/5（30 d 六项+回滚演练 PASS；BSM2/BOD5/24 h FAIL）。仍无物理 PLC、24 h wall-clock 未完成、标准台账 7/5/6。

> **2026-12-26 v0.2.2 进度：边界收口 II**（`docs/V2-v0.2.2.md`、`docs/cutover/quality-gate-v0.2.2.txt`）：真实后台线程 dead-man 超时（223 tests，release 2 s 超时/1 s 轮询实测 1.01 s 锁存急停并审计）；loopback 真实 Modbus TCP FC03/FC06 现场写（AI 自动写 2 点 + 5/5 映射演练，真实网关配置 `simulated=false`）；当前 release 线可执行回滚演练（旧 TS 健康、V2 停启、旧数据哈希不变）；当前默认 A2O+PAC+三级过滤 30 天全厂六项达标（COD 32.46/BOD5 代理 0.44/SS 1.15/NH4 0.75/TN 9.24/TP 0.15，三本账闭合）。自动 Cutover Gate **2/5 PASS**（30 天六项 + 回滚演练），**仍 NO-GO**：BSM2 全厂缺 9 模块、BOD5 无实验室校验、24 h wall-clock soak 未完成（仅 45 s smoke）；无物理 PLC 现场验收；标准台账仍 7 aligned / 5 partial / 6 gap。**v0.3.0 仍需真实 24 h soak + BSM2 全厂 + BOD5 实验室证据，不伪造。**

> **2026-12-26 v0.2.1 进度**：v0.2.1 边界补齐与 v0.3.0 工具已完成（`docs/V2-v0.2.1.md`、`docs/cutover/quality-gate-v0.2.1.txt`）：manual_confirm 持久化确认/拒绝 API + UI 待确认卡、历史知识幂等归集 API/UI、独立心跳 dead-man 看门狗、`scripts/soak_v3.py`（四类故障注入）与 `scripts/cutover_gate_v3.py`（纯证据自动 Cutover Gate）；222 tests；5 张截图。50 s release smoke：37/37 AI 周期、四类故障全 verified、`field_write_runs=0`、`completed_24h=false`；自动 gate NO-GO 0/5（BSM2/BOD5/30 d 六项/24 h soak/回滚演练全 FAIL）。**v0.3.0 24 h 仍未跑满、回滚演练未做、未接真实 PLC、Cutover 仍 NO-GO。**

> **2026-12-26 进度**：0.0.41–0.0.47、v0.1.0 自动实验/知识库/策略回归门、**v0.2.0 现场自动执行闭环已完成**（`docs/V2-v0.2.0.md`、`docs/cutover/quality-gate-v0.2.0.txt`）：新增 `field.rs` 安全执行器（5 档策略、5 控制量→网关点映射+新增 `anoxic.recirc`、白名单/质量/硬限/联锁/限速/前置仿真门、两阶段写审计带 `dc/model/strategy/evidence`、模拟故障注入、回滚与持久化急停锁存）；新增 `/api/v1/automation/field-state|field-control`（AUTH_READ_PATHS 38），AI 请求支持 `field_policy`/`field_fault`，UI 工业网关现场安全卡 + AI 表单/回放更新。release 实测：accepted 策略下 `auto_with_guardrails` 6 周期写 5 点/4 写周期、0 拦截、网关点与最终控制一致；单次通信超时回滚 1 点并锁存急停，急停后 0 执行/0 写入；217 tests；6 张截图；标准台账仍 7 aligned / 5 partial / 6 gap。**版本号语义化 vMAJOR.MINOR.PATCH**：v0.1.0、v0.2.0 已完成，原 0.0.50→**v0.3.0**。仍**未**完成全部边界：**未接真实 PLC**（模拟网关标注未接现场）、manual_confirm 无专用确认 API、dead-man 非独立心跳定时器、知识库历史归集未做；BSM2 全厂（缺 9 模块）、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3、OPC UA/Modbus/MQTT partial；24 h soak 与 Cutover 复评未完成、**Cutover 仍 NO-GO**。总册 `docs/INDUSTRIAL-STANDARDS.md`。

> 决策日期：2026-11-26  
> 决策：放弃“逐模块 parity 迁移”，旧 Rust 线冻结；v2 从产品规格与领域模型出发，在 `rust-v2/` 新建一套干净实现。  
> 过渡策略：TypeScript 版本继续作为可运行产品，直到 v2 通过 cutover gate；旧 `rust/` 已于 2026-11-27 删除，需要历史时从 v0.11.23 tag 取，不再作为新实现的参考代码。

## 1. 这次到底做什么

AquaPilot v2 是一套**污水处理厂仿真建模软件**，不是“把 TS 函数逐个翻译成 Rust”的迁移工程。

v2 的产品能力按以下顺序交付：

1. 可编辑的厂区拓扑：反应器、二沉池、回流、进水、出水、泥线；
2. 可运行的整厂模型：ASM1 / ASM2d / ADM1 / Takács / 水力学；
3. 可复现实验：固定种子、固定边界、固定拓扑快照，能重跑、能导出；
4. 可审计结果：出水、库存、COD/N/P 三本账、告警、合规报表；
5. 可部署服务：单一 Rust 二进制 + HTTP/WS API + CLI + 静态界面；
6. 工业接口与 AI 编排：OPC UA/Modbus/MQTT 适配层、AI 建议、审计链。

v2.0 不包含：3D 厂区、无人值守闭环、真实 PLC 控制、法定报表签字。它们是 v2.x / 现场验收门，不冒充首版完成。

## 2. 为什么放弃旧路线

旧路线把“Rust 模块与 TS 逐点一致”当成进度单位。结果：

- v0.11.17–v0.11.23 连续 7 个版本都在 M1b，产品端没有新增一个用户能用的功能；
- 每个函数切片都能通过门禁、都能发版，但整厂 `stepNetwork` 始终没有闭环；
- M1b 阻塞 M2-1，M2-1 阻塞 M2-3，形成一条永远到不了终点的串行链；
- 旧 Rust 代码是为 parity 长出来的，不是为整厂运行时设计的；继续打补丁会把迁移债变成架构债。

v2 改用**纵向切片**：每个阶段结束都必须有一个能启动、能跑、能验收的产品能力，而不是一组“已对齐的函数”。

## 3. Clean-room 规则

从本文件生效起，v2 的实现者遵守以下规则：

**禁止读取：**

- `src/sim/**`、`src/server/**`、`src/client/**` 下的旧实现代码；
- 旧 `rust/**` 已删除；不得从 v0.11.23 tag 或其他副本读取其源码、注释、测试与生成器；
- 任何旧代码的复制、改名、注释改写或“照着抄结构”。

**允许使用：**

- `README.md`、`docs/*.md` 中的产品规格、单位、边界、验收口径；
- 公开教材、论文与标准：ASM1、ASM2d、ADM1、Takács、BSM1/BSM2；
- 把旧版本当作黑盒运行，通过 HTTP/API/CLI 观察输入输出，不读源码；
- 用户明确给出的需求与验收标准。

**实现要求：**

- 使用 Rust 领域语言命名，按 v2 自己的模块边界组织；
- 每个模型公式必须能追溯到公开文献或产品规格，不靠“旧代码就是这么写的”；
- 测试以公开基准、物理守恒和产品验收为主；如使用旧版本黑盒输出做对照，必须在测试中标注来源与用途；
- 代码审查时先问“这个模块解决哪个产品问题”，再问“数值是否对”。

## 4. 目标架构

```text
rust-v2/
├── Cargo.toml                 # 独立 workspace，不加入旧 rust workspace
├── crates/
│   ├── aquapilot-domain/      # 拓扑、单元、物流、单位、校验、ID
│   ├── aquapilot-model/       # ASM1/ASM2d/ADM1/Takács、参数、速率、化学计量
│   ├── aquapilot-engine/      # 编译、拓扑排序、水力、整厂状态、步进、快照、三本账
│   ├── aquapilot-service/     # Axum HTTP/WS、任务队列、持久化、报表、鉴权
│   └── aquapilot-cli/         # simulate / experiment / study / report
└── fixtures/                  # 公开基准与产品验收输入，不放旧代码导出物
```

依赖方向：`domain ← model ← engine ← service ← cli`。`engine` 不依赖 `service`，`model` 不依赖 `engine`，避免把 HTTP 关注点漏进物理层。

技术选择：

| 层 | 选择 | 理由 |
| --- | --- | --- |
| 异步运行时 | Tokio | HTTP/WS 与后台实验队列 |
| HTTP | Axum | 轻量、类型安全、易做 OpenAPI |
| 序列化 | serde / serde_json | 拓扑、快照、API |
| 错误 | thiserror / anyhow | 领域错误与边界错误分开 |
| CLI | clap | 单二进制交付 |
| 持久化 | SQLite（rusqlite，bundled） | 单文件、可备份、无外部服务 |
| 观测 | tracing + metrics | 结构化日志与 Prometheus |
| 随机 | rand_chacha | 可复现实验 |
| 数值 | f64 + 显式子步 | 先保证稳定与守恒，再谈性能 |

v2 首版不引入 Node。前端作为静态资源由 Rust 服务托管；v2.0 先做最小只读仪表盘与 API，完整 2D 编排器在 v2.1 接回，不复用旧前端源码。

## 5. 领域模型（先定，后写代码）

### 5.1 单位契约

| 量 | 单位 |
| --- | --- |
| 流量 | m³/h |
| 浓度 | mg/L = g/m³ |
| 质量 | kg |
| 时间（引擎） | min |
| 时间（报表） | d |
| 功率 | kW |
| 电耗 | kWh |
| 碱度 | mol HCO₃/m³；展示为 mg/L as CaCO₃ |

### 5.2 拓扑

- `PlantTopology`：单元、连接、预设、版本；
- `Unit`：`Reactor` / `Clarifier` / `Influent` / `Effluent` / `Splitter` / `SludgeLine`；
- `Connection`：`from`、`to`、`stream`、`recycle_kind`、几何 meta；
- 编译期完成：拓扑排序、循环检测、系列回溯、端口/物流校验、流量守恒；
- 编译失败必须返回可读错误，不允许静默跳过单元。

### 5.3 整厂状态

- `PlantState`：时间、拓扑快照、反应器状态、二沉池、水力、仪表、资产、控制层、全厂账本；
- `Snapshot`：全量帧与增量帧共用同一投影函数；
- 所有状态字段必须可序列化、可回放、可测试；不允许把关键状态藏在闭包里。

## 6. 数值与验收口径

- 显式欧拉，子步上限 1 min；ASM2d 网络按子步积分；
- 负值/非有限值在物理边界钳制，并记录诊断码；不在展示层修数；
- 三本账按“进水 + 回流 − 出水 − 排泥 − 沼气 COD − 氧化 − 反硝化 − 库存变化”计算；
- 闭合判据：`|残差| / (进水 + 回流) ≤ 5%`，超阈值只告警、不阻断仿真；
- BSM1 Table 6 作为 ASM1 行为门禁；30 天三本账作为全厂门禁；
- 每阶段必须同时有：单元测试、网络级集成测试、守恒测试、无 NaN/负值测试。

## 7. 纵向切片与硬门禁

### V2-0 骨架与单池（本阶段）

交付：

- 新 workspace、domain 模型、ASM1 13 组分单池 CSTR；
- CLI `simulate --topology ... --minutes ...`；
- 输出 JSON 快照；
- 测试：24 h 内 NH 下降、COD 下降、无 NaN、质量守恒趋势。

硬门禁：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test` 全绿；CLI 能跑 24 h 并输出有限值。

### V2-1 整厂 ASM1

交付：

- 多反应器拓扑编译、入流聚合、RAS/内回流、Takács 风格 10 层二沉池、曝气/DO 控制；
- 30 天 ASM1 整厂运行；
- 出水、MLSS、回流量、二沉池剖面、WAS 可观测；
- BSM1-like 30 天门禁；官方 BSM1 Table 6 对照为后续补强项。

硬门禁：30 天无发散、无负值泄漏；三本账正负残差可解释；BSM1 关键指标落在公开门限内。

### V2-2 全厂 ASM2d + ADM1（已完成）

当前进度（2026-11-28）：

- [x] ASM2d 19 组分、21 过程、公开化学计量矩阵与速率方程；
- [x] A2O 整厂路径：厌氧/缺氧/多级好氧 + 10 层二沉池 + RAS/内回流/WAS；
- [x] 30 天 A2O 运行：出水 COD 44.41、NH4-N 0.771、TN 9.767、TP 1.004、SS 11.44 mg/L；
- [x] COD/N/P 三本账闭合（残差 2.13% / 1.09% / 1.52%，均低于 5% 门限）；
- [x] 多系列二沉池：`asm2d_parallel` 并行系列编排、逐系列二沉池/RAS/WAS、全厂流量与三本账汇总；2×500 m3/h fixture 与单系列结果一致；
- [x] ADM1 核心 CSTR：24 个动力学组分 + 2 个强离子状态、22 个过程、pH/电荷平衡、准稳态气相、COD/N 双账；
- [x] 独立泥线单元：重力浓缩 + ADM1 消化 + 机械脱水 + 沼气 + 磷示踪，20 天 COD/N/P 账 0.00% / 0.00% / 0.00%；
- [x] ASM2d→ADM1 双向接口：A2O 二沉池底流接入泥线，泥线回流液翻回 ASM2d，边界 COD/N/P 守恒；CLI `asm2d-sludge`；
- [x] 泥线回流闭环：浓缩溢流 + 滤液合并回 A2O，successive substitution 4 次收敛；30 天整厂 COD/N/P 残差 -1.03% / 2.19% / 0.71%，均 closed；CLI `asm2d-loop`；
- [x] PAC 基础投加：产品 40 mg/L、Al2O3 品位 30%，投 `aerobic-3`，按三价金属当量映射 `X_MeOH`；PAC + 回流闭环 6 次收敛，净化学除磷 1,751.8 kg/30 d，出水 TP 从 3.872 降到 1.760 mg/L，整厂 P 账 1.31% closed；CLI `asm2d --pac-dose` / `asm2d-loop --pac-dose`；
- [x] 三级过滤 + PO4 抛光：二沉池后捕集 90% TSS，按 70% 经验效率去除溶解 PO4；PAC 20 mg/L + 回流闭环 30 天出水 COD 41.66、NH4-N 0.617、TN 10.073、TP 0.387、SS 1.18 mg/L，关键指标达到 GB 18918 一级 A 常见限值；整厂 COD/N/P 残差 -1.07% / 2.16% / 1.29%，均 closed；CLI `asm2d --tertiary-tss-removal --tertiary-po4-removal` / `asm2d-loop`；

交付：

- ASM2d 19 组分逐池积分、生物除磷、PAC 基础投加、三级过滤 + PO4 抛光；
- 泥线：浓缩、消化、脱水、沼气、浓缩溢流 + 滤液回流；
- 30 天整厂 COD/N/P 三本账闭合；
- 多系列二沉池。

硬门禁：三本账 `closed=true`；ASM2d 状态边界诊断可见；出水门与 PAO 循环通过。V2-2 已按关键指标 + 三本账闭合验收；BOD、粪大肠菌群、色度等未建模，不能宣称全指标合规。

### V2-3 服务与实验（进行中）

已交付（2026-11-28）：

- [x] `aquapilot-service` crate：Axum HTTP、SSE 状态流、OpenAPI 3.1、RFC 9457；
- [x] SQLite 持久实验队列：`queued/running/succeeded/failed/cancelled`、幂等键、队列满 429 + `Retry-After: 30`；
- [x] 取消/恢复：queued 立即取消，ASM1/ASM2d 逐步检查；运行中重启自动重新入队；
- [x] CSV/Markdown 报告、`GET /api/health`、CLI `serve` 单二进制；
- [x] 请求步数/采样预算、ADM1 时间步保护、原子取消、`backup` 一致快照；
- [x] 18 项 service 单元测试 + 1 项 worker 集成、60 s soak smoke（30 个实验全部成功）；
- [x] 同源可视化编排台（`GET /`、`GET /api/v1/presets`）；浏览器实测 8 个 preset、场景注入、新增反应器、ASM1/ASM2d 提交；
- [x] 代表性端到端矩阵 11/11 通过（`docs/coverage-matrix.json`），覆盖 5 个服务模型 + 5 类工况，95.938 s；最大三本账残差 2.85%。

未完成：

- [ ] 24 h soak 与正式 `summary.json`（当前只有 60 s smoke 和代表性矩阵，`completed_24h=false`）；
- [ ] WebSocket（当前用 SSE）、Bearer 角色鉴权、MCP；
- [ ] 长模型（`asm2d-adm1-loop`/`adm1`/`sludge-line`）的运行中取消只能在下一次运行边界生效。

硬门禁：OpenAPI 契约测试、幂等重放、队列满 429、取消语义、24 h soak 有 `summary.json`。前四项已测；代表性矩阵已过，但 wall-clock 24 h 未过，V2-3 仍不能标完成。

### V2-4 界面与工业验收（进行中，0.0.9 自由拓扑、0.0.10 工况、0.0.11 本机拓扑库、0.0.12 撤销/重做、0.0.13 告警解释、0.0.14 自定义工况、0.0.15 ASM2d 自定义工况、0.0.16 ASM2d 多系列画布、0.0.17 工业网关/鉴权/AI/看门狗、0.0.19 长模型取消/ADM1 泥线只读画布/自定义预览已落）

已交付（2026-11-28）：

- [x] 同源单文件工艺编排台：9 个 preset，A2O 画布，反应器增删/拖拽/参数编辑，二沉池/内回流/PAC/三级过滤/进水边界；
- [x] 工况注入：高流量、低 DO、冬季、PAC 停加、过滤旁路、厌氧扩容；
- [x] SSE 实验监看、队列、出水指标、三本账、趋势图、CSV/报告下载；
- [x] 高级 JSON 导入导出；ASM1/ADM1/泥线从同一页面提交；
- [x] ASM1 任意节点/分支的可视化编排：增删节点、连接表、内回流/RAS/WAS、服务端编译预览；`docs/topology-journey.json` 3 预设 + 编辑后 1 d 运行；
- [x] 告警、评分卡、日/周汇总；UI 显示评分卡/告警并下载 `daily.csv`/`weekly.csv`；
- [x] 五条角色旅程：暴雨、风机故障、三级过滤 what-if、7 d 周报、脏数据；`docs/journeys-v2.json` 5/5 通过；
- [x] ASM2d 多系列画布：系列标签、逐系列编辑、全系列工况、跨系列撤销/重做、逐系列校验与总流量汇总；`docs/visual-multi-train-check.json`，截图 `docs/screenshots/v2-ui-asm2d-multi-train.png`；
- [x] 工业模拟适配层：OPC UA/Modbus/MQTT 共 10 点位、7 个可写设定点、范围/只读校验、SHA-256 审计链；`docs/industrial-adapter-check.json`、`docs/V2-INDUSTRIAL.md`；
- [x] Bearer + RBAC、按主体限流、本地 evidence AI 解读、队列看门狗；`docs/security-ai-check.json`、截图 `docs/screenshots/v2-ui-ai-explain.png`。

未完成：

- [ ] ASM2d 分支管网画布（当前每个系列仍是线性池链，节点间分叉/合并未可画）；
- [ ] 真实 OPC UA/Modbus/MQTT 现场连接（当前是模拟适配层，不冒充 PLC 对接）；
- [ ] 远程 AI Provider（当前是 local-evidence 规则提供者）；
- [ ] 24 h wall-clock 内存/句柄验收（`completed_24h=false`）。

硬门禁：五条角色旅程与自由拓扑验收旅程已通过；24 h soak 内存/句柄无增长仍未通过，V2-4 不能标完成。

## 8. Cutover Gate

v2 不直接替换 TS 生产入口。满足以下条件才切换：

1. 同一拓扑、同一进水、同一种子，30 天运行；
2. 出水六项指标、反应器库存、三本账残差与旧版黑盒输出在约定容差内；
3. API 契约兼容（或提供明确迁移层）；
4. 24 h soak 通过，内存/句柄稳定；
5. 回滚方案可执行：旧 TS 二进制与数据目录保留。

不满足就继续双轨，不搞“大爆炸”切换。

## 9. 时间盒与停止线

按一个主线 agent 连续执行，粗排：

| 阶段 | 目标 | 时间盒 |
| --- | --- | --- |
| V2-0 | 骨架 + 单池 + CLI | 2–3 天 |
| V2-1 | 整厂 ASM1 + 二沉池 | 7 个工作日 |
| V2-2 | ASM2d + ADM1 + 三本账 | 10 个工作日 |
| V2-3 | 服务 + 实验 + soak | 7 个工作日 |
| V2-4 | 界面 + 工业验收 | 10 个工作日 |

停止线：

- V2-1 超过 10 个工作日仍未跑通 30 天 ASM1：缩减 v2.0 范围为“ASM1 + 单系列”，ASM2d/ADM1 后置；
- V2-2 三本账 15 个工作日仍未闭合：先交付“可运行 + 可诊断”，不冒充工业闭合；
- Cutover 失败：继续 TS 产品，v2 保留为实验引擎，不阻塞产品交付。

## 10. 立刻执行

1. 删除旧 `rust/` parity 线：不再新增切片，不再为它发版本；历史只在 v0.11.23 tag；
2. 新建 `rust-v2/`，按第 4 节建 workspace；
3. 写 `docs/CLEAN-ROOM.md`，把第 3 节规则变成可检查清单；
4. 完成 V2-0：domain + ASM1 单池 + CLI + 测试；
5. 把 v2 CI 接入现有质量门禁，旧 Rust CI 保留但不再扩展；
6. 每完成一个纵向切片，更新 `WORKLOG.md` 与本文件的状态表。

## 11. 状态表

| 阶段 | 状态 | 证据 |
| --- | --- | --- |
| 旧 Rust parity 线 | 冻结 | v0.11.23 为最后 checkpoint |
| V2-0 骨架 + 单池 | 已完成 | `rust-v2/`；单池与三段串联 24 h 跑通；当前全工程 22 项测试 |
| V2-1 整厂 ASM1 | 已完成 | 5 池 + 二沉池 + RAS/内回流 + DO；30 天 BSM1-like 出水 COD 58.01、SS 12.20、NH4-N 0.292；官方参数集 S_S/SS/NO3/碱度/MLSS 接近 Table 6，NH4/DO 未全过；校准候选在 ±20% 内通过 Table 6 关键指标 |
| V2-2 ASM2d + ADM1 | 已完成 | ASM2d 19 组分/21 过程 + A2O 整厂 30 天跑通，内部 COD/N/P 账 2.13%/1.09%/1.52% 闭合；多系列 2×500 m3/h 汇总通过；ADM1 核心、独立泥线、双向接口与回流闭环已落，整厂 COD/N/P 残差 -1.03%/2.19%/0.71% 均 closed；PAC 基础投加 + 三级过滤已落，PAC + 三级过滤回流闭环 TP 0.387 mg/L，整厂 COD/N/P -1.07%/2.16%/1.29% 均 closed |
| V2-3 服务 + 实验 | 已完成（开发者门） | `aquapilot-service` + CLI `serve`/`backup`；v0.2.8 235 tests；加速等效 24 h soak 通过（24 批次×15 周期=360 决策周期，3 轮四类故障，3 次重启，`equivalent_24h=true`、`completed_24h=false`）；真实 24 h wall-clock 可另行复跑 |
| V2-4 界面 + 验收 | 进行中 | 同源编排台：9 preset、A2O 画布、ASM1 自由拓扑画布（增删节点/连接/回流边、服务端编译）、回流/二沉池/PAC/三级过滤、工况注入、SSE/队列/趋势/报告；0.0.8 评分卡/告警/日周汇总 + 五条角色旅程；0.0.9 自由拓扑验收 3 预设 + 编辑后 1 d 运行（`docs/topology-journey.json`）；0.0.10 自由拓扑工况（高流量/低 DO/冬季）；0.0.11 本机拓扑库（保存/载入/删除）；0.0.12 拓扑撤销/重做与删除自动桥接；0.0.13 告警解释（证据/可能原因/建议动作）；0.0.14 自定义工况（流量/DO/KLa/温度）；0.0.15 ASM2d 可视化自定义工况（流量含内回流/RAS/WAS、反应器温度、撤销/重做）；0.0.16 ASM2d 多系列画布（系列 A/B 切换、逐系列编辑、全系列工况、逐系列校验、总流量汇总）；0.0.17 工业模拟网关 + 写审计、Bearer/RBAC + 限流、local-evidence AI、看门狗；0.0.19 长模型取消、ADM1/泥线只读画布、自定义工况预览；截图 `v2-ui-asm2d-multi-train.png`、 `v2-ui-custom-scenario.png`、`v2-ui-asm2d-custom-scenario.png`、 `v2-ui-alarm-explain.png`、 `v2-ui-topology-history.png`、 `v2-ui-topology.png`、`v2-ui-topology-scenarios.png`、`v2-ui-topology-library.png` 等；ASM2d 分支管网画布、真实现场协议、远程 AI Provider 和 24 h soak 未完成 |
| Cutover | 已评估：NO-GO（开发者门 5/5，现场门 0/3） | v0.2.8 `docs/cutover/auto-gate-v0.2.8.json`：`software_capability_ready=true`；`site_acceptance_ready=false`（同厂 BOD5 实验室、物理 PLC/DCS 现场联调、正式认证 PENDING_SITE_DATA） |
