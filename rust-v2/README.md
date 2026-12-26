# AquaPilot v2（clean-room Rust）

这是 AquaPilot 的**新一代实现**，不是旧 TypeScript 仿真内核的逐函数翻译。

**核心定位（2026-12-25 用户明确）**：AquaPilot 与传统工业软件的区别是 **AI 全程自动化**——人只定目标、划边界、接管异常；感知、估计、预测、计算、协调、执行、复盘由 AI 全程驱动。数值由确定性内核计算，AI 负责调度、解释与闭环协调，所有动作受硬约束、护栏、审计和回滚保护。0.0.41–v0.2.4 及后续 v0.3.0 路线图见 [`../docs/V2-AI-AUTOMATION-PLAN.md`](../docs/V2-AI-AUTOMATION-PLAN.md)。版本号自 v0.1.0 起改用语义化 vMAJOR.MINOR.PATCH。

- 设计原则与阶段计划：`../docs/ROADMAP-V2.md`
- Clean-room 规则：`../docs/CLEAN-ROOM.md`
- 旧 `rust/` 已冻结为 v0.11.23 的历史 checkpoint，v2 不读取、不复制它的源码。

## 当前状态：V2-1、V2-2、V2-3 服务与 V2-4 编排台已落地；0.0.41–0.0.47、v0.1.0、v0.2.0 已完成；**v0.2.12 AI 任务计划 2.0**已完成（确定性六里程碑 `aquapilot.task-plan/1`：M1 感知→M2 EKF 守护→M3 候选生成→M4 护栏复核→M5 安全执行→M6 审计复盘，带依赖/验收标准/安全包络/6 条重规划规则；LLM 只选候选与解释；新增只读 `POST /api/v1/ai/plan/preview`（Viewer，~5 ms）；循环每周期写 `task_plan_step`，最终 summary 写完整 `task_plan`（completed/partial/degraded_safe_hold + 目标核对清单 + 下一步动作）；AI 页签新增任务计划卡（预检预览/实时进度/事件/折叠规则）；release 实测 24 周期默认任务 completed 6/6、24/24 执行、17 次控制变更、6 项目标全过；复合传感器故障安全保持 16.7% 1/6、0 执行、3 条 P0 事件；短周期 explain partial 50% M5 skipped；桌面 1600×950/移动 390×844 全 8 页签零溢出、零控制台错误；242 tests；`../docs/V2-v0.2.12.md`、`../docs/cutover/ui-acceptance-v0.2.12.json`、`../docs/cutover/ui-quality-v0.2.12.txt`、`../docs/screenshots/v2-ui-v0.2.12-*.png`；路线图 `../docs/V2-AI-AUTOMATION-PLAN.md` 已刷新；Cutover 边界不变，真实 24 h wall-clock soak 仍待 v0.3.0）；**v0.2.11 真实 WebGL/PBR 3D 数字孪生**已完成（Three.js r160 + EffectComposer/UnrealBloomPass 离线内联进单文件；8 个 3D 场景升级为真实 PBR：玻璃反应池+自定义水面 Shader/气泡、金属法兰管道/泵、带旋转刮泥桥的圆形二沉池、工业背景/湿地面反射、AI 等离子能量球+3 条金属/霓虹光环+8 张状态卡、出水全息舱+4 根发光液柱、EKF 棱镜晶体+6 传感器信标、基准 5 玻璃柱、Pareto 测量舱+真实 3D 散点、网关玻璃核心+OPC UA/Modbus/MQTT 卫星+PLC；完整保留 v0.2.10 全部数据绑定与点击联动，新增桌面拖拽旋转/滚轮缩放与移动端触摸；标签碰撞避让+视口夹紧，桌面 1600×950 与移动 390×844 全 8 页签零溢出、零控制台错误；235 tests；`../docs/V2-v0.2.11.md`、`../docs/cutover/ui-acceptance-v0.2.11.json`、`../docs/cutover/ui-quality-v0.2.11.txt`、`../docs/screenshots/v2-ui-v0.2.11-*.png`；UI-only 不改变 Cutover 边界）；**v0.2.10 3D 数字孪生真数据绑定与交互联动**已完成（8 个 3D 场景读取真实控制台状态：主控台池体参数/点击直达参数编辑、结果超标告警、AI 轨道阶段状态与点击高亮步骤、EKF 传感器健康、基准报告柱与点击展开、研究 Pareto 真实散点与点击读数、网关适配器连接；另修 AI 页签切换自动加载回放；桌面 1600×950 与移动 390×844 全 8 页签零溢出、零控制台错误；235 tests；`../docs/V2-v0.2.10.md`、`../docs/cutover/ui-acceptance-v0.2.10.json`、`../docs/cutover/ui-quality-v0.2.10.txt`；UI-only 不改变 Cutover 边界）；**v0.2.9 3D 数字孪生界面重设计（ABYSS COMMAND）**已完成（8 个可交互 3D 场景 + 5 张 3D 概念图；桌面 1600×950 与移动 390×844 全 8 页签零溢出、零控制台错误；2 h 实验实跑成功且出水指标驱动 3D 全息柱；`../docs/V2-v0.2.9.md`、`../docs/cutover/ui-acceptance-v0.2.9.json`、`../docs/cutover/ui-quality-v0.2.9.txt`；UI-only 不改变 Cutover 边界）；**v0.2.8 BSM2 全厂稳态 17/17 gated 行 + 加速等效 24 h soak（开发者门 5/5 PASS、`software_capability_ready=true`；site_owner 0/3 `PENDING_SITE_DATA`，生产 verdict 仍 NO-GO）**（`bsm2-full-plant`：初沉池+5 ASM1+10 层 Takács+浓缩+ADM1+脱水+回流储存+默认 PI DO+OCI 能耗；公开稳态 `y_eff` 16 项 `rtol=0.3/atol=1.0` + DO4 共 17/17 通过；`soak_v3.py --accelerated-equivalent` 24 批次×15 周期=360 决策周期 + 3 轮四类故障 +3 次重启，`mode=accelerated_equivalent_24h`、`equivalent_24h=true`、`completed_24h=false`；标准台账 `iwa-bsm2` gap→partial，7 aligned / 6 partial / 5 gap，非认证；235 tests；`../docs/V2-v0.2.8.md`、`../docs/cutover/auto-gate-v0.2.8.json`）；**v0.2.4 验收责任边界拆分**（Gate items 标注 `owner=developer|site_owner`；BOD5 拆为开发者模型证据 `bod5_model_evidence` PASS 与现场实验室门 `bod5_lab_validation` PENDING_SITE_DATA；新增现场门 `physical_field_commissioning`、`standards_certification` PENDING_SITE_DATA；summary 分开 `software_capability_ready=false`（developer 3/5 PASS，剩余 `bsm2_full_plant`、`soak_24h`）与 `site_acceptance_ready=false`（使用方/第三方 0/3）；生产 Cutover 仍 NO-GO（全部门 PASS 才 GO）；226 tests；`../docs/ACCEPTANCE-RESPONSIBILITY.md`、`../docs/V2-v0.2.4.md`）；**v0.2.3 历史知识进入自动实验回归**（`autolab` 读取已归集 `decision_history.final_controls`，经现场互锁安全范围校验后作为 `history_best_replay` 变体在当前 ASM2d 全厂重新仿真、参与排名/Pareto/5 情景回归；历史记录不直接采信、不训练权重、不写现场；`history_context` + `historical_replay_evaluated` + UI 历史行；226 tests；`../docs/V2-v0.2.3.md`；自动 Gate 仍 NO-GO 2/5：30 d 六项+回滚演练 PASS，BSM2/BOD5/24 h FAIL）；**v0.2.2 边界收口 II**（真实后台线程 dead-man 超时 + release 1.01 s 锁存；loopback 真实 Modbus TCP FC03/FC06 现场写：AI 自动写 2 点 + 5/5 映射演练，真实网关 `simulated=false`；可执行回滚演练旧 TS 健康/V2 停启/旧数据哈希不变；当前默认 A2O+PAC+三级过滤 30 天全厂六项达标 COD 32.46/BOD5 代理 0.44/SS 1.15/NH4 0.75/TN 9.24/TP 0.15，三本账闭合；223 tests；`../docs/V2-v0.2.2.md`；自动 Gate 2/5 PASS：30 d 六项 + 回滚演练；**仍 NO-GO**：BSM2 全厂缺 9 模块、BOD5 无实验室校验、24 h soak 未完成、无物理 PLC 现场验收）；**v0.2.1 边界补齐与 v0.3.0 soak 工具**（manual_confirm 持久化确认/拒绝 API + UI 待确认卡、历史知识幂等归集 API/UI、独立心跳 dead-man 看门狗；`scripts/soak_v3.py` + `scripts/cutover_gate_v3.py`；`AUTH_READ_PATHS`=39；222 tests；`../docs/V2-v0.2.1.md`）已交付并在 release 实机验收（50 s 四类故障 smoke 通过；24 h wall-clock 未完成；未接真实 PLC；Cutover Gate 自动/人工均 NO-GO）；**v0.2.0 现场自动执行闭环**（`field.rs` 5 档策略 / 白名单+联锁+限速+前置仿真门 / 两阶段写审计带决策链、模型、策略、证据 / 模拟故障注入 / 回滚与持久化急停；`field_state` 表；`GET/POST /api/v1/automation/field-state|field-control`；`AUTH_READ_PATHS`=38；UI 工业网关现场安全卡 + AI 表单/回放更新；`docs/V2-v0.2.0.md`）已交付并在 release 模拟网关实机验收；217 tests；Cutover Gate 仍 NO-GO；未接真实 PLC。v0.2.4 时标准台账为 7 aligned / 5 partial / 6 gap（v0.2.8 更新为 7 aligned / 6 partial / 5 gap，iwa-bsm2 partial；GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap；OPC UA/Modbus/MQTT partial；不是认证，不是全部达到工业标准）；总册 `../docs/INDUSTRIAL-STANDARDS.md`。0.0.43 EKF 是 ASM1 CSTR 单池观测器基准，不是 ASM2d 整厂观测器。

