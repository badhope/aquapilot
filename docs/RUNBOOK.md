# 运行手册（Runbook）

> 面向运维与值班人员：日常巡检看什么、出问题查哪里、怎么恢复。
> 与 `DEPLOYMENT.md` 的分工：那边讲「怎么装」，这边讲「装好之后怎么运营」。

> **v0.2.4 值班补充（2026-12-26，patch）**
>
> - 验收责任边界：`python3 scripts/cutover_gate_v3.py --api <url> --out docs/cutover/auto-gate-v0.2.4.json` 输出每项 `owner` 与 `summary.developer_*` / `summary.site_owner_*`。开发者待看 `summary.developer_pending_ids`（当前仅 `bsm2_full_plant`、`soak_24h`）；使用方/第三方待补 `summary.site_owner_pending_ids`（同厂 BOD5 实验室校验 `bod5_lab_validation`、物理 PLC/DCS 现场联调 `physical_field_commissioning`、正式认证 `standards_certification`）。`PENDING_SITE_DATA` 是预期等待现场数据/硬件/证书，不是开发者漏做。
> - 使用方给了真实数据后：BOD5 校验把 `docs/cutover/bod5-validation.json` 的 `lab_validated=true` 证据补齐即可重算 Gate；物理 PLC 联调与认证请由使用方/第三方签字记录，不写进公开仓敏感信息。开发者用合成夹具/公开数据集做测试，不冒充同厂实测。详见 `docs/ACCEPTANCE-RESPONSIBILITY.md`。

> **v0.2.3 值班补充（2026-12-26，patch）**
>
> - 本版无新增 HTTP 路由；`AUTH_READ_PATHS` 仍 39；`POST /api/v1/autolab/runs` 请求不变，201 响应新增 `history_context`（历史样本计数/样本、`replay_variant`、来源条目、历史记录成本、跳过原因）。
> - 推荐流程：先 `POST /api/v1/knowledge/backfill {limit:50}` 归集历史 → 再运行自动实验（UI「生成假设并自动实验」或 `POST /api/v1/autolab/runs`）。自动实验会把合法的历史 `decision_history.final_controls` 作为 `history_best_replay` 变体在当前 ASM2d 全厂重算；历史样本不可信/越界会被拒绝并写 `replay_skipped_reason`；历史记录不直接采信、不训练参数、不写现场。
> - 复跑证据：`python3 scripts/history_replay_e2e.py --out docs/cutover/history-replay-autolab-v0.2.3.json`（新库首次 autolab → 2 周期 AI 闭环 → backfill → 二次 autolab，校验 `history_context`、变体排名与持久化）。
> - v0.2.3 自动 Gate `docs/cutover/auto-gate-v0.2.3.json` 仍 NO-GO 2/5（30 d 六项+回滚演练 PASS；BSM2/BOD5/24 h FAIL）；`docs/soak-24h-summary.json` 仍未生成，24 h 命令与边界见 v0.2.2/v0.2.1 补充。

> **v0.2.2 值班补充（2026-12-26，patch）**
>
> - 本版无新增 HTTP 路由；`AUTH_READ_PATHS` 仍 39。新增边界验证脚本与证据：
>   - 独立心跳真实超时：`python3 scripts/deadman_real_e2e.py --out docs/cutover/deadman-real-thread-v0.2.2.json`（真实 release 进程 + 2 s 超时/1 s 轮询，过期 armed 心跳 1.01 s 锁存急停）；真实挂死只会锁存 `emergency_stop=true`，按急停流程人工排查后解除，不会自动写点。
>   - 真实 Modbus TCP loopback 现场写回放：`python3 scripts/field_modbus_e2e.py --out docs/cutover/field-modbus-e2e-v0.2.2.json`（FC03/FC06 + `AQUAPILOT_GATEWAY_CONFIG` 真实网关配置，AI 自动写 2 点 + 5/5 映射演练）。**仅 loopback 协议端，不是物理 PLC 现场验收**。
>   - 回滚演练：`python3 scripts/rollback_drill.py --out docs/cutover/rollback-drill-v0.3.0.json`（旧 TS 健康、V2 停启、旧数据哈希不变；旧服务只读隔离副本）。
>   - 当前默认全厂 30 d：`python3 scripts/benchmark_asm2d_30d.py --out docs/cutover/asm2d-30d-v2-summary.json`（A2O+PAC+三级过滤六项全达标，BOD5 为模型代理）。
> - v0.2.2 45 s smoke 与自动 gate：`docs/soak-v3-smoke-v0.2.2.json`、`docs/cutover/auto-gate-v0.2.2.json`（**NO-GO，2/5 PASS**：30 d 六项+回滚演练通过；BSM2 全厂/BOD5 实验室校验/24 h soak 仍 FAIL）。24 h 命令仍见 v0.2.1 补充；未跑满 `docs/soak-24h-summary.json` 前不要称 v0.3.0 完成。

