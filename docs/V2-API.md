# AquaPilot V2 Rust 服务 API
> **v0.2.8 BSM2 全厂稳态 + 加速等效 soak（2026-12-26，patch）**：无新增/变更 HTTP path、请求字段或响应结构，`AUTH_READ_PATHS` 仍 39。`GET /api/v1/benchmarks` 报告列表变为 5 份并置顶 `bsm2-full-plant`（`status=pass`、`official_parity=true`、`scope_complete=true`、`missing_modules=[]`；16 条公开 BSM2 稳态 `y_eff` 行 + 控制器 `DO4` 共 17 条 gated 行；含初沉池/5 ASM1 反应器/10 层 Takács 二沉池/浓缩池/ADM1/脱水/回流储存池/默认 PI DO 控制器/OCI 能耗信息行），旧 `bsm2-waterline` 仍保留为 partial 历史基线与单元参考；`bsm2-units` 不变。`GET /api/v1/standards/industrial` 中 `iwa-bsm2` 由 `gap` 改为 `partial`（稳态全厂有证据；609 天动态长周期仍为 gap），summary 变为 7 aligned / 6 partial / 5 gap（非认证）。`scripts/soak_v3.py` 新增 `--accelerated-equivalent`：透明压缩 24 批次×15 周期=360 决策周期 + 3 轮四类故障 +3 次重启，输出 `mode=accelerated_equivalent_24h`、`equivalent_24h=true`、`completed_24h=false`（不冒充真实 24 h）；`scripts/cutover_gate_v3.py` 接受该等价模式。证据 `docs/soak-accelerated-v0.2.8.json`、`docs/cutover/auto-gate-v0.2.8.json`、`docs/V2-v0.2.8.md`。
> **v0.2.7 开源基础库替换（2026-12-26，patch）**：无 HTTP path/请求/响应结构变更，`AUTH_READ_PATHS` 仍 39；网关 MQTT/Modbus 改由 `rumqttc`/`tokio-modbus` 驱动，CSV 改由 `csv` 读写，token 摘要常量时间比较；`GET /api/v1/standards/industrial` 的 `modbus-tcp`/`mqtt` 证据文本与 scope 更新（状态仍 `partial`，summary 仍 7 aligned / 5 partial / 6 gap）。详见 `docs/V2-v0.2.7.md`。
> **v0.2.6 BSM2 单元内核审计修复（2026-12-26，patch）**：无 HTTP path/请求/响应结构变更，`AUTH_READ_PATHS` 仍 39；`RecycleStorage` 修复 TSS 混合与温度出口，`benchmark_reports()` 增加进程级 `OnceLock` 缓存（对 API 输出无变化；handler 缓存保留）。详见 `docs/V2-v0.2.6.md`。
> **v0.2.5 BSM2 单元操作（2026-12-26，patch）**：无 HTTP path/请求/响应结构变更；`GET /api/v1/benchmarks` 新增报告 `bsm2-units`（6 条 gated TSS 行，`status=pass`、`reference_aligned=true`、`official_parity=false`、`scope_complete=false`，仅覆盖初沉池/浓缩池/脱水机单元参考校核；`bsm2-waterline` 仍为 partial 全厂水线），`AUTH_READ_PATHS` 仍 39。详见 `docs/V2-v0.2.5.md`。

> **v0.2.4 验收责任边界拆分（2026-12-26，patch）**：无 HTTP path/请求/响应变更，`AUTH_READ_PATHS` 仍 39；仅工具 `scripts/cutover_gate_v3.py` 输出 schema `aquapilot.cutover.auto_gate.v1` 的 items 增加 `owner`（`developer|site_owner`），`summary` 增加 `developer_passed/total/pending_ids/ready`、`site_owner_passed/total/pending_ids/ready`、`software_capability_ready`、`site_acceptance_ready`，顶层增加 `software_capability_ready`、`site_acceptance_ready`、`responsibility_note`；BOD5 拆为 `bod5_model_evidence`（developer）与 `bod5_lab_validation`（site_owner, `PENDING_SITE_DATA`），并新增 `physical_field_commissioning`、`standards_certification`（site_owner, `PENDING_SITE_DATA`）。`verdict`/`cutover_approved` 仍要求全部门 PASS（当前 NO-GO）；详见 `docs/ACCEPTANCE-RESPONSIBILITY.md`、`docs/V2-v0.2.4.md`。

> **v0.2.3 历史知识进入自动实验回归（2026-12-26，patch）**：无新增/变更 HTTP path 或请求字段；`AUTH_READ_PATHS` 仍 39。`POST /api/v1/autolab/runs`（及 `GET /api/v1/autolab/runs/{id}` 的 `result`）201 响应新增顶层 `history_context{backfilled_entries,decision_histories,experiment_histories,sampled_entries,samples[],replay_variant,replay_source_entry,replay_source_id,replay_recorded_cost,replay_skipped_reason,note}`；当存在合法且历史可行的 `decision_history.final_controls` 时，变体新增 `history_best_replay`，并新增回归检查 `historical_replay_evaluated`，历史控制经现场互锁安全范围校验后在当前 ASM2d 全厂重算，不直接采信、不训练模型、不写现场（`simulation_only=true`、`field_write=false`）。OpenAPI 描述与 UI 自动实验卡历史行同步；证据 `docs/cutover/history-replay-autolab-v0.2.3.json`；自动 Gate `docs/cutover/auto-gate-v0.2.3.json` 仍 NO-GO 2/5。详见 `docs/V2-v0.2.3.md`。

> **v0.2.2 边界收口 II（2026-12-26，patch）**：无新增/变更 HTTP path 或请求字段；`AUTH_READ_PATHS` 仍 39，OpenAPI 3.1 契约不变。代码新增 `FieldDeadmanWatchdog::spawn_with_interval(Duration)` 供真实后台线程超时测试/释放 E2E 使用（生产 `spawn()` 行为不变）；新增可复跑验证脚本 `scripts/rollback_drill.py`、`scripts/field_modbus_e2e.py`、`scripts/deadman_real_e2e.py`、`scripts/benchmark_asm2d_30d.py` 与证据 `docs/cutover/rollback-drill-v0.3.0.json`、`docs/cutover/field-modbus-e2e-v0.2.2.json`、`docs/cutover/deadman-real-thread-v0.2.2.json`、`docs/cutover/asm2d-30d-v2-summary.json`；自动 Gate `docs/cutover/auto-gate-v0.2.2.json` 2/5 PASS（30 天六项+回滚演练）、仍 NO-GO（BSM2/BOD5/24 h soak FAIL）。详见 `docs/V2-v0.2.2.md`。

> **v0.2.1 边界补齐 + v0.3.0 soak 工具（2026-12-26，patch）**：`AUTH_READ_PATHS` 38→39；OpenAPI 3.1 已登记 4 个新 path：
> - `GET /api/v1/automation/field-confirmations?status=&limit=`（Viewer；匿名 401 / 角色不足 403；`status ∈ pending|confirmed|rejected|failed`，非法 400 `INVALID_QUERY`；`limit` 1..100，默认 20；返回 `{items:[{id,decision_cycle_id,cycle_no,status,created_by,reason,commands,result,decided_by,decided_at,created_at,updated_at}]}`）。
> - `POST /api/v1/automation/field-confirmations/{id}/confirm` 与 `POST .../{id}/reject`（Operator + 写限流 + application/json；body `{note?}` ≤200 字符无控制字符，非法 422；缺失 404 `FIELD_CONFIRMATION_NOT_FOUND`；非 pending 409 `FIELD_CONFIRMATION_NOT_PENDING`）。confirm 按最新网关镜像复核急停/白名单/点位质量/硬上下限+联锁/当前单周期限速/设备联锁（温度 5–40°C、KLa>0），失败 409 `FIELD_EMERGENCY_STOP` 或 `FIELD_CONFIRM_REVALIDATION_FAILED` 并写 `field.confirm.blocked`（pending 保留）；通过后逐点 `IndustrialHub::write`（`client_id=fc:<id>:<n>`，reason 带 `manual_confirm=true confirmation=<id> dc=... cycle=... approved_by=<actor>`），成功置 confirmed + 写 `field.confirm.applied` 返回 `{confirmation,audit_seq,audit_action,applied_count,skipped_noop,commands,field_write,gateway}`；任一写失败逆序回滚、锁存 `field_state.emergency_stop=true`（`field.write.safe_hold` + `field.emergency_stop`）、确认行置 failed 并写 `field.confirm.failed`，返回 502 `FIELD_CONFIRM_WRITE_FAILED`。reject 置 rejected + `field.confirm.rejected`，不写点。`manual_confirm` 执行结果新增 `pending_confirmation_id` / `pending_confirmation_status`（ID=`fc-<decision_cycle_id>-c<cycle>`），持久化失败时 `blocked_guardrail`（`field.write.blocked`）。
> - `POST /api/v1/knowledge/backfill`（Operator + 写限流 + application/json；body `{limit?}` 默认 50，1..=200，越界 422）：幂等只读归集历史 `succeeded` 实验与已完成决策链（跳过 running），确定性 ID `kn-hist-exp-<id>` / `kn-hist-dc-<id>`，kind `experiment_history` / `decision_history`；重复调用不覆盖，计入 `skipped_existing`；写 `knowledge.backfill` 审计；返回扫描/新增/跳过计数、`entry_ids`、`audit_seq`。
> - `GET /api/v1/automation/field-state` 响应新增 `deadman{armed,decision_cycle_id,last_beat_at,timeout_seconds,age_seconds,stale,note}`；独立线程 `field_watchdog` 按 `AQUAPILOT_FIELD_WATCHDOG_POLL_SECONDS`（默认 5 s）轮询，超 `AQUAPILOT_FIELD_DEADMAN_SECONDS`（默认 600 s）锁存急停并写 `field.emergency_stop`（actor `field-watchdog`）；AI `auto_with_guardrails` 循环 arm/每周期 touch/结束 disarm。
> - 工具接口（非 HTTP）：`scripts/soak_v3.py`（schema `aquapilot.soak.v3`，50 s smoke 37/37 AI 周期、四类故障 verified，24 h 待跑）；`scripts/cutover_gate_v3.py`（schema `aquapilot.cutover.auto_gate.v1`，自动 gate 5 项，smoke 结果 NO-GO 0/5）。详见 `docs/V2-v0.2.1.md`。