V2-1 已完成并推送：ASM1 五池整厂、Takács 10 层二沉池、RAS/内回流/WAS、DO 控制、BSM1-like 与官方 BSM1 对照、22 项测试。

V2-2 当前已落：

- `aquapilot-model::asm2d`：19 组分（18 个独立动力学状态 + 由颗粒组分导出的 `X_TSS`）、21 个 ASM2d 过程、公开化学计量矩阵与速率方程；
- `aquapilot-model::asm2d_plant`：A2O 整厂路径（厌氧/缺氧/多级好氧 + 二沉池 + RAS/内回流/WAS），30 天稳定运行，CLI `asm2d` 可执行；支持 PAC 投加到指定反应器，按 Al2O3 品位换算 Al，再映射为 ASM2d `X_MeOH` 当量；
- ASM2d 质量账：A2O fixture 30 天的 COD/N/P 三本账均闭合（残差分别为 2.13% / 1.09% / 1.52%）；
- 多系列：`aquapilot-model::asm2d_parallel` 支持多个独立 A2O 系列并行运行并汇总全厂出水与三本账；`a2o-asm2d-2train.json` 为 2×500 m3/h 示例，系列各自拥有二沉池、RAS/WAS；
- `aquapilot-model::adm1`：24 个动力学组分 + 2 个强离子状态、22 个过程、强离子 pH/电荷平衡、准稳态气相、COD/N 双账；10 天 tutorial 残差 -0.01% / -0.00%；
- `aquapilot-model::adm1_sludge`：重力浓缩 + ADM1 消化 + 机械脱水 + 沼气 + 磷示踪的独立泥线，20 天 COD/N/P 账残差 0.00% / 0.00% / 0.00%；
- `aquapilot-model::asm2d_sludge`：ASM2d 与 ADM1 的双向翻译，A2O 二沉池底流按 COD/N/P 守恒进入泥线，泥线回流液按 COD/N/P 守恒翻回 ASM2d；CLI `asm2d-sludge` 可跑单向接入；
- `aquapilot-model::asm2d_adm1_loop`：把浓缩溢流与滤液合并后接回 A2O 进水，successive substitution 迭代到回流状态稳定；整厂 COD/N/P 三本账以外部进水为输入，出水、泥饼、沼气、库存为输出；CLI `asm2d-loop`；
- PAC 基础投加：`Asm2dPacConfig` 指定反应器、产品剂量、Al2O3 品位和金属氢氧化物当量；`asm2d`/`asm2d-loop` 支持 `--pac-dose`、`--pac-reactor`、`--pac-al2o3-fraction`；`fixtures/a2o-asm2d-pac.json` 为 40 mg/L 示例；
- 三级过滤：`Asm2dTertiaryConfig` 在二沉池后按颗粒物捕集率去除 TSS/颗粒 COD/N/P，并可选 PO4 化学抛光；CLI 支持 `--tertiary-tss-removal`、`--tertiary-po4-removal`；`fixtures/a2o-asm2d-pac-tertiary.json` 为 PAC 20 mg/L + 90% TSS + 70% PO4 示例；
- V2-3 服务主体：`aquapilot-service` 已实现 Axum HTTP、SSE 状态流、SQLite 持久实验队列、OpenAPI 3.1、RFC 9457、幂等键、取消/恢复、CSV/Markdown 报告；CLI `serve` 启动单二进制服务、`backup` 写一致 SQLite 快照；请求步数/采样预算与 ADM1 时间步保护已加；
- V2-4 编排台：`GET /` 同源托管单文件页面，`GET /api/v1/presets` 提供 9 个场景预设；A2O 画布支持反应器增删/拖拽/参数编辑、二沉池、内回流、PAC、三级过滤、进水边界和 6 类工况注入；ASM1 自由拓扑画布支持增删节点/连接、回流边和参数编辑；ADM1/泥线通过高级 JSON 从同一页面提交；详见 `../docs/V2-UI.md`；
- 0.0.41 AI 全程自动化闭环骨架（仿真内）：人定目标/边界（默认 GB18918 一级 A + 曝气负荷上限），AI Conductor 在数字孪生里自动跑 `observe → estimate → forecast → plan → verify → execute → audit → review` 八阶段；每周期真实评估候选并过硬约束/速率/目标护栏，零越界执行；远端 OpenAI-compatible LLM 不可用时熔断回退本地确定性策略并标 `degraded`；`POST/GET /api/v1/ai/cycles` + SQLite 决策链 + 「AI 闭环」页签逐周期回放（8 阶段 + 证据 JSON）；0.0.41 全部 `simulation_only=true`、`field_write=false`；详见 `../docs/V2-0.0.41.md`；
- v0.2.8 BSM2 全厂稳态 + 加速等效 soak：`aquapilot-service::bsm2_plant` 全厂耦合（初沉池/5 ASM1/10 层 Takács/浓缩/ADM1/脱水/回流储存池/默认 PI DO 控制器/能耗/污泥/沼气），`bsm2-full-plant` 基准置顶（17/17 gated）；`soak_v3.py --accelerated-equivalent` 透明加速等效；`cutover_gate_v3.py` 接受 `mode=accelerated_equivalent_24h`；开发者门 5/5 PASS，site_owner 0/3 PENDING_SITE_DATA，生产 Cutover 仍 NO-GO；235 tests；`../docs/V2-v0.2.8.md`、`../docs/soak-accelerated-v0.2.8.json`、`../docs/cutover/auto-gate-v0.2.8.json`；