> **v0.2.1 值班补充（2026-12-26）**
>
> - `manual_confirm` 待确认清单已持久化在 SQLite `field_confirmations`：`GET /api/v1/automation/field-confirmations?status=pending` 查看；operator 在「工业网关 → 待确认写入清单」点「确认写入」或「拒绝」，或调用 `POST .../{id}/confirm|reject {note?}`。确认时按最新点位/质量/硬限+联锁/当前限速复核，失败 409 且 pending 保留；写失败会回滚并锁存急停（502 `FIELD_CONFIRM_WRITE_FAILED`），需排查后解除急停。确认/拒绝/阻断/失败分别审计 `field.confirm.applied|rejected|blocked|failed`，实际写点仍为 `industrial.write.intent` / `industrial.write`（`client_id=fc:<id>:<n>`，reason 带 `manual_confirm=true confirmation=... dc=... approved_by=...`）。
> - 知识库历史归集：operator 在「AI 闭环 → 自动实验与复盘知识库」点「归集历史记录」（或 `POST /api/v1/knowledge/backfill {limit?}`）；幂等、只读复盘，不改历史决策/不写现场；重复调用 `inserted=0`、`skipped_existing` 增加；审计 `knowledge.backfill`。
> - 独立心跳 dead-man：新表 `field_heartbeat`；`AQUAPILOT_FIELD_WATCHDOG_POLL_SECONDS`（默认 5 s）控制独立线程轮询，`AQUAPILOT_FIELD_DEADMAN_SECONDS`（默认 600 s）控制超时。只有 `auto_with_guardrails` 循环 arm 并每周期 touch，循环结束 disarm；若进程挂死/崩溃令心跳超时，`field_watchdog` 将 `field_state.emergency_stop=true` 并写 `field.emergency_stop`（actor `field-watchdog`），之后按急停流程处理并人工解除。`GET /api/v1/automation/field-state` 的 `deadman` 字段看 armed/age/stale。**仍不是真实 PLC 硬件认证**。
> - v0.3.0 24 h soak：`python3 scripts/soak_v3.py --duration 86400 --interval 30 --fault-first-delay 60 --fault-every 1800 --progress-interval 60 --queue-capacity 4 --bind 127.0.0.1:5325 --workdir soak-24h-run-030 --summary docs/soak-24h-summary.json --progress docs/soak-24h-progress.json --gate-out docs/cutover/auto-gate-v0.3.0.json`；短跑（如 50 s）只是 smoke，`completed_24h=false`，不要写入 `docs/soak-24h-summary.json`。自动重算 gate：`python3 scripts/cutover_gate_v3.py --api http://127.0.0.1:5325`（或 `--benchmarks-file`）输出 JSON，NO-GO 时不要手改结论。当前 smoke 证据 `docs/soak-v3-smoke-summary.json`、`docs/cutover/auto-gate-v0.2.1-smoke.json`（NO-GO 0/5）。
> - 24 h 仍未完成，Cutover 仍 NO-GO；`soak-24h-run-030/` 等运行目录不得提交。

> **v0.2.0 值班补充（2026-12-26，原 0.0.49）**
>
> - 现场执行默认 `simulation`（不写网关）；要启用自动写，在「工业网关 → 现场自动执行与急停」选「安全包络内自动写」并保存，或调用 `POST /api/v1/automation/field-control {action:"set_policy",policy:"auto_with_guardrails"}`。默认/未配置真实网关时为**模拟适配网关（未接现场）**，只更新点镜像与审计，不连接真实 PLC；真实网关需配置 `anoxic.recirc` 等映射并通过安全写门。
> - 五档策略：`simulation`（仅仿真）/`read_only`/`dry_run`（跑检查+审计不写）/`auto_with_guardrails`（白名单+硬限+联锁+限速+两阶段审计真实写）/`manual_confirm`（生成待确认 `pending` 清单，不自动写；由 operator 用工业网关/写接口人工执行）。`POST /api/v1/ai/cycles` 可用 `field_policy` 覆盖一次运行、`field_fault` 注入验收故障。
> - 自动写失败关闭：AI 护栏/EKF/前置仿真未过、点位白名单/质量/硬限/联锁（`reactor.temperature` 5–40°C、`aerobic.kla`>0）/限速任一失败，整批不写并写 `field.write.blocked`。通信超时/联锁/质量坏故障会回滚已写点并锁存 `field_state.emergency_stop=true`（重启保留），后续周期不自动写；需人工排查后点「解除急停」或 `POST field-control {action:"clear_emergency_stop"}`；解除急停不会自动改回 `simulation`，请确认策略下拉。
> - 写审计如何反查：`industrial.write.intent`/`industrial.write`/`industrial.write.failed` 的 `reason` 带 `policy/dc/cycle/model/strategy/evidence`（回滚带 `rollback=true`）；`client_id=dc:<decision_cycle_id>:c<cycle>`。`GET /api/v1/industrial/audit` 仍 admin-only；AI 回放 summary 有 `field_execution`（writes_applied/write_cycles/blocked_cycles/safe_hold_latched/rollback_cycles）。故障排查先看 `GET /api/v1/automation/field-state` 与周期 `field_execution`。
> - 边界：**未在真实 PLC/OPC UA/Modbus 硬件验收**；manual_confirm 尚无专用确认 API；dead-man 是失败/联锁/超时自动回滚+持久化急停锁存，不是独立心跳定时断电。v0.3.0 24 h soak 未完成，Cutover 仍 NO-GO。