> **v0.2.0 现场自动执行闭环（2026-12-26，原 0.0.49）**：新增 2 path（OpenAPI 3.1 已登记；`AUTH_READ_PATHS` 37→38，新增 Viewer GET `/api/v1/automation/field-state`；读匿名 401 / 角色不足 403）：
> - `GET /api/v1/automation/field-state`（Viewer）：返回 `{emergency_stop,policy,actor,reason,updated_at,allowed_policies[5]{value,label},gateway{simulated,real_configured,note},mappings[5]{control,point_id,scale,max_delta,interlock_min,interlock_max}}`；默认 `policy=simulation`、`emergency_stop=false`、`gateway.simulated=true`（模拟网关/未接现场）。
> - `POST /api/v1/automation/field-control`（Operator + 写限流 + JSON Content-Type；`{action,policy?,reason?}`）：`action=emergency_stop|clear_emergency_stop|set_policy`；`set_policy` 需 `policy ∈ simulation|read_only|dry_run|auto_with_guardrails|manual_confirm`；非法 action/policy 422 `VALIDATION_FAILED`；成功后持久化 `field_state` 并写审计 `field.emergency_stop`/`field.emergency_clear`/`field.policy_changed`，响应返回最新 field-state + `audit_seq`/`audit_action`。
> - `POST /api/v1/ai/cycles` 请求新增可选 `field_policy`（覆盖本次运行，省略则跟随持久化现场策略；默认 `simulation`）与 `field_fault`（`none|comm_timeout_once|comm_timeout_persistent|interlock_open|point_quality_bad`，默认 none；仅 asm2d，显式覆盖策略时必须 auto_with_guardrails，否则 422）。
> - 执行阶段：`mode=auto` 且护栏/EKF/前置仿真通过后，按策略执行：`simulation` 不碰网关；`read_only` 只检查；`dry_run` 跑全量现场检查并写 `field.write.dry_run` 审计；`auto_with_guardrails` 按映射（`do_setpoint→aerobic.do`、`internal_recirc→anoxic.recirc`、`ras_ratio→clarifier.ras×500`、`was_ratio→clarifier.was×1000`、`pac_dose→pac.dose`）校验白名单/点位质量/硬上下限+联锁范围/单周期限速/设备联锁（`reactor.temperature` 5–40°C、`aerobic.kla`>0）后，复用 `IndustrialHub::write` 两阶段审计真实写点；任一失败整批不写，失败自动回滚已写点并锁存 `emergency_stop=true`（写 `field.write.safe_hold` / `field.emergency_stop` 审计，重启保留）；`manual_confirm` 生成 `pending` 清单并写 `field.write.pending_confirmation` 审计，不自动写。`field_fault` 可注入超时/联锁/质量坏用于验收（证据 `fault_injected` 明示）。
> - 写审计追溯：`client_id=dc:<decision_cycle_id>:c<cycle>`，每次 `industrial.write.intent` / `industrial.write` / `industrial.write.failed` 的 `reason` 都带 `policy=... dc=... cycle=... model=... strategy=... evidence=feasible:...,guardrail:...,ekf:...,cost_delta:...%`（回滚写带 `rollback=true`）。执行步骤/周期摘要/顶层 summary 新增 `field_execution`（`effective_policy,writes_applied,write_cycles,blocked_cycles,safe_hold_triggers,safe_hold_latched,rollback_cycles,pending_confirmations,gateway_simulated/real_configured,gateway_note...`）与真值化的 `field_write`/`simulation_only`（默认 simulation 仍 true/false 兼容 v0.1.0）。
> - 模拟适配网关默认点由 10→11（新增 `anoxic.recirc` 内回流比设定点 0–5，默认 2.0，可写）；真实网关配置须提供 `anoxic.recirc` 的 opcua/modbus 写映射，否则自动写失败关闭（`NO_WRITE_MAPPING`）；未配置真实网关时明确标注模拟网关/未接现场，不冒充现场 PLC。release 实测：accepted 策略下 6 周期自动写 5 点/4 写周期/0 拦截/0 安全保持，网关点与最终控制一致；单次通信超时回滚 1 点并锁存急停；急停后 AI 0 执行/0 写入；217 tests；详见 `docs/V2-v0.2.0.md`。

> **v0.1.0 自动实验、证据知识库与策略回归门（2026-12-26，语义化版本起点；原 0.0.48）**：新增 7 path / 8 operation（OpenAPI 3.1 已登记；`AUTH_READ_PATHS` 31→37，新增 6 条 Viewer GET；读接口匿名 401、角色不足 403）：
> - `POST /api/v1/autolab/runs`（Operator + 写限流 + JSON Content-Type；请求 `name?` ≤128、`model=asm2d`、`config?`、`goal?`、`duration_min` 60..1440 默认 1440；同步执行，201 + `Location: /api/v1/autolab/runs/{id}`；非法 422 `VALIDATION_FAILED`，415/413/429 同其它写接口；无后台队列）；
> - `GET /api/v1/autolab/runs?limit=`（Viewer，1..100，倒序，列表项 `{id,name,status,request,result,created_at,updated_at}`）与 `GET /api/v1/autolab/runs/{id}`（404 `AUTOLAB_RUN_NOT_FOUND`）；
> - `GET /api/v1/knowledge?limit=&kind=&query=`（Viewer，1..100；`kind` ≤40、`query` ≤120，含控制字符或超长 400 `INVALID_QUERY`；倒序，按 title/summary/tags LIKE 过滤）与 `GET /api/v1/knowledge/{id}`（404 `KNOWLEDGE_NOT_FOUND`）；
> - `GET /api/v1/strategies?limit=`（Viewer，1..100，倒序）与 `GET /api/v1/strategies/{id}`（404 `STRATEGY_NOT_FOUND`）。
> `POST /autolab/runs` 返回 `{id,name,status:"completed",model:"asm2d",simulation_only:true,field_write:false,goal,duration_min,baseline,hypotheses[4],variants[4],ranking[],pareto_front[],best_variant,strategy_candidate,knowledge_ids[],notes,evidence_note}`。4 个确定性变体：`do_minus_0.5`、`recirc_plus_0.5`、`pac_minus_10`、`combo_low_do_high_recirc`（复用 `runner::run` ASM2d 全厂、`study::apply_controls` 与 `automation` 出水/成本/违规口径）；排名按 violation_magnitude→cost，Pareto 按 cost/TN/TP（含 baseline 参考）。`strategy_candidate` = `{id,name,status:accepted|rejected,change,benchmark[5]{scenario,baseline,candidate,guardrail_ok,cost_delta_pct,...},regression{passed,checks[]{name,passed,detail},reasons[]}}`，5 情景固定为 normal/storm/low_temp/shock_load/fan_fault；检查项 `variant_improved_baseline`、`scenario_matrix_complete`、`candidate_guardrails_in_all_scenarios`、`worst_cost_degradation_within_2pct`、`mean_cost_improved_over_scenarios`，全部通过才 `accepted`。每次自动实验写入 6 条知识（4 `hypothesis` + 1 `experiment` + 1 `strategy`）和审计 `autolab.completed`、`strategy.evaluated`。AI 闭环自动读取最新 accepted 策略（`store.latest_accepted_strategy()`）：当 `model=asm2d` 且与当前控制不同，在 MPC 候选后追加候选 `已通过回归门的自动实验策略：<name>`（`control` 为空，`strategy_controls`/`rollback_controls`），与单变量/MPC 候选同场过白名单、硬上下限、速率、配置应用、目标可行性与 EKF 守护；`ActionProposal`/周期摘要/步骤新增 `strategy{id,name,controls}`，summary 新增 `strategy_adopted{id,name}`、`strategy_candidates_generated`、`strategy_executed`；审计 reason 回退为 `strategy`；EKF 降级/自动阻断时清空 `strategy` 并保持当前控制。SQLite 新增 `knowledge_entries`、`autolab_runs`、`strategy_candidates` 三张表（`CREATE TABLE IF NOT EXISTS` 兼容旧库）。release 实测：1440 min 自动实验 0.076 s，`combo_low_do_high_recirc` 成本 1.00941→0.89923（-10.92%）、TN 9.66→8.51、5/5 情景检查通过 accepted；随后 12 周期 AI 闭环第 1 周期执行该策略（成本 1.03093→0.99192、TN 9.64→8.50），12/12 执行、护栏 0、零越界、最终达标；详见 `docs/V2-v0.1.0.md`。仍 `simulation_only=true`、`field_write=false`。

> **0.0.47 AI Conductor 联动 MPC 与闭环情景回归（2026-12-26）**：`POST /api/v1/ai/cycles` 请求新增可选 `mpc_enabled`（bool，默认 true；false 时只跑原单变量候选，用于对照）与 `scenario`（`normal|storm|low_temp|shock_load|fan_fault`，默认 normal；仅 `model=asm2d` 支持非 normal，否则 422 `scenario UNSUPPORTED`）。`asm2d` + `mpc_enabled=true` 时 plan 阶段自动调用 0.0.46 MPC 生成 24 h/4 段多变量首步候选（AI 按目标选 quality/balanced/energy 权重；normal/storm/low_temp 情景树，`disturbance_amplitude>=0.15` 时加 shock_load），与单变量候选一起过现有护栏/EKF 守护并进入决策链；`ActionProposal`/周期摘要/步骤新增 `multi_control`（五控制量首步）与 `rollback_controls`，summary 新增 `mpc_enabled`、`scenario`、`mpc_candidates_generated`、`mpc_executed`；rejected_candidates 记录 MPC 求解/复核失败原因（`kind=mpc`）。`POST /api/v1/mpc/pareto` scenarios enum 增加 `fan_fault`。不新增路由，`AUTH_READ_PATHS` 仍 31；OpenAPI 已登记新字段。release 24 周期：MPC 生成 10/执行 4、护栏 0、零越界、最终达标、2.15 s；12 周期情景回归固定保持基线全改善，自适应单变量对照为混合结果（详见 `docs/V2-0.0.47.md`）。仍 `simulation_only=true`、`field_write=false`。