- v0.2.7 开源基础库替换手写通用能力：MQTT 3.1.1 → `rumqttc 0.25.1`（rustls 注入保留 CA/mTLS/证书固定 + 手动 PUBACK）；Modbus TCP → `tokio-modbus 0.17`（FC03 读/FC06 写）；CSV 读写 → `csv 1.4`；token 摘要常量时间比较 → `subtle 2.6.1`；标准台账更新证据但仍 7 aligned / 5 partial / 6 gap（非认证）；234 tests；`../docs/V2-v0.2.7.md`；Gate 仍 NO-GO（developer 3/5，剩 BSM2 全厂+24 h soak）；

- v0.2.6 BSM2 单元内核审计修复：`RecycleStorage` 混合纳入 TSS、`temperature_mixing` 出口使用混合温度；公共 `bsm2_tss` 去重；`benchmark_reports()` 进程级 `OnceLock` 缓存；231 tests；`../docs/V2-v0.2.6.md`；Gate 仍 NO-GO（developer 3/5，剩 BSM2 全厂+24 h soak）；

- v0.2.5 BSM2 单元操作 Rust 内核：`aquapilot-model/src/bsm2_units.rs` 新增初沉池（Otterpohl/Freund）、理想浓缩池/脱水机、回流储存池；3 项单测对公开 `bsm2-python`/Matlab 参考值校核通过；`bsm2-units` 基准 6 条 gated TSS 行通过（单元级，不冒充全厂）；`bsm2-waterline` 仍 partial，`bsm2_full_plant` 仍因全厂动态耦合缺项 FAIL，24 h soak 仍未完成；230 tests；`../docs/V2-v0.2.5.md`、`../docs/cutover/auto-gate-v0.2.5.json`；