> **v0.1.0 值班补充（2026-12-26，语义化版本起点；原 0.0.48）**
>
> - AI 页签新增「3 · 自动实验与复盘知识库」：`POST /api/v1/autolab/runs`（operator，同步、无后台队列，release 1440 min 实测 0.076 s）生成 4 个确定性变体并跑 ASM2d 全厂排名/Pareto；每次写 6 条知识（4 hypothesis + experiment + strategy）与审计 `autolab.completed`/`strategy.evaluated`。只做仿真（`simulation_only=true`、`field_write=false`），不写现场。
> - 策略候选不是“AI 说好就上”：固定 5 情景（normal/storm/low_temp/shock_load/fan_fault）回归门全部通过才 `accepted`；任何检查失败即 `rejected` 并写入 reasons。`GET /api/v1/strategies[/{id}]` 与 `GET /api/v1/knowledge[/{id}]` 可查证据；`kind`/`query` 非法返回 400 `INVALID_QUERY`；读接口仍 Viewer，匿名 401，viewer 运行自动实验 403。
> - 后续 AI 闭环只读取**最新 accepted 策略**：`model=asm2d` 且与当前控制不同时在 plan 候选末尾追加 `已通过回归门的自动实验策略：<name>`，与单变量/MPC 同场过白名单、硬上下限、速率、配置应用、目标可行性与 EKF 守护；summary 看 `strategy_adopted`、`strategy_candidates_generated`、`strategy_executed`，回放周期快照动作显示 `自动实验策略：<name>（DO/内回流/RAS/WAS/PAC）`，证据 JSON `strategy{id,name,controls}`。release 12 周期验证：第 1 周期执行一次（成本 1.03093→0.99192、TN 9.64→8.50），12/12 执行、护栏 0、零越界、最终达标；`strategy_candidates_generated=11`（后续周期间隔因当前控制已变化再次生成候选但未选中，属正常）。
> - 知识库目前只归档自动实验产生的条目（不包含历史 `decision_cycles`/`experiments`）；不要把 `accepted` 当作现场许可或工业认证；Cutover 仍 NO-GO。
> - 版本号：自本版起统一语义化 **v0.1.0**；原 0.0.49 现场自动写 → **v0.2.0**；原 0.0.50 24 h soak → **v0.3.0**。`AUTH_READ_PATHS` 由 31 增至 37，OpenAPI 已登记新路径。

> **0.0.34 值班补充**
>
> - 同一个 SQLite 库只允许一个 `serve`。第二个实例会 exit 1，并提示 `${db_path}.lock` 被占用；锁随进程死亡自动释放，不要手动删除正在使用的锁文件。符号链接到同一库也会争用同一把锁。
> - `/api/health` 的 `watchdog.fresh=false` 或 `watchdog.healthy` 不为 true 时 `ok=false/status=degraded`：先看 `watchdog.warning`/`queue.error`，不要只看 HTTP 200。
> - 备份用 CLI `aquapilot-v2 backup`，它只读源库、写同目录临时文件后原子 rename；不要用会迁移 schema 的旧方式直接打开外部库。
> - auth 开启后，浏览器页面右上角 Token 按钮写入 `sessionStorage`；CSV/报告下载已带 Bearer。SSE 与读 GET 仍按公开设计，客户端不要假设它们能带自定义 header。
> - succeeded 但 samples/result 缺失/空数组/非对象 result 的实验，CSV/report 会返回 500；这是数据损坏信号，不是空结果。先查 DB 记录和 worker 日志。
> - 启动时端口占用会先失败、不会打开/恢复 DB；如果看到端口错误，先查占用进程，不要反复用新 DB 试启动。
> - API `limit=0` 现在直接 400；分页 cursor 是 `created_at:id` 键集，不是旧数字 offset。