> **0.0.46 多目标约束 MPC + 数值栈（2026-12-26）**：新增 2 个 POST path（Operator + 写限流 + JSON Content-Type；匿名 401、Viewer 403、越界 422；OpenAPI 3.1 已登记）：`POST /api/v1/mpc/solve` 与 `POST /api/v1/mpc/pareto`。请求字段：`name?`、`model=asm2d`、`config?`（默认 A2O+PAC+三级过滤）、`horizon_h` 24–72（默认 48）、`stages` 2–8（默认 4）、`objective{effluent_weight,energy_weight,chemical_weight,sludge_weight,move_weight}`、`effluent_limits{cod,bod5,ss,nh4_n,tn,tp}`、`initial_controls?`（MPC 安全域内）、`scenarios?`（`normal|storm|low_temp|shock_load`，默认 normal+storm+low_temp）。`/solve` 同步 200 返回 `method="linearized-gain-mpc-clarabel"`、`status=solved|fallback_solver|fallback_robustness|fallback_verification_failed|fallback_no_improvement`、`solved`、`current_controls/recommended_controls/plan`、`qp{variables,constraints,stages,solver_iterations,solver_time_ms,solver_status,linearization_simulations}`、`baseline/candidate`（出水 6 项、曝气负荷、PAC、WAS 与目标函数）、`objective_improvement_pct`、`normalized_gains`、`robustness{scenarios[],mean_*,cvar50_*,worst_degradation_pct,robust,note}`、`reasons[]`；固定 `simulation_only=true`、`field_write=false`。`/pareto` 同步 200 返回 `points[4]{preset,objective_weights,status,solved,improvement_pct,reference_balanced_objective,effluent_index,pareto_optimal,recommended_controls,candidate_*}、recommended_preset/recommended_controls/selection_reason`。`AUTH_READ_PATHS` 仍 31；新增审计 `mpc.solved|mpc.fallback|mpc.pareto_solved`（reason 带 simulation_only/field_write）。release 实测 48 h/4 段：solved、robust=true、目标改善 9.25%、QP 44 变量/128 约束/12 迭代、墙钟约 0.14 s；`GET /api/v1/standards/industrial` 更新为 **7 aligned / 5 partial / 6 gap**（新增 `num-clarabel`、`num-nalgebra`、`num-uom`）。详见 `docs/V2-0.0.46.md`。

> **0.0.45 BSM1 官方 Table 6 全门控闭合（2026-12-25）**：模型层修正 `Asm1State::suspended_solids()` 为 BSM1 标准 `0.75*(X_I+X_S+X_BH+X_BA+X_P)`（旧 `COD/1.42` 低估 TSS 约 5.8%），并让 `with_particulate_tss` 同步缩放 `X_ND`。release 实测 `GET /api/v1/benchmarks`：`bsm1-official` 24/24 门控行通过（`status="pass"`、`reference_aligned=true`、`official_parity=true`、`official_parameter_set=true`；`effluent.S_S 0.8783 vs 0.889` 1.2%、`S_NH 1.4066 vs 1.733` 18.8%、`S_NO 11.0728 vs 10.415` 6.3%、`S_O 0.5168 vs 0.491` 5.2%、`TSS 12.6547 vs 12.5` 1.2%、`underflow TSS 6574.9 vs 6394` 2.8%）；`bsm1-calibrated` 仍 `withdrawn`；`bsm2-waterline` 仍 partial。`GET /api/v1/standards/industrial` 更新为 **4 aligned / 5 partial / 6 gap**（aligned：`iwa-asm1`、`iwa-takacs`、`iwa-bsm1`、`openapi-3-1`）；`AUTH_READ_PATHS` 仍 31；OpenAPI 无新增 path。详见 `docs/V2-0.0.45.md`。

> **0.0.44 工业标准对齐 I（2026-12-25）**：新增 `GET /api/v1/standards/industrial`（Viewer；匿名 401；`AUTH_READ_PATHS` 30→31；OpenAPI 已登记）：返回 `{version,note,summary{aligned,partial,gap},standards[15],reference_oracles[1]}`；每项标准 `{id,standard,scope,status,evidence[],gaps[],next_action}`，status ∈ `aligned|partial|gap`；release 实测 2 aligned / 7 partial / 6 gap；`reference_oracles[0]` 为 `bsm2-python 0.0.19`（BSD-3-Clause，`rust-v2/fixtures/reference/bsm2-python`，仅参考 oracle，非运行依赖/非认证）。`GET /api/v1/benchmarks` 语义更新：顺序改为 `bsm1-official`（默认、如实 20/24 门控通过、4 行失败：effluent.S_NH/S_O、aer3.S_NH/S_O、`reference_aligned=false`、`status=partial`）、`bsm1-calibrated`（标题 `legacy calibration candidate (withdrawn)`、`reference_aligned=false`、`status=partial`）、`bsm2-waterline`（仍 `scope_complete=false`、9 项 `missing_modules`、COD 50.166、AE 7520、PE 432.212888、合计 7952.212888）。API 错误形状/旧路由不变；详见 `docs/V2-0.0.44.md` 与 `docs/INDUSTRIAL-STANDARDS.md`。

> **0.0.43 状态估计、软测量与传感器故障降级（2026-12-25）**：新增 3 path / 3 operation：`POST /api/v1/estimation/runs`（Operator + 写限流 + JSON Content-Type；`{name?,scenario?,faults?,duration_min?(300..4320, default 1440),sample_every_min?(5..120 整数, default 15),seed?}`；同步执行，201 + `Location`；422 `VALIDATION_FAILED`；返回 `summary` + 完整 `result`：`faults[]`、`sensor_health[]`、`soft_sensors{value/std/ci95_low/ci95_high/relative_std_pct/measured=false}`、`hidden_state_validation`、`safety`、`series[]` 97 点等；固定 `simulation_only=true`、`field_write=false`）；`GET /api/v1/estimation/runs?limit=`（Viewer，1..100，倒序摘要，`result=null`）；`GET /api/v1/estimation/runs/{id}`（Viewer，完整详情；404 `ESTIMATION_NOT_FOUND`）。`scenario` 枚举 `clean|do_stuck|nh4_drift|cod_offline|ss_out_of_range|cod_bias|compound`；`faults[]` 最多 8 条（sensor=cod|bod|ss|nh4_n|no3_n|do，kind=stuck|drift|bias|offline|out_of_range|duplicate_timestamp，start_min/end_min/magnitude 可选；非空则覆盖预设并把 scenario 记 `custom`）。`AUTH_READ_PATHS` 28→30；OpenAPI 登记 3 path 与请求 schema。SQLite 新增 `estimation_runs`（`CREATE TABLE IF NOT EXISTS`，无后台队列）；写审计 `estimation.completed`，降级额外写 `estimation.diagnostic_requested`。`POST /api/v1/ai/cycles` 新增可选 `sensor_faults`（0–8 条，默认空；12 h（720 min）守护窗口校验）；坏数据时 `estimate` 为 warning（method=EKF-ASM1-CSTR）、`verify` 增加失败项 `state_estimation_trusted`、提案改为保持当前控制、`execute` executed=false/field_write=false；summary 新增 `estimation_blocks`/`estimation_guard`/`sensor_faults_requested`。CSV QC 新增 `no_update`（某指标连续 ≥3 行缺失，不插值不补零，扣 2 分/项、上限 10）。EKF 运行在 ASM1 单池 CSTR 基准，不是 ASM2d 整厂观测器，不是现场实时数据。详见 `docs/V2-0.0.43.md`。

> **0.0.42 严格基准、数据体检与自动标定（2026-12-25，含公开真实数据补充）**：新增 9 path / 11 operation：`GET /api/v1/benchmarks`（Viewer，三份基准报告：`bsm1-calibrated` / `bsm1-official` / `bsm2-waterline`，逐项指标 + `status`/`reference_aligned`/`official_parameter_set`/`official_parity`/`scope_complete`/`missing_modules`）；`POST/GET /api/v1/datasets`、`GET /api/v1/datasets/sample`（合成脏样例，非真实水厂）、`GET /api/v1/datasets/public`（UCI Water Treatment Plant 真实公开数据 30 天切片，CC BY 4.0，含 source/license/DOI/rows/caveat）、`GET /api/v1/datasets/{id}`（schema/QC/前 5 行 preview；404 `DATASET_NOT_FOUND`）；`POST/GET /api/v1/calibrations`、`POST /api/v1/calibrations/auto`（漂移检查，默认阈值 15% [0,1000]，未超返回 200 `triggered:false`，超过排队 202 `triggered:true`）、`GET /api/v1/calibrations/{id}`（404 `CALIBRATION_NOT_FOUND`）、`POST /api/v1/calibrations/{id}/cancel`（queued 立即 cancelled；running 标 `cancel_requested`；终态再取消 409 `CALIBRATION_TERMINAL`）。写操作需 Operator + 写限流；`POST /api/v1/datasets|calibrations|calibrations/auto` 校验 JSON Content-Type；`POST .../cancel` 不读请求体。导入成功 201 + `Location`；标定提交/自动触发/取消 202 + `Location`；schema 非法、观测不足 422 `VALIDATION_FAILED`，数据集 QC `usable!=true` 422 `VALIDATION_FAILED`（field=`dataset_id`，code=`not_usable`）；benchmark/标定任务 404 分别 `DATASET_NOT_FOUND`/`CALIBRATION_NOT_FOUND`，标定任务 409 `CALIBRATION_TERMINAL`。标定仅支持 `model=bsm1`、`parameters` 取自 11 个可标定参数（默认 `["mu_h","k_s","b_h","mu_a"]`）、`max_iterations` 1..20（默认 8），至少 3 个有效观测，horizon 上限 30 d；结果与所有 job 视图顶层固定 `simulation_only=true`、`auto_applied=false`、`requires_approval=true`、`production_parameters_changed=false`。SQLite 新增 `datasets`/`calibration_jobs` 表（`CREATE TABLE IF NOT EXISTS` 兼容旧库）；`AUTH_READ_PATHS` 21→28（新增 7 条 GET）；OpenAPI 已登记 9 path 及请求 schema；后台线程 `aquapilot-calibration` 消费队列，启动时 running 任务重新排队（`cancel_requested` 则收尾 cancelled），审计 `dataset.imported`、`calibration.queued/completed/failed/cancelled`。BOD5 进入 ASM1/ASM2d/parallel 快照、`samples.csv`、周期 CSV/MD、评分卡（BOD5≤10 mg/L，ASM1 5 项、ASM2d 7 项）、`report.md` 与 AI 闭环 `final_outcome.bod`；ADM1 无 BOD5，显式输出 `n/a (explicitly absent for this model)`，不拿 COD 冒充。详见 `docs/V2-0.0.42.md`。