- v0.2.4 验收责任边界拆分：`scripts/cutover_gate_v3.py` 每项带 `owner=developer|site_owner`；BOD5 拆开发者模型证据（PASS）与现场实验室校验（PENDING_SITE_DATA）；新增物理 PLC/DCS 现场联调、正式标准认证两个 PENDING_SITE_DATA 现场门；summary 输出 developer/site_owner 分开状态（当前 developer 3/5，仅剩 BSM2 全厂与 24 h soak；site_owner 0/3 等使用方/第三方数据/硬件/证书）；生产 `verdict` 仍 NO-GO（全部门 PASS 才 GO）；`docs/ACCEPTANCE-RESPONSIBILITY.md`、`docs/cutover/auto-gate-v0.2.4.json`；
- v0.2.3 历史知识进入自动实验回归：`autolab.rs` 读取知识库 `decision_history`，对 `final_controls` 做 `FIELD_MAPPINGS` 互锁安全范围校验并取合法且历史可行的最低记录成本样本生成 `history_best_replay` 变体（在当前 ASM2d 全厂重算后参与排名/Pareto/回归门，不直接采信、不训练参数/权重、`simulation_only=true`/`field_write=false`）；响应新增 `history_context` 与检查 `historical_replay_evaluated`；`experiment` 知识证据、`autolab.completed` 审计带历史计数/来源；UI 自动实验卡新增 `#autolab-history-context` 行；`scripts/history_replay_e2e.py` release 实测重算成本 0.994023 vs 历史记录 0.945966、排名 #2/Pareto 前沿；证据 `docs/cutover/history-replay-autolab-v0.2.3.json`；`../docs/V2-v0.2.3.md`；
- v0.2.2 边界收口 II：`field_watchdog.rs` 增加 `spawn_with_interval` 与真实后台线程超时测试（1 s 超时真实锁存急停并审计）；`scripts/deadman_real_e2e.py`（release 2 s 超时/1 s 轮询，stale armed 心跳 1.01 s 锁存）、`scripts/field_modbus_e2e.py`（loopback 真实 Modbus TCP FC03/FC06 + 真实网关配置，AI 自动写 2 点 + 5/5 映射演练，7 帧 FC06、14 条写审计）、`scripts/rollback_drill.py`（旧 TS 健康 + V2 停启 + 旧数据哈希不变）、`scripts/benchmark_asm2d_30d.py`（当前默认全厂 30 d 六项达标，三本账闭合）；45 s smoke 9/9 周期、四类故障 verified、`completed_24h=false`；自动 gate `docs/cutover/auto-gate-v0.2.2.json` NO-GO 2/5（30 d 六项 + 回滚演练 PASS；BSM2/BOD5/24 h FAIL）；**非物理 PLC 现场验收**；`../docs/V2-v0.2.2.md`；
- v0.2.1 边界补齐与 v0.3.0 工具：`manual_confirm` 待确认清单持久化 `field_confirmations` + `GET/POST /api/v1/automation/field-confirmations[/{id}/confirm|reject]`（现场复核、失败回滚+急停锁存、`field.confirm.*` 审计）+ UI 待确认卡；`POST /api/v1/knowledge/backfill` 幂等只读归集历史实验/决策链 + UI 按钮；独立心跳 dead-man `field_watchdog.rs` + `field_heartbeat` 表（周期 arm/touch/disarm，超时锁存急停并审计，`field-state.deadman`）；`scripts/soak_v3.py`（连续 AI 周期+EKF+MPC、mock LLM 超时/传感器掉线/队列满载/服务重启四类故障、严格 wall-clock `completed_24h`、自动 gate）；`scripts/cutover_gate_v3.py`（5 项自动 Cutover Gate）；50 s smoke 37/37 周期、四类故障 verified、`field_write_runs=0`；自动 gate NO-GO 0/5；24 h 未跑满，Cutover 仍 NO-GO；`../docs/V2-v0.2.1.md`；
- v0.2.0 现场自动执行闭环：`field.rs` 把 AI 候选映射到 5 个网关设定点（新增 `anoxic.recirc`，共 11 个模拟点），策略 `simulation|read_only|dry_run|auto_with_guardrails|manual_confirm`（默认 simulation 兼容 v0.1.0）；`auto_with_guardrails` 经白名单/点位质量/硬上下限+联锁（temperature 5–40°C、KLa>0）/单周期限速/前置仿真后调用 `IndustrialHub::write` 两阶段审计写点，reason 含 `policy/dc/cycle/model/strategy/evidence`，失败整批不写并回滚已写点、持久化 `field_state.emergency_stop=true` 锁存；`POST /api/v1/automation/field-control` 支持急停/解除急停/设置策略，`GET /api/v1/automation/field-state` 只读，`AUTH_READ_PATHS` 37→38；AI 请求新增 `field_policy`/`field_fault`，summary/回放新增 `field_execution` 与真值化 `field_write`/`simulation_only`；release 6 周期自动写 5 点/4 写周期/0 拦截，单次通信超时回滚 1 点并锁存急停，急停后 0 执行/0 写入；模拟网关明确标注未接现场；`../docs/V2-v0.2.0.md`；
- v0.1.0 自动实验与策略回归门：`autolab.rs` 生成 4 个确定性控制变体（DO-0.5/内回流+0.5/PAC-10/组合），复用 ASM2d 全厂 runner/study/automation 计算排名与 Pareto；每次写 6 条带证据知识条目（4 hypothesis + experiment + strategy）；最佳可行变体在 normal/storm/low_temp/shock_load/fan_fault 5 情景回归门全部通过才 `accepted`，否则 `rejected`；AI 闭环 `automation.rs` 自动读取 `latest_accepted_strategy()` 并在 `model=asm2d` 时追加策略候选（与单变量/MPC 同场过护栏/EKF 守护，`strategy` 进回放）；新增 7 API path、`AUTH_READ_PATHS` 31→37、UI「3 · 自动实验与复盘知识库」卡与回放统计；release 1440 min 自动实验 0.076 s，组合变体成本 1.00941→0.89923（-10.92%）、TN 9.66→8.51、5/5 情景通过 accepted，随后 12 周期 AI 闭环第 1 周期执行策略（1.03093→0.99192、TN 9.64→8.50），12/12 执行、护栏 0、零越界、最终达标；`../docs/V2-v0.1.0.md`；
- 0.0.47 AI Conductor 联动 MPC + 闭环情景回归：`automation.rs` 在 asm2d + `mpc_enabled` 时调用 `mpc::solve` 生成 24 h/4 段多变量首步候选（AI 按 baseline 可行/曝气上限选 quality/balanced/energy 与 normal/storm/low_temp 情景），与单变量候选同场过 `verify_candidate` 护栏/EKF 守护；`ActionProposal`/周期摘要/步骤新增 `multi_control`/`rollback_controls`，summary 新增 `mpc_candidates_generated`/`mpc_executed`/`scenario`/`mpc_enabled`；`AutomationRequest` 新增 `mpc_enabled`、`scenario`（含 `fan_fault` 合成风机故障），OpenAPI/UI 同步；UI 回放显示「MPC 联动」和 MPC 多变量动作。release 24 周期：MPC 生成 10/执行 4、护栏 0、零越界、最终达标、2.15 s；12 周期 5 情景相对固定保持基线全部改善，自适应单变量对照为混合结果（shock_load 更好；normal/low_temp 成本略高但 TN 更低；storm 相同）；详见 `../docs/V2-0.0.47.md`；
- 0.0.46 MPC 内核 + 数值栈：新增 `mpc.rs`（ASM2d 线性化增益 MPC，5 控制量，24–72 h、2–8 段，上下限/每步限幅/软出水约束，Clarabel 内点 QP，nalgebra 装配，uom 单位校验）、`POST /api/v1/mpc/solve`/`pareto`（Operator，匿名 401/Viewer 403/越界 422）、AI 页签紧凑 MPC 卡；Pareto 按出水指数/曝气/PAC/WAS 非支配判定；normal/storm/low_temp(/shock_load) 情景复核 + CVaR50；首步全厂 ASM2d 复核失败安全回退，全部 `simulation_only=true field_write=false`；release 48 h 默认目标改善 9.25%、QP 12 迭代、robust=true；标准台账 7 aligned / 5 partial / 6 gap；详见 `../docs/V2-0.0.46.md`；
- 0.0.45 BSM1 官方 Table 6 闭合：`Asm1State::suspended_solids()` 改为 BSM1 标准 `0.75*(X_I+X_S+X_BH+X_BA+X_P)`，`with_particulate_tss` 同步缩放 `X_ND`；`bsm1-official` 24/24 门控通过（`S_NH 1.4066 vs 1.733`、`S_O 0.5168 vs 0.491`、`S_NO 11.0728 vs 10.415`、`TSS 12.6547 vs 12.5`，全部 ≤20%）；`bsm1-calibrated` 保持 withdrawn；标准台账 4 aligned / 5 partial / 6 gap；详见 `../docs/V2-0.0.45.md`；
- 0.0.44 工业标准对齐 I：ASM1 修正 `1/Y_A` 硝态氮与 `(i_XB+1/Y_A)` 氨氮同化；CSTR 氧传递解析积分；IWA/BSM Takács 二沉池（`v0_max=250`、`f_ns=0.00228`、`X_t=3000`、feed layer=5、质量守恒 <1e-8）；`bsm1-official` 24 门控 20 过 / 4 未过（`effluent.S_NH/S_O`、`aer3.S_NH/S_O`），旧 `bsm1-calibrated` 标记 withdrawn；import `bsm2-python 0.0.19`（BSD-3-Clause）5 个参考表作 parity oracle；新增 `GET /api/v1/standards/industrial`（15 项，2 aligned / 7 partial / 6 gap，`AUTH_READ_PATHS` 30→31）；UI 默认展开官方 BSM1；详见 `../docs/V2-0.0.44.md`、`../docs/INDUSTRIAL-STANDARDS.md`；
- 0.0.43 状态估计、软测量与传感器故障降级：`estimation.rs` 新增 ASM1 CSTR 12 状态 EKF（`EKF-ASM1-CSTR`，显式过程/测量噪声、Joseph 形式协方差、数值 Jacobian），输出 X_BH/X_BA/X_S 等隐藏状态与 10 个带 95% CI 的软测量（全部 `measured=false`）；clean 实测隐藏状态最大平均误差 0.997%、CI95 覆盖 100%、后验不确定度 10.4%、数据质量 100；注入 DO 卡死/NH4 漂移/COD 掉线/SS 越界/COD 偏置/复合故障均可定位到通道（检出 285/300/315/240/270 与复合 285/300/555 min）并输出 `degraded_hold_current`、诊断请求与标定实验请求（结构化，不自动排队）；CSV 体检新增连续缺测 `no_update`（不插值不补零）；`POST/GET /api/v1/estimation/runs` + `GET /api/v1/estimation/runs/{id}`（`AUTH_READ_PATHS` 28→30）、SQLite `estimation_runs`、`estimation.completed`/`estimation.diagnostic_requested` 审计；AI 闭环 `sensor_faults` 接入 EKF 守护，坏数据 3 周期 `executed_actions=0`/`estimation_blocks=3`/`initial==final`/零越界，正常对照 1 周期 `executed_actions=1`/守护允许；新增第 8 页签「状态估计」与 AI 页签故障注入下拉，390×844 无横向溢出，viewer 写按钮禁用；详见 `../docs/V2-0.0.43.md`；
- 0.0.42 严格基准、BOD5 与自动标定：BSM1 calibrated Table 6 门控通过、BSM1 official 诚实锁定失败（NH4/DO 等）、BSM2 水线 + AE/PE 范围报告（`official_parity=false`，显式列 9 项缺失模块）；ASM1/ASM2d 显式 BOD5 代理口径贯通快照/CSV/评分卡/报告/AI outcome，ADM1 明确缺失；CSV 导入 QC（别名/单位/重复/缺口/越界/卡值，不插值不补零）；有界 Levenberg–Marquardt + 弱 Tikhonov 正则自动标定（FIM、后验标准差、参数相关、可辨识性判定、持久队列/取消/重启恢复）；自动漂移检查超阈值只排队标定候选，`auto_applied=false`、`requires_approval=true`，不自动替换生产参数；新增 `GET /api/v1/benchmarks`、`/api/v1/datasets*`、`/api/v1/calibrations*` 与第七页签「基准标定」；补充接入 UCI Water Treatment Plant 真实公开数据（`GET /api/v1/datasets/public`，CC BY 4.0，30 天切片；导入 QC 100.0、drift 337.63%、0/4 可辨识如实报告）与移动端队列溢出修复；详见 `../docs/V2-0.0.42.md`；
- 0.0.8 结果决策层：`analysis.rs` 出水评分卡/告警/数据质量/日周聚合，detail 的 `analysis`、`daily.csv`、`weekly.csv`、报告章节和 UI 评分卡已接；评分卡只对出水限值打分，短时三本账未闭合单独告警；
- 0.0.14 自定义工况：ASM1 自由拓扑可按倍率/DO/KLa/温度注入工况，范围校验、可撤销，空字段跳过；
- 0.0.19 长模型取消与边界收口：ADM1、独立泥线、ASM2d+ADM1 回流闭环支持运行中取消（每积分步/每次迭代检查），取消映射为 `RunError::Cancelled`，不再把半截结果当成功；ADM1 与泥线在画布上提供只读物流摘要，自定义工况增加“将应用/空字段跳过”实时预览；新增旧版只读 API 别名 `/api/auth-required`、`/api/standards`、`/api/limits`，OpenAPI 22 paths；Cutover Gate 判定见 `../docs/CUTOVER.md`；
- 0.0.17 工业网关与安全边界：模拟 OPC UA/Modbus/MQTT 10 点位、SHA-256 写入审计、可选 Bearer/RBAC、按主体限流、local-evidence AI 解读与队列看门狗；详见 `../docs/V2-INDUSTRIAL.md`；
- 0.0.16 ASM2d 多系列画布：载入 `a2o-2train` 后出现系列 A/B 标签，逐系列编辑池体/回流/二沉池；自定义工况一次作用到所有系列，撤销/重做恢复整份配置；结果按总流量汇总，`docs/visual-multi-train-check.json` 记录 1 d 自定义验收；
- 0.0.15 ASM2d 自定义工况：同一面板接到 A2O 可视化工艺链，流量同时乘进水/内回流/RAS/WAS，温度改所有反应器；可撤销/重做；
- 0.0.13 告警解释：每条告警带证据、可能原因和建议动作，UI 可展开，`report.md` 同步追加解释；
- 0.0.12 拓扑撤销/重做：ASM1 画布增删节点/连接、工况注入、池型/边类型修改可撤销/重做，最多 50 步；
- 0.0.11 本机拓扑库：ASM1 自由拓扑可保存到浏览器 `localStorage`，列表载入/删除；保存前走本地检查 + 服务端编译；只存本机，不冒充服务端持久化；
- 0.0.10 自由拓扑工况：ASM1 画布提供 `高流量 ×1.5`（进水与所有连接同乘，保持节点流平衡）、`低 DO 胁迫`、`冬季 12°C`、`回到预设`；注入后仍走服务端编译；
- 0.0.9 自由拓扑：`POST /api/v1/topologies/validate` 编译任意 ASM1 `PlantTopology`；8 个 preset 新增 `asm1-three-stage`、`asm1-single`；UI 画布可增删节点、改参数、增删连接和回流边，底部显示服务端编译结果；`scripts/topology_journey.py` 验证 3 个预设 + 删除厌氧池后重连 + 1 d 运行；
- 代表性端到端矩阵：`scripts/coverage_v2.py` 11/11 通过，覆盖 5 个服务模型 + 5 类 A2O 工况，95.938 s；
- 五条角色旅程：`scripts/journeys_v2.py` 5/5 通过（暴雨、风机故障、三级过滤 what-if、7 d 周报、脏数据），3.513 s；`completed_24h=false`；
- 尚未完成：wall-clock 24 h soak（0.0.19 已启动，未出 summary）、Cutover 六项出水/三本账/studies API、ASM2d 任意分支管网、真实 OPC UA/Modbus/MQTT 现场连接、远程 AI Provider、MCP；PAC 仍为三价金属当量模型，三级过滤为理想化边界单元。