> **0.0.35 值班补充**
>
> - `/api/metrics` 的 `aquapilot_queue_active` / `aquapilot_studies` 在计数不可读时输出 `NaN`，同时 `aquapilot_store_healthy 0`；不要把 `NaN` 当队列为空，先查 Store 错误。
> - `aquapilot-v2 backup` 默认不覆盖已有目标；要替换旧备份必须显式 `--force`。Linux 上使用 `renameat2(RENAME_NOREPLACE)`；NFS 等多主机共享目录的原子性仍未验证。
> - 研究列表使用 `created_at:id` cursor；API/MCP 都可以用上一页 `next_cursor` 翻页，不要自己拼数字 offset。
> - UI 新增“批量研究”面板，只列最近 5 个、只读查看/下载，创建研究仍走 API 或 MCP。
> - 实验详情出现 `spec_error` 或报告出现“Request metadata unavailable”时，说明 `request_json` 已损坏；CSV/报告的其他结果仍可能可读，但不要把这个实验当可复现样本。

> **0.0.39 值班补充**
>
> - 工业写现在两阶段：每次成功写会在哈希链里留下 `industrial.write.intent`（seq 较小）与 `industrial.write`（seq 较大，应用记录）两条，`seq` 每次 +2 是正常的，不要按“一次写一条”对账；`GET /api/v1/industrial/audit?limit=1` 成功后仍返回应用记录。
> - 现场写失败会追加 `industrial.write.failed`（`new_value: null`，reason 带 `not applied: <code> <detail>`），原始错误照常返回；最新审计是 failed 不代表写成功。
> - 500 `AUDIT_WRITE_FAILED` 且 detail 含 `no field write was attempted`：意图审计没能落库，服务已失败关闭，现场设备没动，先修存储再重试。
> - 500 `AUDIT_WRITE_FAILED_PHYSICAL_APPLIED`：物理写已生效但结果审计失败，detail 里有 `intent audit record #N`；到 `GET /api/v1/industrial/audit`（admin）核对 #N 及其 reason，再决定是否人工回退现场，**不要盲目重试**（本系统没有物理回滚）。
> - 控制台每 60 秒、窗口聚焦与回到前台都会重探 `/api/auth-required`；token 被吊销/改角色后无需刷新页面，401 会立刻把已渲染按钮锁成只读并显示横幅。非 admin 仍看不到审计链。
> - 批量研究表单的默认优化目标与变体草稿只存在当前标签页 `sessionStorage`（`aquapilot-study-draft-v1`），创建成功后自动清空；换标签页或关闭标签页不会带走草稿。

> **0.0.40 值班补充**
>
> - 批量研究现在可以自选基准预设和研究时长（天）；选预设不改动「运行实验」里的当前配置。研究提交后以服务端 `duration_min` 为准，界面 1–365 天换算（`round(days × 1440)` 分钟，至少 1 分钟）；想跑非预设基准仍走 API/MCP。
> - 研究详情里的“取消研究”是两步确认（5 秒内点第二次才生效），需要 operator；排队子实验立即取消，运行中子实验在下一个检查点停下，已完成子实验不动，所以取消后研究可能是 `partial`（部分完成）而不是 `cancelled`。若只看到 `cancelling`，等 12 秒轮询或手动刷新，别重复点击。
> - 只读角色（viewer）看到的取消按钮是禁用态，title 会写“取消研究需要 operator”；换成 operator/admin token 并让页面聚焦（或等 60 秒重探）后自动恢复，无需重启服务。
> - 界面状态文案已中文化（排队中/运行中/已完成/部分完成/已取消/取消中 等），排障与脚本请认 DOM 的 `data-status` 或 `title="原始状态：…"`，不要按中文文案匹配；API/SSE 仍返回 raw status。
> - 研究取消只影响该研究的子实验，不会取消“运行实验”页签里单独提交的实验；临时占队列的重型实验用完请用 `POST /api/v1/experiments/{id}/cancel` 收掉（operator）。

> **0.0.41 值班补充**
>
> - 「AI 闭环」页签只做**仿真内**决策：`summary.simulation_only=true`、`field_write=false`，不会写 OPC UA/Modbus/MQTT 现场点位。要真正自动写现场，等 v0.2.0 的安全执行器。
> - 一次只允许一个决策周期在跑；第二个提交返回 409 `DECISION_CYCLE_BUSY`。服务重启会把遗留 `running` 周期标 `failed`（步骤仍可回放），需要重新提交，不要把它当成功。
> - 远端 LLM 连不上/超时/返回非法 index 时，周期不会失败：summary 标 `degraded=true`，`fallback_reason` 写错误原因（只含 URL 与原因，不含 key），后续周期走本地确定性策略。界面徽标显示“已降级 · 本地策略”；排障先看 `GET /api/v1/ai/cycles/{id}` 的 `fallback_reason`。
> - 0.0.41 的“曝气负荷”是 `Σ(反应池体积×KLa)` 代理指标，不是电表；目标不满足时保持当前控制并告警，不会越界执行。`estimate` 直接读数字孪生终态，不含传感器噪声/偏置（0.0.43 才补状态估计）。
> - 启动闭环需要 operator，读列表/回放需要 viewer；viewer 界面启动按钮禁用是预期行为。Token 改在内联对话框填写，仍只存当前标签页 sessionStorage。
> - 24 周期验收参考：默认配置（A2O + PAC + 三级过滤，1440 预热 + 60 分/周期）本地策略约数秒完成；不同硬件时长不同，不要据此设死超时。