> **0.0.42 公开真实数据补充（2026-12-25）**：`GET /api/v1/datasets/public`（Viewer）返回 UCI Machine Learning Repository ID 106 *Water Treatment Plant*（Poch 1993，CC BY 4.0，DOI 10.24432/C5FS4C）原始 527 条日均记录中的连续 30 天完整切片（`source.window_rows_zero_based=[253,282]`），含 `name/csv/note/source`；`source` 给出 dataset/creator/url/doi/license/retrieved_at/original_rows/window_rows_zero_based/rows/columns/caveat。原始真实文件与规范化 CSV 归档在 `rust-v2/fixtures/public/uci-wastewater/` 并有 `NOTICE.md`。导入/QC 与合成样例同一入口：30 行全有效、issues 0、QC 100.0、`flow` canonical 单位 `m3/h`（修正 QC `metrics[*].unit` 曾沿用源列 `m3/d` 的问题）；15% 阈值自动触发 drift 337.63%，标定结果 0/4 可辨识、4 参数贴边、`auto_applied=false`/`requires_approval=true`/`production_parameters_changed=false`。边界：UCI 为历史日均，缺 NH4/TN/TP/DO/MLSS/池容/回流，不能当成在运厂实时数据或该厂校准结论。详见 `docs/V2-0.0.42.md` §4.1。

> **0.0.34 审计增量（2026-12-01）**：本版不新增业务模型，集中修 API 契约、分页、并发恢复、CSV/报告真实性、UI 鉴权下载、MCP 完整性与现场协议边界。实验列表 cursor 已改为 keyset `created_at:id`（旧数字 cursor 返回 400 `INVALID_CURSOR`）；`/api/v1/studies` status 白名单含 `empty`，实验列表不含 `partial/empty`；`POST /api/v1/experiments`、`/studies`、`/industrial/write`、`/topologies/validate`、`/ai/explain` 的鉴权/限流/body 解析顺序已统一为“Content-Type → 鉴权 → 限流 → JSON”。CSV 的 NaN/Inf 输出空串；samples/result 缺失的 succeeded 记录不再返回空 CSV/空报告。完整审计与兼容性变化见 `docs/V2-0.0.34.md`。本版还统一 404 错误码（`ROUTE_NOT_FOUND`/`STUDY_NOT_FOUND`/`EXPERIMENT_NOT_FOUND`），`limit=0` 或超上限返回 400 `INVALID_LIMIT`（实验/研究 100、audit 200、history 100），`serve` 先 bind 端口再打开数据库（端口冲突不会先改队列），succeeded 但 samples 空/缺失返回 500 `SAMPLES_EMPTY`/`SAMPLES_MISSING`，非对象 result 的报告返回 500 `RESULT_DECODE_ERROR`。
>
> 下文 0.0.29 段落是 0.0.29 时的能力快照；0.0.30–0.0.33 的 OPC UA/MQTT/证书固定交付见 `docs/V2-0.0.30.md`–`docs/V2-0.0.33.md`。

> **0.0.35 深挖增量（2026-12-01）**：`/api/v1/studies` 现在真正使用 `cursor` 并返回 `next_cursor`，按 `(created_at DESC, id DESC)` 键集分页；`status` 过滤在聚合状态上执行；`cursor=0`/非法 token 返回 400 `INVALID_CURSOR`，`limit=0` 返回 400 `INVALID_LIMIT`。实验详情在 `request_json` 损坏时增加 `spec_error`，report.md 写 `Request metadata: unavailable`，不再把损坏请求伪装成 `spec:null`。`backup` 默认不覆盖已有目标（Linux 用 `renameat2(RENAME_NOREPLACE)`），替换须显式 `--force`。MCP 的 `aquapilot_list_experiments`/`aquapilot_list_studies` 均支持 `cursor`。完整见 `docs/V2-0.0.35.md`。
>
> **0.0.37 鉴权读保护（2026-12-25）**：auth 开启（`AQUAPILOT_TOKENS` / `AQUAPILOT_API_TOKEN`）后，**所有数据读统一要求 viewer**：`/api/snapshot`、`/api/topology`、`/api/metrics`、`/api/history/snapshots`、`/api/v1/industrial/points`、`/api/v1/industrial/adapters`、`/api/v1/watchdog`、`/api/v1/ai/status`、`/api/v1/experiments`（列表/详情/`events` SSE/`samples.csv`/`daily.csv`/`weekly.csv`/`report.md`）、`/api/v1/studies`（列表/详情/`report.md`）——无 token 或未知 token 返回 401 `UNAUTHORIZED`（`WWW-Authenticate: Bearer realm="aquapilot"`），角色不够 403 `ROLE_FORBIDDEN`；`/api/v1/industrial/audit` 仍为 admin-only。仅 `/`、`/api/health`、`/api/auth-required`、`/api/standards`、`/api/limits`、`/api/openapi.json`、`/api/v1/presets` 保持公开；auth 关闭时行为同 0.0.36。OpenAPI 为 19 条受保护 GET 补 `401`/`403` 响应并更新鉴权说明。工业侧：OPC UA 批量 Read 改为逐点降级（坏节点 `value:null`/`quality:"bad"`，其余节点照常 `good`；`check` 结果新增 `bad_count`，部分坏时 `connected:true` 且 `error` 为摘要）；MQTT 拒绝的 payload 若点名了不属于当前 topic 的 `point_id`，该点也标 `bad`（保留旧值）。详见 `docs/V2-0.0.37.md`。
>
> **0.0.38 角色探测与控制台收口（2026-12-25）**：`GET /api/auth-required` 保持公开且恒返回 200，响应新增 `role` 字段：未开鉴权 `{"required":false,"role":"admin"}`；开启鉴权时带有效 Bearer 令牌返回 `viewer/operator/admin`，缺失/未知/非 Bearer 返回 `role:null`。它只是给控制台决定显示哪些操作的探针，`authorize` 仍是最终判定。控制台据此禁用 viewer 的启动/取消/工业写/建研究按钮、非 admin 不再请求 `GET /api/v1/industrial/audit`（0.0.37 遗留的首次 403 清零）；轮询 401/离线改为中文空态；SSE 断线按 1s→2s→4s…→15s 退避自动重连，并在重连前用详情接口核对终态（服务重启后进度自愈，断线期间结束则直接拉终态与采样）。「批量研究」页签支持在 UI 里创建研究（基准取运行页当前配置，多变体控制参数 + 重复次数，`POST /api/v1/studies`）。详见 `docs/V2-0.0.38.md`。
>
> **0.0.39 写审计两阶段（2026-12-25）**：`POST /api/v1/industrial/write` 现在先写 `industrial.write.intent`（物理写之前的意图记录），再执行现场/模拟写，最后写结果记录。成功时哈希链新增 2 条：`industrial.write.intent`（previous_value=写前镜像值，new_value=请求值，reason 含 `client_id`）→ `industrial.write`（应用值）；响应保留 `audit`（应用记录）并新增 `audit_intent`（意图记录）。**意图记录写失败时失败关闭**：返回 500 `AUDIT_WRITE_FAILED`，detail 说明 `no field write was attempted`，不碰现场设备、不改镜像。现场写失败时尽力追加 `industrial.write.failed`（`new_value: null`，reason 为 `{reason}; not applied: <code> <detail>`，最长 500 字符），原始错误照常返回；物理写成功但结果审计失败仍返回 500 `AUDIT_WRITE_FAILED_PHYSICAL_APPLIED`，detail 带上 `intent audit record #N is already in the chain`。`GET /api/v1/industrial/audit` 成功后最新一条仍是 `industrial.write`，失败后最新一条是 `industrial.write.failed`；调用方若按“每次写 seq+1 / 第一笔 seq=1”核对需改为按 action 核对。OpenAPI 的 `/api/v1/industrial/write` summary 与 201/500 描述同步更新，请求契约与其它路径未变。详见 `docs/V2-0.0.39.md`。
>
> **0.0.41 AI 全程自动化闭环骨架（2026-12-25）**：新增 3 条路由：`POST /api/v1/ai/cycles`（Operator，写限流，JSON Content-Type；请求 `name/model/config/goal/mode/cycles(1..96)/cycle_min(1..720)/warmup_min(0..10080)/dt_min/sample_every_min/sludge_*/max_iterations/relaxation/initial_controls/disturbance_amplitude(0..0.3)`；成功 202 + `Location: /api/v1/ai/cycles/{id}`；并发运行 409 `DECISION_CYCLE_BUSY`；缺执行器 422 `ACTUATOR_UNAVAILABLE`；参数不合法 422），`GET /api/v1/ai/cycles?limit=`（Viewer，1..100，倒序列表）与 `GET /api/v1/ai/cycles/{id}`（Viewer，周期详情 + `request` + `summary` + `steps` 数组；404 `DECISION_CYCLE_NOT_FOUND`）。受保护 GET 由 19 增至 21（`AUTH_READ_PATHS` 加两条），OpenAPI 已登记 202/400/401/403/409/413/415/422/429。SQLite 新增 `decision_cycles` / `decision_steps` 两张表（`CREATE TABLE IF NOT EXISTS` 兼容旧库），同一时间只允许一个 `running` 周期；服务重启会把遗留 running 标 `failed`（error 含 `service restarted before the decision cycle completed`）。每周期 8 个 step：`observe/estimate/forecast/plan/verify/execute/audit/review`；0.0.41 全部 `simulation_only=true`、`field_write=false`，审计写 `automation.decision`。`estimate` 为数字孪生终态快照（不含传感器不确定性），曝气负荷为 `Σ(V×KLa)` 代理指标，非现场电表。测试新增 `automation::tests` 6 个、`decision_cycle_roundtrip_blocks_concurrent_and_recovers_running`、`ai_cycle_requires_operator_and_runs_one_cycle_to_replayable_chain`。详见 `docs/V2-0.0.41.md`。