30 天 A2O ASM2d 实测（`fixtures/a2o-asm2d.json`）：

| 指标 | 实测 |
| --- | --- |
| 出水 COD | 44.41 mg/L |
| 出水 S_S | 1.347 mg/L |
| 出水 NH4-N | 0.771 mg/L |
| 出水 NO3-N | 8.094 mg/L |
| 出水 TN | 9.767 mg/L |
| 出水 TP | 1.004 mg/L |
| 出水 SS | 11.44 mg/L |
| 二沉池 feed / underflow / overflow TSS | 3093.95 / 6056.61 / 11.44 mg/L |
| COD 账残差 | 2.13%（closed） |
| N 账残差 | 1.09%（closed） |
| P 账残差 | 1.52%（closed） |

两系列各 500 m3/h、反应器与二沉池按 1/2 缩放后，汇总出水与三本账残差与单系列一致，证明多系列汇总路径可用。

回流闭环 30 天实测（`asm2d-loop`，浓缩溢流 + 滤液合并回流）：

| 指标 | 实测 |
| --- | --- |
| 迭代 / 回流 | 4 次收敛，19.884 m3/h |
| 回流 COD / N / P | 1366.3 / 202.709 / 160.359 mg/L |
| A2O 出水 COD / TN / TP / SS | 53.61 / 10.587 / 3.872 / 11.69 mg/L |
| 消化 pH / 沼气 / CH4 | 7.884 / 1093.6 m3/d / 60.4% |
| 泥饼 / 滤液 | 2.78 m3/d / 117.22 m3/d |
| 整厂 COD / N / P 残差 | -1.03% / 2.19% / 0.71%，均 closed |