> **0.0.42 值班补充**
>
> - 「基准标定」页签先看两张底账：`bsm1-calibrated` 过 Table 6 门控但不是官方参数集；`bsm1-official` 已知 NH4/DO 等门控失败；`bsm2-waterline` 只有水线 + AE/PE 能耗（`official_parity=false`、`scope_complete=false`），缺初沉/浓缩/ADM1 污泥线/脱水等 9 项，**不要对外称 BSM2 全厂对齐已通过**。
> - BOD5 为 BSM 碳源代理（ASM1/ASM2d `bod5_mg_l`），不是实验室实测；ADM1 路径没有 BOD5（CSV 留空、报告写 `n/a (explicitly absent for this model)`），不要拿 COD 代填。
> - 导入 CSV 必须含 time + 指标且至少含 COD/BOD5/SS/NH4-N/TN 之一；体检不插值、不补零。`usable=false`（有效行 <8 或质量分 <50）的数据集不能在 UI/API 发起标定（422 `not_usable`），先修数据再导入；样本里的「合成脏样例（非真实水厂）」只用于演示，不是真实水厂记录。
> - 标定（`POST /api/v1/calibrations` 或 UI 排队）走 `aquapilot-calibration` 后台线程串行执行；结果只是仿真候选，响应的 `simulation_only=true`、`auto_applied=false`、`requires_approval=true`、`production_parameters_changed=false` 是硬编码护栏，**不会改生产参数，也没有自动应用接口**；人工审批与回归门留后续版本。
> - 取消标定：queued 立即 cancelled；running 需等 worker 下一检查点，期间 `cancel_requested=true`，终态再取消返回 409 `CALIBRATION_TERMINAL`，不要重复点。重启会把遗留 running 任务重新排队（带取消请求的收尾为 cancelled）。
> - 自动漂移检查（`POST /api/v1/calibrations/auto`，UI「AI 检查偏差并自动触发」）默认阈值 15%，用官方 BSM1 参数预测对比数据集观测；超阈值只自动排队候选，不自动应用。`drift` 高时先看数据集是否足够长/覆盖动态，再看 `parameters[].identifiability`、`strong_correlation_pairs` 与 FIM 秩/条件数；0 个可辨识或大量贴边是诚实拒绝，不要把它当成“标定失败”强行采用。
> - 合成验收样例（明确非真实水厂）：12 行观测恢复 `mu_h=5.0000006` / `mu_a=0.6999998`、2/2 可辨识；13 行脏样例自动触发 drift 117.91%、0/4 可辨识、2 个贴边、FIM 3/4、`mu_h↔k_s` 相关 0.993。
> - **真实公开数据样例**：`GET /api/v1/datasets/public`（UI「载入真实公开数据（UCI）」）载入 UCI Water Treatment Plant（Poch 1993，CC BY 4.0，DOI 10.24432/C5FS4C）527 条日均记录中的 30 天完整切片（原始第 253–282 行）；导入 QC 为 30/30 有效、0 问题、100.0 分、流量 canonical 单位 `m3/h`（`flow_m3_d` 自动 ÷24）。15% 阈值自动触发 drift 337.63%，标定 `succeeded` 但 0/4 可辨识、4 参数全部贴边（FIM 3/4、cond 3.85e9），`auto_applied=false`/`requires_approval=true`/`production_parameters_changed=false`。**这是历史日均公开数据的管线验收，不是该厂的校准结论；UCI 缺 NH4/TN/TP/DO/MLSS/池容/回流，不能冒充在运厂实时数据。** 原始文件与 `NOTICE.md` 在 `rust-v2/fixtures/public/uci-wastewater/`，溯源/许可以 NOTICE 为准。
> - 界面：`#bench` 懒加载，标定运行中每 1.8 s 轮询详情；viewer 只读时导入/标定/自动触发/取消按钮禁用是预期行为（改 Token 后聚焦或等 60 s 重探）。390 px 下已验证无横向溢出；若队列长数据集名/ID 把移动端撑出横向滚动，检查 `.queue-item .q-time` 的 `min-width:0/max-width:42%/text-overflow:ellipsis`（0.0.42 补充已修）。