> **0.0.40 研究基准/取消与状态展示（2026-12-25）**：本版不新增后端路由、不改请求/响应契约与 SQLite schema。`POST /api/v1/studies/{id}/cancel` 沿用既有语义：需要 operator，排队子实验立即取消、运行中子实验标记取消请求、终态子实验保持原状，响应为最新研究详情并附 `cancel: {cancelled, cancel_requested, already_terminal}`；该 `cancel` 字段不持久化，普通 `GET /api/v1/studies/{id}` 不返回。控制台在「批量研究」表单里新增 `basePresetId`/`durationDays` 草稿字段和 `#study-base-preset`/`#study-duration-days`；选非“沿用运行实验”时以该 preset 的 `model/config` 组装研究 `base` 并换算 `duration_min`（1–365 天），不影响运行实验。界面状态文案改为中文，但 API/SSE 的 `status` 原值、DOM 的 `data-status` 与 `title` 原始状态均保留。测试新增 `study_cancel_requires_operator_and_cancels_children`（匿名 401 → viewer 403 → operator 200，2 变体全部 cancelled，viewer 读详情无 `cancel` 字段）。详见 `docs/V2-0.0.40.md`。

> 版本 0.0.29。状态（2026-11-29）：`aquapilot-service` 已落地 HTTP + SSE、SQLite 持久实验队列、幂等、取消/恢复、CSV/Markdown 报告、OpenAPI 3.1、同源可视化编排台（`GET /`、`GET /api/v1/presets`）、ASM1 自由拓扑校验（`POST /api/v1/topologies/validate`），以及出水评分卡、告警、日/周聚合、五条角色旅程与自由拓扑验收旅程。代表性端到端矩阵 11/11 通过（`docs/coverage-matrix.json`），五条旅程 5/5 通过（`docs/journeys-v2.json`）；0.0.14 的 wall-clock 24 h soak 在 17 分钟处被执行环境重启打断，`docs/soak-24h-summary.json` 未生成，不能算完成；60 s smoke 见 `docs/soak-smoke-summary.json`。9 个 preset 覆盖 ASM2d 整厂、ASM2d 双系列、ASM1、ADM1 与泥线；`asm2d-parallel` 配置为 `{name,trains[]}`，每个系列独立二沉池/RAS/WAS，结果按总流量汇总。0.0.17 增加模拟工业网关（OPC UA/Modbus/MQTT 点位、写入与 SHA-256 审计链）、可选 Bearer + RBAC、按主体限流、本地 evidence AI 解读与队列看门狗；详见 `docs/V2-INDUSTRIAL.md`。0.0.19 增加 ADM1/泥线/闭环的长模型运行中取消，以及旧版只读别名 `/api/auth-required`、`/api/standards`、`/api/limits`；健康响应同时带旧字段。OpenAPI 22 paths。0.0.20–0.0.22 增加批量研究、旧版只读迁移层、远程 OpenAI-compatible AI Provider、MCP stdio 工具桥；0.0.23 增加独立 `gateway-check`；0.0.24 把真实 Modbus TCP 轮询与写入接入服务运行时；0.0.25 把真实 MQTT 订阅与遥测点位更新接入服务运行时；0.0.26 把真实 OPC UA SecureChannel/Session/Read 接入服务运行时与 `gateway-check`（None/None/Anonymous、只读，未做签名/加密/用户名认证）；0.0.27 增加 OPC UA 显式写映射、Good 写校验、写审计与 `allow_insecure_write` 安全门；0.0.28 增加 OPC UA `Basic256Sha256` 等安全策略、`Sign/SignAndEncrypt`、用户名认证、客户端证书/服务器证书校验，以及不依赖 `allow_insecure_write` 的严格安全写门；0.0.29 把 OPC UA 遥测从轮询升级为真实 Subscription（CreateSubscription + CreateMonitoredItems + DataChangeCallback），保留 `opcua.read` 轮询回退，订阅优先且坏节点 fail-closed；仍不包含 WebSocket；实时推送使用 SSE，单进程单 worker。Cutover 判定见 `docs/CUTOVER.md`。

## 启动

```bash
cd rust-v2
cargo run -q -p aquapilot-cli -- serve \
  --bind 127.0.0.1:5173 \
  --db ./aquapilot.sqlite \
  --queue-capacity 32
```

等价于构建后运行 `aquapilot-v2 serve ...`。SQLite 是唯一持久化状态；进程重启时，`running` 实验会重新入队，已请求取消的实验直接标记 `cancelled`。

## 实验请求

`POST /api/v1/experiments`，`Content-Type: application/json`，请求体上限 64 KiB。`Idempotency-Key` 可选；同 key 同 body 返回 `200` 和原资源，同 key 不同 body 返回 `409 IDEMPOTENCY_KEY_REUSED`。首次创建返回 `202` 和 `Location`。

```json
{
  "name": "a2o-30d",
  "model": "asm2d",
  "config": { "...": "model-specific config object" },
  "duration_min": 43200,
  "dt_min": 1,
  "sample_every_min": 360
}
```

`model` 取值：

| 值 | `config` 类型 | 执行函数 |
| --- | --- | --- |
| `asm1` | `PlantTopology` | `aquapilot_engine::Simulator` 分步 |
| `asm2d` | `Asm2dPlantConfig` | `Asm2dSimulator` 分步 |
| `asm2d-adm1-loop` | `{ "plant": Asm2dPlantConfig, "sludge"?: Asm2dSludgeConfig }` | `simulate_asm2d_adm1_loop` |
| `adm1` | `Adm1Config` | `simulate_adm1` |
| `sludge-line` | `SludgeLineConfig` | `simulate_sludge_line` |

顶层可选字段：`duration_min` 默认 1440，范围 1–525600；`dt_min` 默认 1，范围 (0,1]；`sample_every_min` 默认 60；`sludge_days` 默认 30，范围 (0,3650]；`sludge_dt_days` 默认 0.002，必须为正；`max_iterations` 和 `relaxation` 只对 `asm2d-adm1-loop` 生效，并覆盖 `config` 内的同名值。

为防止单 worker 被一条请求拖死，服务在 422 校验阶段限制：`duration_min / dt_min` 和 `max(sludge_days, duration_min/1440) / sludge_dt_days` 均不超过 5,000,000 个积分步；`duration_min / sample_every_min` 不超过 1,000,000 个采样点；`max_iterations` 为 0（默认）或不超过 64；`relaxation` 为 0（默认）或位于 [0,1]。

`asm2d-adm1-loop` 可以省略 `sludge`，服务使用 `Asm2dSludgeConfig::default()`；`plant` 必填。`adm1`/`sludge-line` 的 `duration_min` 会换算为天。

## 端点

| Method | Path | 语义 |
| --- | --- | --- |
| `GET` | `/` | 同源单文件工艺编排台（HTML） |
| `GET` | `/api/health` | 队列深度、容量、版本、uptime |
| `GET` | `/api/openapi.json` | OpenAPI 3.1.0 |
| `GET` | `/api/v1/presets` | 8 个内嵌场景预设与完整 model config |
| `POST` | `/api/v1/topologies/validate` | 编译 ASM1 `PlantTopology`，返回节点/连接/反应器/二沉池/出水流量；不落库 |
| `POST` | `/api/v1/experiments` | 入队，`202`；幂等重放 `200` |
| `GET` | `/api/v1/experiments` | `status`、`limit`、`cursor` 分页 |
| `GET` | `/api/v1/experiments/{id}` | 详情；成功时含 `result` 快照 |
| `POST` | `/api/v1/experiments/{id}/cancel` | 取消 queued，或给 running 设取消标记 |
| `GET` | `/api/v1/experiments/{id}/events` | SSE 状态流，每 0.5 s 一帧，终态后关闭 |
| `GET` | `/api/v1/experiments/{id}/samples.csv` | 成功实验的原始采样序列 |
| `GET` | `/api/v1/experiments/{id}/daily.csv` | 按 1440 min 聚合的日均值 |
| `GET` | `/api/v1/experiments/{id}/weekly.csv` | 按 10080 min 聚合的周均值 |
| `GET` | `/api/v1/experiments/{id}/report.md` | 成功实验的 Markdown 报告（含评分卡、告警、日/周汇总） |

### ASM1 自由拓扑校验

`POST /api/v1/topologies/validate` 接收完整 `PlantTopology`（`name`、`units`、`connections`、`metadata`），只编译、不创建实验。成功 `200`：

```json
{
  "valid": true,
  "name": "three-stage",
  "units": 5,
  "connections": 4,
  "reactors": 3,
  "clarifiers": 0,
  "influent_flow_m3_h": 1000.0,
  "effluent_flow_m3_h": 1000.0
}
```

失败返回 `422 application/problem+json`，`code=VALIDATION_FAILED`，`errors[0].code=TOPOLOGY_INVALID`，`detail` 是具体编译错误（例如 `reactor aer has no incoming stream`）。编译检查包括：恰好一个进水/出水、waste ≤ 1、每条连接显式正流量、反应器必须有入流、二沉池恰好一个反应器进料且有溢流/底流路由、全厂流量闭合、回流方向限制、非回流边不得成环。

当前 `GET /api/v1/presets` 的 ASM1 预设：

- `bsm1`：官方 BSM1，9 units / 10 connections，含 RAS 与内回流；
- `asm1-three-stage`：厌氧/缺氧/好氧三池，无二沉池；
- `asm1-single`：单好氧池，最小自由拓扑。

状态：`queued → running → succeeded | failed | cancelled`；running 且已请求取消时，详情里的展示状态是 `cancelling`，数据库仍是 running，worker 在下一个检查点收口。