60 天稳态检查：整厂 COD / N / P 残差 -1.64% / 1.15% / 0.40%，均 closed；A2O 出水 TP 3.555 mg/L。P 质量账已闭环，但单靠生物除磷出水 TP 仍高。

PAC 40 mg/L 回流闭环 30 天实测（`fixtures/a2o-asm2d-pac.json`）：

| 指标 | 实测 |
| --- | --- |
| 迭代 / 回流 | 6 次收敛，19.883 m3/h |
| PAC 产品 / Al / X_MeOH 当量 | 979.1 / 155.5 / 616.2 kg/d |
| 净化学除磷 | 1,751.8 kg / 30 d |
| A2O 出水 COD / TN / TP / SS | 52.09 / 10.541 / 1.760 / 11.83 mg/L |
| 消化 pH / 沼气 / CH4 | 7.885 / 1101.3 m3/d / 60.4% |
| 泥饼 / 滤液 | 2.80 m3/d / 117.20 m3/d |
| 整厂 COD / N / P 残差 | -1.11% / 2.14% / 1.31%，均 closed |

PAC 把回流闭环的出水 TP 从 3.872 压到 1.760 mg/L，降幅约 55%；但 1.760 仍高于常见排放限值，且 PAC 模型使用 ASM2d 默认三价金属（Fe(OH)3/FePO4）质量系数，未区分 Al/Fe 形态。因此这只是 PAC 基础投加与化学除磷，不是“TP 达标”或完整 V2-2 验收。