> **0.0.43 值班补充**
>
> - 「状态估计」页签（`#est`）跑的是 **ASM1 单池 CSTR 12 状态 EKF 基准**（`EKF-ASM1-CSTR`），不是 ASM2d 整厂观测器；`hidden_state_validation` / `series` 里的仿真真值只用于验收，不是现场实测。所有 estimation run `simulation_only=true`、`field_write=false`，不写 OPC UA/Modbus/MQTT，不改生产参数。
> - 软测量（COD/BOD5/SS/NH4-N/NO3-N/DO/TN 与 X_BH/X_BA/X_S）全部 `measured=false`，输出 `value/std/ci95_low/ci95_high`；不要把软测量当实验室实测或拿零宽度的旧结果当可信（修复 `derived_gradient` 后 std 应为正，clean 后验不确定度约 10.4%）。
> - 故障检测：卡死=连续 5 个非边界同值；漂移/偏置=连续 3 个采样 `|z|>5`（120 min 后），统一记 `drift_or_bias`；掉线=连续 2 个缺测；越界=超出物理范围；`duplicate_timestamp` 仅时间戳去重（非严重，不单独阻断自动执行）。NO3 等无冗余观测通道的小偏置不可靠检出；别承诺“任何仪表故障都能发现”。
> - 自动降级：严重故障或（无故障但）`data_quality<80` / `uncertainty_pct>25%` 时 `auto_execution_allowed=false`、`strategy=degraded_hold_current`、`hold_current_controls=true`；诊断请求与 `calibration_experiment_request=requested` 只是结构化请求/审计，不自动排队标定、不自动修仪表。`estimation.completed` 每次写审计，降级额外写 `estimation.diagnostic_requested`。
> - AI 闭环 `sensor_faults`（0–8 条，守护窗口 720 min）：坏数据时 `estimate` 为 warning（method=EKF-ASM1-CSTR），`verify` 的 `state_estimation_trusted` 护栏失败并把提案改为保持当前控制，`execute` `executed=false/field_write=false`，summary `estimation_blocks` 计数、`final_controls==initial_controls`、`zero_violation_execution=true`。坏数据验收 UI 用 `warmup_min=720`（基线可能本就因曝气负荷超 36000 无可行候选）；正常对照请用 `warmup_min=1440`（1 周期会执行 1 次动作、`estimation_blocks=0`）。
> - 排查顺序：先看 `GET /api/v1/ai/cycles/{id}` 的 `summary.estimation_guard`（`faulty_sensors`、`data_quality_score`、`uncertainty_pct`、`auto_execution_allowed`），再看 `steps` 里 estimate/verify/execute 的 evidence；不要只看“动作”文本或仅凭 UI 颜色判断。estimation 是同步请求（release ~0.02 s），无后台队列、无取消接口；列表 `result=null`，详情才有 `result/series`。
> - 界面：`#est` 直接打开时由 init 主动加载（修复首屏空态）；viewer 只读时 `#est-run`/`#est-verify-loop` 禁用是预期行为；390×844 页面无横向溢出（`tabnav` 自身横向滚动属正常）。`#ai-faults` 下拉会映射为 `sensor_faults`。
> - Cutover 仍 NO-GO：0.0.43 不改变 24 h soak 未完成、BSM2 非全厂对齐、真实数据仅 UCI 历史日均、人工审批/回归门未实现的结论。

> **0.0.44 值班补充**
>
> - 本版是“按 IWA 标准纠偏 + 引进参考 oracle + 标准台账”，**不是工业标准全部达成**；先看 `GET /api/v1/standards/industrial`（Viewer）：release 为 2 aligned / 7 partial / 6 gap。不要对客户/外宣说“已通过 ISO/IEC/IWA 认证”。
> - 「基准标定」页签现在默认展开 `bsm1-official`，显示 20/24 门控通过、4 行未过（`effluent.S_NH`/`effluent.S_O`/`aer3.S_NH`/`aer3.S_O`，20% 门限）；`bsm1-calibrated` 是 **withdrawn** 的历史候选（围绕旧数值/二沉池缺陷拟合），不得再作为对齐/合规依据；BSM2 仍 partial + 9 项缺失，不能称全厂对齐。
> - 0.0.44 修正了三处模型实现：ASM1 硝态氮 `1/Y_A` 与氨氮 `(i_XB+1/Y_A)` 同化；CSTR 氧传递改为解析积分（不再 1 min 算子分裂 Euler）；二沉池改为 IWA/BSM Takács 顶向下 10 层（`v0_max=250 m/d`、`f_ns=0.00228`、`X_t=3000`、feed layer=5、0.005 h 子步、质量守恒 <1e-8）。`SettlerParams` 新增 `v0_max_m_per_d`/`f_ns`，旧拓扑缺省 474/0.0；BSM fixtures 显式 250/0.00228。
> - `rust-v2/fixtures/reference/bsm2-python/` 是 BSD-3-Clause 第三方参考表（`bsm2-python 0.0.19`），只作后续 parity oracle，不链接不执行、不是运行依赖；`asm1_values_ss_ps.csv` 是闭环 2 mg/L DO 稳态，不能当开环 Table 6。
> - 排障：如果看到官方 BSM1 `S_NH`/`S_O` 超过 20%，这是已知尾端缺口（当前 32.6%/38.7%），不要靠调 `eta_h`/KLa 把表做绿；下一步用 bsm2-python oracle 查 RAS 可溶物/二沉池动态迁移与收敛。BSM1 失败 4 行、legacy withdrawn、BSM2 缺失项都由 API/UI 显式展示。
> - `study.rs` 默认 ASM1 配置与 CLI `--params bsm1-cal` 暂时保留历史 `bsm1-calibrated` 兼容，但已被 benchmark 标 withdrawn；不要把它当新项目默认参数。Cutover 仍 NO-GO。