### 可视化编排台

`GET /` 直接返回服务托管的单文件页面；`GET /api/v1/presets` 返回内嵌预设。页面与 API 同源，不需要 Node 构建链。可视化层对 `asm2d`、`asm2d-adm1-loop` 展开 A2O 池链，对 `asm1` 展开自由拓扑画布；ADM1、泥线仍用高级 JSON。详细交互与边界见 `docs/V2-UI.md`。

```text
GET /                     HTML 工艺编排台
GET /api/v1/presets       { default, presets: [{ id, label, model, description, config }] }
```

页面能力：8 个 preset；A2O 拖拽改反应器顺序，新增/复制/删除反应器，编辑池型/池容/温度/KLa/DO；二沉池 RAS/WAS、内回流端点与流量（可新增/删除）、PAC（点胶囊进入）、三级过滤（点胶囊进入）、进水边界；高流量、低 DO、冬季、PAC 停加、过滤旁路、厌氧扩容 6 类工况注入；ASM1 自由拓扑画布支持增删节点、编辑节点参数、增删连接与回流边；高级 JSON 导入导出；SSE 实验监看、队列、出水趋势、三本账、出水评分卡/告警、日汇总/周汇总 CSV 和 Markdown 报告下载。

### SSE

```
GET /api/v1/experiments/{id}/events
Accept: text/event-stream
```

事件名 `experiment`，data 是实验摘要 JSON；终态后服务端关闭。未知 id 返回 404，不会建立流。

### 错误

所有非 2xx 使用 RFC 9457 `application/problem+json`：

```json
{
  "type": "urn:aquapilot:problem:QUEUE_FULL",
  "title": "Experiment queue is full",
  "status": 429,
  "detail": "queued and running experiments exceed the configured capacity",
  "instance": "urn:aquapilot:request",
  "code": "QUEUE_FULL"
}
```

主要 code：`MALFORMED_JSON`、`VALIDATION_FAILED`、`IDEMPOTENCY_KEY_REUSED`、`QUEUE_FULL`、`EXPERIMENT_NOT_FOUND`、`EXPERIMENT_NOT_SUCCEEDED`、`EXPERIMENT_TERMINAL`、`UNSUPPORTED_MEDIA_TYPE`。队列满时带 `Retry-After: 30`。

## 示例

ASM1：

```bash
jq -n --argjson config "$(cat fixtures/bsm1-official.json)" \
  '{name:"bsm1-30d",model:"asm1",config:$config,duration_min:43200,dt_min:1,sample_every_min:360}' \
  > /tmp/asm1-request.json
curl -sS -X POST http://127.0.0.1:5173/api/v1/experiments \
  -H 'Content-Type: application/json' \
  -H 'Idempotency-Key: bsm1-30d' \
  --data-binary @/tmp/asm1-request.json
```

ASM2d/ADM1 回流闭环：

```bash
jq -n --argjson plant "$(cat fixtures/a2o-asm2d-pac-tertiary.json)" \
  '{name:"a2o-loop-30d",model:"asm2d-adm1-loop",
    config:{plant:$plant},duration_min:43200,dt_min:1,
    sludge_days:30,sludge_dt_days:0.002,max_iterations:6,relaxation:0.5}' \
  > /tmp/loop-request.json
curl -sS -X POST http://127.0.0.1:5173/api/v1/experiments \
  -H 'Content-Type: application/json' \
  -H 'Idempotency-Key: a2o-loop-30d' \
  --data-binary @/tmp/loop-request.json
```

## 备份与恢复

```bash
cd rust-v2
cargo run -q -p aquapilot-cli -- backup \
  --db ./aquapilot.sqlite \
  --out ./backup/aquapilot-$(date +%Y%m%d).sqlite
```

`backup` 使用 SQLite `VACUUM INTO` 写一致快照，包含 WAL 中已提交的事务；目标已存在时需 `--force`。恢复时把快照复制为新的 `--db` 路径再 `serve`，不要直接覆盖运行中的数据库。

## 持久化与恢复

SQLite 表 `experiments` 保存 spec、状态、进度、结果、采样和 idempotency 哈希；原始 idempotency token 不落库。`Store::recover()` 在启动时：

- `running` + `cancel_requested=1` → `cancelled`；
- `running` + `cancel_requested=0` → `queued`，从头重跑。

已验证：365 天 ASM2d 实验运行中终止进程，重启后自动重新入队并跑完；已完成实验在重启后仍可读取结果、CSV 和报告。

## 取消语义

- `queued`：立即 `cancelled`。
- `running` + ASM1/ASM2d：每一步检查取消标记，通常在下一步内收口。
- `running` + `asm2d-adm1-loop`/`adm1`/`sludge-line`：模型函数是整体调用，只能在当前运行结束后收口；API 会先显示 `cancelling`，不会假装已经停止。
- `succeeded`/`failed`/`cancelled`：`409 EXPERIMENT_TERMINAL`。

## 采样与报告

`asm1`/`asm2d` 按 `sample_every_min` 收集时间序列；`asm2d-adm1-loop`/`adm1`/`sludge-line` 目前只写最终状态一行。CSV 列为：

```
minute,flow_m3_h,cod_mg_l,bod_mg_l,ss_mg_l,nh4_n_mg_l,tn_mg_l,tp_mg_l,
po4_p_mg_l,ph,temperature_c,do_mg_l,mlss_mg_l,srt_d,energy_kw,score,blanket_depth_m
```

BOD、pH、温度、MLSS、SRT、能耗、评分、泥毯厚度在当前 V2 模型中多数未建模，CSV 留空；这不是 0 值。报告汇总最终出水、三本账、请求 spec，并附出水评分卡、告警、日/周汇总和数据质量；不伪造未建模指标。

### 结果分析层（0.0.8 / 0.0.13 / 0.0.21）

`detail` 在 `include_result=true`（默认）时带 `analysis`：

- `applicability`：`effluent_compliance` 或 `process_only`；ASM1 检查 COD/SS/NH4-N/TN 四项，ASM2d 与 loop 再加 TP/PO4-P，ADM1/泥线不冒充出水合规。
- `scorecard`：`grade` A/B/C/D/N/A、`score`、`passed`/`total`、各项 `limit`/`value`/`passed`、`mass_balance_closed`。等级只基于出水指标，不把短时三本账包装成达标。
- `inventory`（0.0.21）：`time_min`、`total_cod_kg`、`total_nitrogen_kg`、`total_phosphorus_kg`、`total_mlss_kg` 与逐池 `reactors[]`；由 `C × V / 1000` 从反应器状态推导，MLSS 缺失时回退 `ss`。`note` 明确只含反应器，不含二沉池/三级过滤固体，不是整厂库存证明。
- `alarms`：`EFFLUENT_*_HIGH`、`LOW_DO`、`MASS_BALANCE_OPEN`、`NO_SAMPLES`、`SPARSE_SAMPLES`、`NONFINITE_SAMPLE`。`LOW_DO` 只看 60 min 之后的样本，避免启动瞬时 0 DO 误报。0.0.13 起每条告警还带 `evidence[]`（实测证据）、`possible_causes[]`（可能原因）与 `recommended_actions[]`（建议动作）；三者均可为空，旧客户端仍可只读 `code`/`message`。
- `data_quality`：样本数、有限值数、重复分钟数、缺失可选字段。
- `daily`/`weekly`：周期边界样本归入刚结束的周期，7 d 实验得到 7 个日桶 + 1 个周桶，不生成“只有一个末点”的第 8 天/第 2 周。`daily.csv`/`weekly.csv` 是派生聚合，不覆盖 `samples.csv` 原始数据。

对 `asm2d-adm1-loop`/`adm1`/`sludge-line`，采样器当前只有最终状态一行，日/周聚合只是终态单桶，并会触发 `SPARSE_SAMPLES`；不能把这些桶当趋势。

### ASM1 自由拓扑验收（0.0.9）

```bash
python3 scripts/topology_journey.py --base http://127.0.0.1:5173 \
  --summary docs/topology-journey.json
```

结果（`docs/topology-journey.json`）：3 个 ASM1 预设全部 `200` 编译；把三池预设删除厌氧节点、补一条 `in → anx 1000 m³/h` 连接后，得到 4 units / 3 connections / 2 reactors 并编译成功；提交 1 d 实验后 `succeeded`，评分卡严格按 ASM1 四项打分（D、1/4），触发 `EFFLUENT_COD_HIGH`、`EFFLUENT_SS_HIGH`、`EFFLUENT_TN_HIGH`。该结果说明“无二沉池”的拓扑会如实表现悬浮固体穿透，不被评分卡掩盖。`completed_24h=false`，这不是 24 h soak。

## Soak

```bash
python3 scripts/soak_v2.py --duration 86400 --interval 30
```

脚本启动独立服务、按间隔提交短 ASM1 实验、采样 RSS/fd/健康检查，最后写 `summary.json`。默认 60 s 是 smoke，不是 24 h 验收；`completed_24h` 字段会明确为 `false`。

正式 24 h 验收应把 summary 单独落盘并保留数据库：

```bash
python3 scripts/soak_v2.py --duration 86400 --interval 30 \
  --summary docs/soak-24h-summary.json --keep-db
```

只有实际跑满 24 h 且 `completed_24h=true`，才算通过 V2-3 的 soak 门。

### 代表性端到端矩阵

在不能维持跨会话 24 h 后台进程的环境里，用同一服务 API 做“以小见大”的链路覆盖，不替代 wall-clock 24 h，但能提前证明每条模型/工况分支都通：

```bash
python3 scripts/coverage_v2.py --summary docs/coverage-matrix.json
```

结果（`docs/coverage-matrix.json`）：11/11 通过，95.938 s；覆盖 `asm1`、`asm2d`、`asm2d-adm1-loop`、`adm1`、`sludge-line` 五个模型，以及 A2O 基础、PAC + 三级过滤、高流量、低 DO、冬季、PAC 停加、过滤旁路 7 个工况组合。每个 case 都检查 `202` 入队、终态、detail、`samples.csv`、`report.md`，有 `mass_balance`/`whole_balance` 的模型还检查残差 ≤ 5%。loop 30 天单例 74.65 s，最大残差 2.85%。`completed_24h` 仍为 `false`。