PAC 20 mg/L + 三级过滤（90% TSS、70% PO4 抛光）回流闭环 30 天实测（`fixtures/a2o-asm2d-pac-tertiary.json`）：

| 指标 | 实测 |
| --- | --- |
| 迭代 / 回流 | 5 次收敛，19.884 m3/h |
| PAC 产品 / Al / X_MeOH 当量 | 489.5 / 77.8 / 308.1 kg/d |
| 净化学除磷 | 1,059.0 kg / 30 d |
| 三级过滤 TSS / PO4 捕集 | 11.77 → 1.18 mg/L；PO4 抛光 126.6 kg/30 d |
| A2O 出水 COD / NH4-N / TN / TP / SS | 41.66 / 0.617 / 10.073 / 0.387 / 1.18 mg/L |
| 消化 pH / 沼气 / CH4 | 7.885 / 1,098 m3/d / 60.4% |
| 泥饼 / 滤液 | 2.79 m3/d / 117.21 m3/d |
| 整厂 COD / N / P 残差 | -1.07% / 2.16% / 1.29%，均 closed |

三级过滤把回流闭环的 TP 从 PAC 40 的 1.760 进一步压到 0.387 mg/L；COD 41.66、SS 1.18、NH4-N 0.617、TN 10.073 也低于 GB 18918 一级 A 的常见限值（COD 50、SS 10、NH4-N 5、TN 15、TP 0.5）。BOD、粪大肠菌群、色度等未建模，不能宣称全指标合规。

V2-2 出水门按“关键指标 + 三本账闭合”验收通过；三级过滤是理想化颗粒捕集 + 经验 PO4 抛光效率，没有滤池反冲洗水力学、滤料级配和 Al/Fe 形态区分。捕集固体与抛光 P 计入 `waste_kg`，整厂 `cake_kg` 含滤饼，不等同于泥线脱水机泥饼。

![V2 30 天质量账 dashboard](../docs/screenshots/v2-30d-dashboard.png)

![V2 PAC 回流闭环 dashboard](../docs/screenshots/v2-pac-loop-dashboard.png)

![V2 三级过滤回流闭环 dashboard](../docs/screenshots/v2-tertiary-loop-dashboard.png)

## 运行

服务（HTTP + SSE，默认 `127.0.0.1:5173`）：

```bash
cd rust-v2
cargo run -q -p aquapilot-cli -- serve --bind 127.0.0.1:5173 --db ./aquapilot.sqlite --queue-capacity 32
```

打开编排台：

```bash
cd rust-v2
cargo run -q -p aquapilot-cli -- serve --bind 127.0.0.1:5173 --db ./aquapilot.sqlite
# 浏览器打开 http://127.0.0.1:5173/
```

API 契约见 [`../docs/V2-API.md`](../docs/V2-API.md)，交互说明见 [`../docs/V2-UI.md`](../docs/V2-UI.md)。备份：

```bash
cd rust-v2
cargo run -q -p aquapilot-cli -- backup --db ./aquapilot.sqlite --out ./aquapilot-backup.sqlite
```

60 s soak smoke：