> **0.0.47 值班补充**
>
> - AI 闭环现在真会调用 MPC：`POST /api/v1/ai/cycles` 的 `mpc_enabled`（默认 true）与 `scenario`（normal/storm/low_temp/shock_load/fan_fault）可在 UI 或 API 设置；plan 阶段生成 24 h 多变量首步候选（AI 按目标选 quality/balanced/energy），与单变量候选同场过护栏。回放概览看「MPC 联动 执行/生成」，动作行会显示 `MPC 多变量协同（DO/内回流/RAS/WAS/PAC）`，证据 JSON 含 `multi_control`/`rollback_controls`。24 h soak 与现场写仍不在本版（顺延 0.0.50 / 0.0.49）。
> - release 24 周期实测：MPC 生成 10/执行 4、护栏 0、零越界、最终达标、2.15 s；12 周期 5 情景对比：相对固定保持基线（explain 不执行）平均成本/违规周期/最终 TN 全改善；相对自适应单变量基线是混合结果（shock_load 明显更好，normal/low_temp 成本略高但 TN 更低，storm 相同）。不要把“MPC 已接入”说成“全面碾压单变量”。
> - 0.0.47 顺延原计划：自动实验/知识库→0.0.48，现场自动写→0.0.49，24 h soak→0.0.50。Cutover 仍 NO-GO；BSM2 仍缺 9 模块；GMP/ISO 15839/IEC 62443/IEC 61508-61511/FMI 3 仍 gap。

> **0.0.46 值班补充**
>
> - 「AI 闭环」页签新增 MPC 卡：`POST /api/v1/mpc/solve`（单权重场景求解）与 `POST /api/v1/mpc/pareto`（四权重预设）。默认 48 h/4 段，带上下限、每步限幅、软出水约束与 normal/storm(+25% 流量)/low_temp(-5°C) 情景复核；`status=solved` 才表示首步通过全厂仿真并改善目标，`fallback_*` 时保持当前控制并记录原因。
> - 48 h 默认实测：目标改善 9.25%、robust=true、QP 44 变量/128 约束、求解约 0.5 ms、整请求约 0.14 s；24 h 默认改善 17.71%。Pareto 48 h 推荐药耗优先（2 个非支配点、3/4 预设通过），energy 预设复核失败会安全回退，不要把它当现场指令。
> - 依赖与台账：`clarabel 0.11.1`、`nalgebra 0.35.0`、`uom 0.38.0` 已进口；`GET /api/v1/standards/industrial` 为 7 aligned / 5 partial / 6 gap（新增 `num-clarabel`、`num-nalgebra`、`num-uom`）。数值栈 aligned 不是安全 PLC/IWA 认证。MPC 仍 `simulation_only=true`、`field_write=false`；AI Conductor 自动选权/闭环情景基准、BSM2 全厂与 ISO/IEC 门仍未完成，Cutover 仍 NO-GO。

> **0.0.45 值班补充**
>
> - BSM1 官方参数集现已通过 Table 6 全部 24 个门控行（`bsm1-official`: `status=pass`、`official_parity=true`）；关键值：`S_S 0.8783 vs 0.889`、`S_NH 1.4066 vs 1.733`（18.8%）、`S_NO 11.0728 vs 10.415`、`S_O 0.5168 vs 0.491`、`TSS 12.6547 vs 12.5`、底流 TSS `6574.9 vs 6394`。若回归失败，优先查 `Asm1State::suspended_solids` 的 0.75 换算与 `with_particulate_tss` 是否缩放 `xnd`，再查 CSTR 氧传递解析积分与 Takács 参数。
> - 0.0.45 修了两个隐蔽问题：ASM1 的 TSS 旧用 `COD/1.42` 低估 ~5.8%，以及二沉池缩放颗粒物时漏了 `X_ND`（颗粒有机氮）。两者都会让 RAS 回流组成偏离 BSM1，表现为尾端 NH4/DO 偏高。
> - 标准台账 `GET /api/v1/standards/industrial` 现为 4 aligned / 5 partial / 6 gap；`iwa-asm1`、`iwa-takacs`、`iwa-bsm1`、`openapi-3-1` 为 aligned。**这不等于 BSM2 全厂对齐，也不等于任何 IWA/ISO/IEC 认证**；BSM2 仍缺 9 模块、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap。`study.rs` 默认 ASM1 配置与 CLI `--params bsm1-cal` 仍是历史兼容项，不当新默认。Cutover 仍 NO-GO。