### 五条角色旅程（0.0.8）

```bash
python3 scripts/journeys_v2.py --summary docs/journeys-v2.json
```

结果（`docs/journeys-v2.json`）：5/5 通过，总耗时约 3.3 s，仍明确 `completed_24h=false`。

| 旅程 | 证据 |
| --- | --- |
| 暴雨 1500 m³/h 24 h | 202 → succeeded，出水流量 1480 m³/h，六项出水有限且非负 |
| 风机故障/KLa=0 | succeeded，触发 `LOW_DO`，同时给出六项 `EFFLUENT_*_HIGH`，没有 NaN |
| 三级过滤开/关 what-if | 30 d 出水 TP：开 0.1496 vs 关 1.0430 mg/L |
| 7 d 周报 | `daily` 7 行、`weekly` 1 行；`daily.csv`/`weekly.csv` 200；报告含评分卡/告警/日周/数据质量 |
| 脏数据 | 400 `MALFORMED_JSON` + problem+json、422 校验、409 幂等冲突、404、415 |

旅程只证明角色路径和错误路径通，不替代 24 h soak，也不把三级过滤当真实滤池标定。

### 0.0.19 取消与旧版只读别名

长模型 `adm1`、`sludge-line`、`asm2d-adm1-loop` 现在都接收同一取消信号：ADM1 每个外层积分步、闭环每次迭代/每步检查 `cancel_requested`，命中即返回 `RunError::Cancelled`，worker 落 `cancelled`，不会把半截状态写成成功。活动实验 `745ccd30-d674-4a18-8e14-2ed55b67171d` 在 `running`、progress 0.05 时取消，终态 `cancelled`。

为旧监控/脚本补三个只读别名（不改变 v1 实验契约）：

| 方法 | 路径 | 响应 |
| --- | --- | --- |
| GET | `/api/auth-required` | `{required: bool}` |
| GET | `/api/standards` | 三套排放口径 + `default` |
| GET | `/api/limits` | 一级 A 限值、控制边界、老厂常量 |

`GET /api/health` 同时保留旧字段 `authRequired`、`uptimeSeconds`、`paused`、`tickErrors`、`lastTickMs`，以及 V2 的 `version/status/queue/watchdog`。这组别名只覆盖只读监控子集；0.0.20 新增 `/api/snapshot`、`/api/topology` 的派生只读迁移层（`compatibility.liveTick=false`），WebSocket 仍未迁移，详见 `docs/CUTOVER.md`。

### 0.0.20 批量研究 + 只读迁移层

`POST /api/v1/studies` 现在是一等入口：持久 study 父记录 + 整批原子入队，变体支持 `config`、RFC 7396 `config_patch` 或 `controls`（DO/内回流/RAS/WAS/PAC）。容量不足整批 429；旧版 `ExperimentSpec` 中 V2 无法兑现的 `scenario/warmupDays/plantEnabled` 等字段返回 422 `UNSUPPORTED_FIELD`，不静默忽略。

```json
{
  "name": "do-scan",
  "base": {"model": "asm2d", "duration_min": 1440},
  "variants": [
    {"name": "do-2", "controls": {"do_setpoint": 2.0}},
    {"name": "do-1", "controls": {"do_setpoint": 1.0}}
  ],
  "objectives": [{"metric": "effluent.cod", "direction": "min"}]
}
```

只读迁移层：

| 方法 | 路径 | 语义 |
| --- | --- | --- |
| GET | `/api/snapshot` | 最新成功实验的旧版字段投影；`compatibility.liveTick=false` |
| GET | `/api/topology` | 最新实验请求配置翻译成旧 topology 形状 |
| GET | `/api/metrics` | Prometheus 文本子集，不是旧版按路由计数器 |
| GET | `/api/history/snapshots` | 成功实验历史投影 |

没有成功实验时 snapshot/topology 返回 503 `NO_BASELINE`。能量、SRT、F/M 不存于 V2 结果，返回 `null` 并列在 `compatibility.missing`；不要把它们当 live 控制值。


### 0.0.22 远程 AI 与 MCP

- `GET /api/v1/ai/status`：返回 `provider/model/mode/remote_configured/fallback`；key 永不出现在响应。
- `POST /api/v1/ai/explain`：配置 `AQUAPILOT_AI_BASE_URL` 后调用 OpenAI-compatible `/chat/completions`；远端失败回退本地规则，响应带 `degraded` 与 `provider_error`。
- MCP stdio：`aquapilot-v2 mcp --api http://127.0.0.1:5173 [--token ...]`；提供 6 个工具，`tools/call` 的 `run_experiment` 直接桥接 `POST /api/v1/experiments`，走同一队列与幂等键。证据 `docs/V2-0.0.22.md`、`docs/cutover/mcp-0.0.22-tools.json`。

### 0.0.41 AI 决策闭环

- `POST /api/v1/ai/cycles`：提交无人值守决策周期，默认 `model=asm2d` / `fixtures/a2o-asm2d-pac-tertiary.json`、`cycles=24`、`cycle_min=60`、`warmup_min=1440`、`mode=auto`、`goal=GB18918 一级 A + 曝气负荷上限 36000`、`disturbance_amplitude=0.08`；返回 202 与周期详情（含 `Location`）。需 `operator`。
- `GET /api/v1/ai/cycles?limit=20`：列出最近决策周期（`items`，含 `id/name/mode/status/provider/model/degraded/cycles_requested/cycles_completed/summary/error/created_at/updated_at`）；需 `viewer`。
- `GET /api/v1/ai/cycles/{id}`：周期详情 + 全部 `steps`（`cycle/stage/status/action/evidence/reason/created_at`）；需 `viewer`。`summary` 记录 `llm_cycles/fallback_cycles/degraded/fallback_reason/guardrail_blocks/guardrail_fallbacks/executed_actions/control_changes/zero_violation_execution/simulation_only/field_write/final_controls/final_outcome/cycle_summaries`。
- 远端 LLM 沿用 `AQUAPILOT_AI_BASE_URL` 等环境变量；只把已通过出水限值/曝气上限的可行候选交给 LLM 选 `candidate_index`，远端失败或选不可行候选时熔断并回退本地确定性策略（`degraded=true`），不中断周期。
- 0.0.41 仅支持 `asm2d` 与 `asm2d-parallel`；控制白名单/硬范围与速率限制、候选评估、护栏项见 `docs/V2-0.0.41.md` §2。

### 0.0.42 严格基准、数据导入与自动标定

- `GET /api/v1/benchmarks`（Viewer）：`{version, benchmarks:[...], note}`；三份报告 `bsm1-calibrated`（33 items、`reference_aligned=true`、`official_parameter_set=false`、`official_parity=false`、`status=partial`）、`bsm1-official`（33 items、已知 NH4/DO 等 gated failed 行，`reference_aligned=false`、`official_parity=false`、`status=partial`）、`bsm2-waterline`（11 items、`official_parity=false`、`reference_aligned=null`、`scope_complete=false`、`missing_modules` 9 项、`status=partial`）。每行 `id/label/actual/unit/reference/relative_error/gate/passed/note`；报告只读、进程内缓存一次。
- `POST /api/v1/datasets`（Operator，JSON Content-Type）：`{name,csv,units?,source_note?}`（`name` 非空、`csv` 非空、`units` 可选覆盖 canonical/表头单位）；201 + `Location: /api/v1/datasets/{id}`；响应 `dataset` 含 `id/name/source_note/rows_total/rows_valid/rows_skipped/columns/schema/qc/preview`（`preview` 仅前 5 行）。可识别列：`time/time_min/time_h/time_d/flow/flow_m3_h/flow_m3_d/flow_l_s/cod/bod/bod5/ss/tss/nh4_n/nh4/tn/tp/po4_p/do/temperature/.../ph/mlss`；至少含 time + 一个指标，且含 COD/BOD5/SS/NH4-N/TN 之一；否则 422 `VALIDATION_FAILED`（field=`csv`，code=`invalid_schema`）。
- `GET /api/v1/datasets/sample`（Viewer）：合成脏样例（非真实水厂），含 `name/csv/rows/note`；`GET /api/v1/datasets/public`（Viewer）：UCI 真实公开数据 30 天切片（CC BY 4.0），含 `name/csv/note/source`（dataset/creator/url/doi/license/retrieved_at/original_rows/window_rows_zero_based/rows/columns/caveat）；`GET /api/v1/datasets?limit=`（Viewer，1..100）倒序摘要；`GET /api/v1/datasets/{id}`（Viewer）返回完整 `qc`（`score` 0–100、`usable = rows_valid≥8 && score≥50`、issues/summary/metrics，metrics 单位为 canonical 单位如 flow=m3/h，`data_qc.unit` 不再沿用源列）、列映射、前 5 行 preview；404 `DATASET_NOT_FOUND`。
- `POST /api/v1/calibrations`（Operator，JSON Content-Type）：`{name,dataset_id,model:"bsm1",parameters?,max_iterations?}`；`parameters` 为 11 个可标定 BSM1 参数之一（`mu_h/k_s/k_o_h/k_no/b_h/mu_a/k_nh/k_o_a/b_a/k_h/k_a`），默认 `["mu_h","k_s","b_h","mu_a"]`；`max_iterations` 1..20 默认 8；202 + `Location`；数据集不存在/QC 不可用/观测不足 422；queued job 视图 `{job:{id,name,status,dataset_id,request,result,error,cancel_requested,created_at,updated_at,started_at,finished_at}, auto_applied:false, requires_approval:true, production_parameters_changed:false}`。
- `POST /api/v1/calibrations/auto`（Operator，JSON Content-Type）：`{name?,dataset_id,threshold_pct?=15.0 (0..1000),parameters?,max_iterations?}`；用官方 BSM1 参数预测对比观测计算 `drift_pct`；`drift_pct <= threshold_pct` 返回 200 `{triggered:false,drift_pct,threshold_pct,...}`；超过则排队并返回 202 `{triggered:true,drift_pct,threshold_pct,job}`，同时写审计 `calibration.queued`。
- `GET /api/v1/calibrations?limit=`（Viewer，1..100）列表；`GET /api/v1/calibrations/{id}`（Viewer）完整结果：`objective`、`iterations`、`residual_count`、`residuals`、`residual_summary`、`parameters`（`initial/calibrated/min/max/delta/posterior_std/relative_std/sensitivity/fim_diagonal/at_bound/identifiability`）、`fim`、`correlation_matrix`、`strong_correlation_pairs`（|r|≥0.95）、`posterior`、`observations`、`recommendation`；顶层固定非生产标志；404 `CALIBRATION_NOT_FOUND`。
- `POST /api/v1/calibrations/{id}/cancel`（Operator）：queued → cancelled 立即；running → `cancel_requested=true` 并在 worker 下一检查点收尾为 cancelled；终态再取消 409 `CALIBRATION_TERMINAL`；成功 202 返回最新 job 视图。
- 后台 `aquapilot-calibration` 线程串行消费 queued 任务；重启恢复时 `cancel_requested=1` 的 running 标 cancelled，其余 running 重新排队；审计写 `calibration.completed` / `calibration.failed` / `calibration.cancelled`。