```bash
cd ..
python3 scripts/soak_v2.py --duration 60 --interval 2
```

24 h soak 尚未执行；正式命令为：

```bash
python3 scripts/soak_v2.py --duration 86400 --interval 30 \
  --summary docs/soak-24h-summary.json --keep-db
```

不要用 smoke 结果冒充 24 h 验收。

代表性矩阵：

```bash
cd ..
python3 scripts/coverage_v2.py --summary docs/coverage-matrix.json
python3 scripts/journeys_v2.py --summary docs/journeys-v2.json
```

矩阵 11/11 通过，覆盖 `asm1`、`asm2d`、`asm2d-adm1-loop`、`adm1`、`sludge-line` 与 5 类 A2O 工况；它证明链路分支可跑，不证明 24 h 内存/句柄稳定。

仿真 CLI：

```bash
cd rust-v2
cargo run -p aquapilot-cli -- validate fixtures/single-aerobic.json
cargo run -p aquapilot-cli -- simulate fixtures/single-aerobic.json --minutes 1440
cargo run -p aquapilot-cli -- simulate fixtures/three-stage.json --minutes 1440 --out /tmp/three-stage.json
cargo run -p aquapilot-cli -- simulate fixtures/bsm1-like.json --minutes 43200 --params default --out /tmp/bsm1-30d.json
cargo run -p aquapilot-cli -- simulate fixtures/bsm1-official.json --minutes 43200 --params bsm1 --out /tmp/bsm1-official-30d.json
cargo run -p aquapilot-cli -- simulate fixtures/bsm1-calibrated.json --minutes 43200 --params bsm1-cal --out /tmp/bsm1-calibrated-30d.json
cargo run -p aquapilot-cli -- asm2d fixtures/a2o-asm2d.json --minutes 43200 --out /tmp/a2o-asm2d-30d.json
cargo run -p aquapilot-cli -- asm2d-parallel fixtures/a2o-asm2d-2train.json --minutes 43200 --out /tmp/a2o-asm2d-2train.json
cargo run -p aquapilot-cli -- adm1 fixtures/adm1-tutorial.json --days 10 --dt 0.002 --out /tmp/adm1.json
cargo run -p aquapilot-cli -- sludge-line fixtures/adm1-sludge-line.json --days 20 --dt 0.002 --out /tmp/adm1-sludge.json
cargo run -p aquapilot-cli -- asm2d-sludge fixtures/a2o-asm2d.json --minutes 43200 --sludge-days 20 --out /tmp/a2o-sludge.json
cargo run -p aquapilot-cli -- asm2d-loop fixtures/a2o-asm2d.json --minutes 43200 --dt 1 --sludge-days 30 --sludge-dt 0.002 --max-iterations 6 --relaxation 1.0 --out /tmp/a2o-loop.json
cargo run -p aquapilot-cli -- asm2d fixtures/a2o-asm2d-pac.json --minutes 43200 --out /tmp/a2o-pac.json
cargo run -p aquapilot-cli -- asm2d-loop fixtures/a2o-asm2d-pac.json --minutes 43200 --dt 1 --sludge-days 30 --sludge-dt 0.002 --max-iterations 6 --relaxation 1.0 --out /tmp/a2o-loop-pac.json
cargo run -p aquapilot-cli -- asm2d fixtures/a2o-asm2d-pac-tertiary.json --minutes 43200 --out /tmp/a2o-pac-tertiary.json
cargo run -p aquapilot-cli -- asm2d-loop fixtures/a2o-asm2d-pac-tertiary.json --minutes 43200 --dt 1 --sludge-days 30 --sludge-dt 0.002 --max-iterations 8 --relaxation 1.0 --out /tmp/a2o-loop-pac-tertiary.json
```

质量门：

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## 目录

```text
rust-v2/
├── crates/aquapilot-domain
├── crates/aquapilot-model
├── crates/aquapilot-engine
├── crates/aquapilot-service
├── crates/aquapilot-cli
└── fixtures/
```

## 边界

- 单池和串联池都是固定体积 CSTR；入流按流量加权混合；出流按显式连接流量计。
- `dt` 上限 1 min；负值/非有限值在物理下界钳制并输出 `ASM1_STATE_CLAMPED` 诊断。
- 二沉池是 10 层有限体积 Takács 风格模型；RAS 底流按缺氧处理（DO 置 0），WAS 进沉泥汇。
- ASM1 COD 账只做到“进水/出水/排泥/库存变化/未解释项”，氧化项尚未入账，因此**不声称闭合**。
- ASM2d A2O、ADM1 泥线、PAC + 三级过滤回流闭环的整厂 COD/N/P 三本账在 30 天 fixture 均闭合；闭合是质量账闭合，不等于全指标合规。
- PAC 以产品 Al2O3 品位换算 Al，再按 `107/27` 映射为 `X_MeOH` 当量；化学沉淀沿用 ASM2d 默认 `3.45 g X_MeOH / g P` 与 `4.87 g X_MeP / g P` 系数。未区分 Al/Fe 形态。
- 三级过滤按固定 TSS 捕集率与经验 PO4 抛光效率计算，捕集固体计入 `waste_kg`；未建模反冲洗水、滤料级配和过滤压头，不能当作详细滤池设计。
- 服务是单进程、单 worker 的持久队列；`asm2d-adm1-loop`/`adm1`/`sludge-line` 的模型调用不可中断，运行中取消只能在当前运行结束后收口。
- 服务首版无 Bearer/RBAC、无 MCP、无 WebSocket；实时状态用 SSE `/api/v1/experiments/{id}/events`。
- 未完成：24 h soak、界面、工业接口；官方 BSM1 参数集仍未全部通过 Table 6，只有校准候选在 ±20% 内通过。