---

## 一、日常巡检（每班一次，5 分钟）

按顺序检查三个信号，全部正常即通过：

| 顺序 | 检查 | 在哪看 | 正常标准 |
|---|---|---|---|
| 1 | 服务存活 | 顶栏连接点（绿=正常） | 绿色且「正在接收仿真数据」 |
| 2 | 仿真推进 | 顶栏仿真时钟 | 数字在走（暂停时除外） |
| 3 | 系统自检 | 「自检」页签 | 无 error 级条目 |

**异常处置速查**：

| 症状 | 先查 | 处置 |
|---|---|---|
| 连接点红色 | 服务进程是否存活 | `curl http://<host>:5173/api/health` 返回 200 则是网络问题，否则重启服务 |
| 仿真时钟不走 | 「自检」页签的 tick 错误计数 | tick 失败会自动暂停并广播通知；按通知处理或点「重置」 |
| 自检有 error | 自检条目的 `action` 字段 | 每条自检都写了下一步动作，照做即可 |

## 二、深度健康检查（接入监控时用）

```bash
# 存活探针：进程能响应即 200（给 restart 策略用）
curl http://127.0.0.1:5173/api/health

# 就绪探针：仿真停摆或持久化故障时返回 503（给告警用）
curl 'http://127.0.0.1:5173/api/health?deep=1'
```

Prometheus 指标在 `/api/metrics`（文本格式）或 `/api/metrics?format=json`。
建议的告警规则见 `docs/SLO.md`。

## 三、数据与备份

| 数据 | 位置 | 丢失影响 |
|---|---|---|
| 决策 / 告警 / 回放快照 | `data/aquapilot.db`（SQLite） | 历史记录丢失，仿真不受影响 |
| 工艺拓扑（编排文档） | `data/topology.json` + `data/topology-history.json` | 回到默认厂，需重新编排 |
| 模型 / Agent 配置 | `data/llm-config.json`、`data/agent-config.json` | 需重新配置 |

**备份**（`data/` 整体即可，SQLite 备份脚本会先 flush 再 VACUUM INTO 保证一致性）：

```bash
npm run backup -- create --db data/aquapilot.db --out backups/aquapilot-$(date +%Y%m%d).db
npm run backup -- restore --from backups/aquapilot-20260101.db --db data/aquapilot.db --yes
```

## 四、接入一座新厂（Onboarding 清单）

从零到可运行，按顺序 6 步：

1. **绘制工艺**：「工艺编排」视图拖出该厂的池子与管线（进水 → 生物池 → 二沉池 → 排放），主干线必须是 `influent` 物流。
2. **填几何参数**：每个池子双击检视器填容积；二沉池填面积与深度。校验器会实时提示阻断项（环路 / 缺端口 / 主线断链）。
3. **应用到仿真**：点「应用」。服务端会重建求解器并预热 30 天（约 1 秒），预热完成即显示稳态出水。
4. **（可选）加载真实进水**：「进水」页签上传该厂的历史 CSV（格式见面板内说明）。先看质量报告，有 error 级问题先修数据再应用。
5. **（可选）校准模型**：「校准」页签先跑可辨识性分析（约 40 秒），确认哪些参数能被数据约束，再启动完整标定（2–3 分钟）。标定结果**不会自动生效**，需人工确认。
6. **设定护栏**：「设置 → Agent」配置 AI 允许调节哪些控制量、单步幅度、是否需要人工确认。接入真实厂建议先开「人工确认」跑一周。

## 五、常见问题

**Q：AI 的建议会直接执行吗？**
默认会（aiEnabled 开启时），但有三层约束：允许调节白名单、单步幅度限幅、人工调整后 30 分钟静默期。在「设置 → Agent」里可改为「只建议不执行」。

**Q：出水数据与厂里实测对不上？**
先走「校准」链路（见上）。如果标定后仍偏差大，检查进水数据质量（「进水」页签的质量报告），进水错则一切皆错。

**Q：改了拓扑/参数后能回退吗？**
能。「工艺编排 → 版本历史」列出最近 20 版，可一键回滚；服务重启也会恢复上次保存的拓扑。

**Q：如何完全重置仿真？**
顶栏「重置」按钮：仿真时钟归零、重新预热，但**保留**拓扑与累计历史数据。

**Q：多个人同时看会冲突吗？**
所有客户端共享同一仿真状态，一人改控制所有人可见（这是特性不是缺陷）。权限用三档令牌区分（见 `docs/API.md` 的 Roles 一节）：值班大屏发 viewer 令牌，防止误触。