### 0.0.43 状态估计与传感器健康

- `POST /api/v1/estimation/runs`（Operator，JSON Content-Type，写限流）：同步计算 ASM1 CSTR 12 状态 EKF 基准；body `{name?, scenario?, faults?, duration_min?, sample_every_min?, seed?}`。请求校验：`name` 1–128；`duration_min` 300–4320；`sample_every_min` 5–120 的整数；`faults` 最多 8 条，`end_min > start_min` 且不超过 duration；drift/bias 的 magnitude 必须有限且非零；违反返回 422 `VALIDATION_FAILED`。成功 201 + `Location: /api/v1/estimation/runs/{id}`。
- 返回结构：顶层 `{id,name,scenario,status,created_at,method:"EKF-ASM1-CSTR",simulation_only:true,field_write:false,request,summary,result}`；`summary` 字段：`method/scenario/scenario_label/duration_min/sample_every_min/samples/data_quality_score/confidence/confidence_level/uncertainty_pct/auto_execution_allowed/degraded/fault_count/critical_fault_count/faulty_sensors/max_hidden_state_error_pct/hidden_state_within_threshold/ci95_coverage_overall/simulation_only/field_write`；`result` 额外含 `model/seed/injected_faults/faults/sensor_health/soft_sensors/hidden_state_validation/safety/recommendation/series/note`。
- `faults[]`：`sensor/sensor_label/kind/label/detected_at_min/critical/action/evidence`；`kind` 为 `stuck|offline|out_of_range|drift_or_bias|duplicate_timestamp`（漂移/偏置统一为 `drift_or_bias`，证据为中文）；`sensor_health[]` 给每通道 `latest/latest_time_min/residual/innovation_z/status/excluded`。
- `soft_sensors` 键：`cod/bod/ss/nh4_n/no3_n/do/tn/x_bh/x_ba/xs`；每项 `value/std/ci95_low/ci95_high/relative_std_pct/measured:false/kind: soft_sensor|hidden_state/method/note`；`measured` 恒为 false（软测量不冒充实测）。
- `hidden_state_validation`：`states[]`（`key/label/truth_final/estimate_final/final_abs_error/final_relative_error_pct/mean_abs_error_pct/max_abs_error_pct/threshold_pct/within_threshold/ci95_coverage`）、`thresholds_pct/{x_bh:15,x_ba:20,xs:20,so:10,sno:10,snh:10}`、`within_threshold`、`max_error_pct`、`ci95_coverage_overall`、`note`（明确仿真真值仅验收，从 t≥240 min 统计）。
- `safety`：`strategy: normal_simulation|degraded_hold_current`、`auto_execution_allowed`、`degraded`、`reason`、`hold_current_controls`、`recommended_profile`（DO 2.0 / 内回流 1.0 / RAS 1.0 / WAS 0.02 / PAC 0，仅仿真参考）、`diagnostic_requests[]`、`calibration_experiment_request`（status=`not_needed|requested`，只是结构化请求）、`simulation_only:true`、`field_write:false`。
- `GET /api/v1/estimation/runs?limit=`（Viewer，1..100，倒序，`result:null`）；`GET /api/v1/estimation/runs/{id}`（Viewer，完整结果；404 `ESTIMATION_NOT_FOUND`）。
- `POST /api/v1/ai/cycles` 新增可选 `sensor_faults`：每项 `{sensor,kind,start_min?,end_min?,magnitude?}`，最多 8 条，窗口须落在 0..720 min；不传/空数组 = 正常守护。坏数据或低置信时：`summary.estimation_blocks` 按周期计数、`summary.estimation_guard` 带 `auto_execution_allowed/faults/faulty_sensors/safe_strategy/soft_sensors`；`steps[estimate]` 状态 warning、method=EKF-ASM1-CSTR；`steps[verify]` status=blocked、`evidence.estimation_blocked=true`、`guardrail.checks` 含失败项 `state_estimation_trusted`；`steps[execute]` `executed=false`、`field_write=false`、`estimation_blocked=true`；`cycle_summaries[].control=null`；最终 `executed_actions=0/control_changes=0/final_controls==initial_controls`。
- SQLite：`estimation_runs(id,name,scenario,status,request_json,summary_json,result_json,created_at)` + `idx_estimation_runs_created`；`CREATE TABLE IF NOT EXISTS` 兼容旧库。审计：成功 `estimation.completed`；降级追加 `estimation.diagnostic_requested`。
- 测试：`estimation::tests` 6、`data::tests` +1（`no_update`）、`automation::tests` +1（bad sensor block）、`api::tests` +2（estimation auth/flow/detail/audit；AI cycle injected fault block）。完整验收数字见 `docs/V2-0.0.43.md` §8 与 `docs/cutover/quality-gate-0.0.43.txt`。


### 0.0.44 工业标准台账与基准语义更新

- `GET /api/v1/standards/industrial`（Viewer）：返回 15 项标准对齐记录；`summary{aligned,partial,gap}` 由条目状态计算（aligned=2：`iwa-takacs`、`openapi-3-1`；partial=7：`iwa-asm1`、`iwa-asm2d`、`iwa-adm1`、`iwa-bsm1`、`iec-62541-opcua`、`modbus-tcp`、`mqtt`；gap=6：`iwa-bsm2`、`iwa-gmp`、`iso-15839`、`iec-62443`、`iec-61508-61511`、`fmi-3`）。`reference_oracles` 声明 `bsm2-python 0.0.19`（BSD-3-Clause）用途与 caveat。只读、进程内缓存。
- `GET /api/v1/benchmarks`（Viewer）：报告数据形状不变；`bsm1-official` 置顶，`notes` 记录 0.0.44 IWA 修正与 4 个失败行；`bsm1-calibrated` 标题/notes 标 withdrawn；`bsm2-waterline` 仍 partial。
- 新增 1 条只读鉴权路径，`AUTH_READ_PATHS=31`；OpenAPI 登记 `/api/v1/standards/industrial` 与更新后 benchmarks 描述。
- 模型语义变更（同版本，非 HTTP 契约）：ASM1 硝酸盐/氨氮化学计量、CSTR 氧传递解析积分、IWA/BSM Takács 二沉池（`SettlerParams` 新增 `v0_max_m_per_d`/`f_ns`，旧 JSON 缺省回退 474/0.0；BSM fixtures 显式 250/0.00228；BSM fixtures feed_layer 6→5）。

### v0.1.0 自动实验、知识库与策略回归门

- `POST /api/v1/autolab/runs` → 201 + `Location`；`GET /api/v1/autolab/runs[/{id}]`、`GET /api/v1/knowledge[/{id}]`、`GET /api/v1/strategies[/{id}]`。
- 错误码：`AUTOLAB_RUN_NOT_FOUND`、`KNOWLEDGE_NOT_FOUND`、`STRATEGY_NOT_FOUND`、`INVALID_QUERY`、`VALIDATION_FAILED`。
- accepted 策略只在后续 `POST /api/v1/ai/cycles`（`model=asm2d`）中作为仿真内候选；不改变现场写边界（`field_write=false`）。
- 示例：`curl -sS -X POST http://127.0.0.1:5173/api/v1/autolab/runs -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" -d '{"name":"daily-auto-lab","model":"asm2d","duration_min":1440}'`。

### v0.2.0 现场自动执行与急停

- `GET /api/v1/automation/field-state`（Viewer）与 `POST /api/v1/automation/field-control`（Operator：`emergency_stop|clear_emergency_stop|set_policy`）。
- AI 周期请求可选 `field_policy` 与 `field_fault`；默认跟随持久化策略（初始 `simulation`，不写网关）。
- 审计动作：`field.write.blocked|dry_run|pending_confirmation|safe_hold`、`field.emergency_stop|emergency_clear|policy_changed`；真实写入复用 `industrial.write.intent|industrial.write|industrial.write.failed`，reason 带 `dc/model/strategy/evidence`。

### v0.2.1 人工确认、知识归集、dead-man 心跳与 soak 工具

- 人工确认：`GET /api/v1/automation/field-confirmations`（Viewer）、`POST .../{id}/confirm`、`POST .../{id}/reject`（Operator）。确认按最新点位/联锁/限速复核，失败关闭；写失败回滚并锁存急停。审计动作新增 `field.confirm.applied|rejected|blocked|failed`。
- 历史归集：`POST /api/v1/knowledge/backfill`（Operator，limit 1..200，幂等）；审计 `knowledge.backfill`。
- 独立心跳：`field_heartbeat` 表；`field-state.deadman`；环境变量 `AQUAPILOT_FIELD_WATCHDOG_POLL_SECONDS`、`AQUAPILOT_FIELD_DEADMAN_SECONDS`。
- 工具：`scripts/soak_v3.py`（`aquapilot.soak.v3`，mock LLM + 4 类故障 + `completed_24h` 严格 wall-clock + `--gate-out`）；`scripts/cutover_gate_v3.py`（`aquapilot.cutover.auto_gate.v1`）。
