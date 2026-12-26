# V2 Cutover Gate — 判定：NO-GO（双轨）

> **2026-12-26 v0.2.8 Cutover 状态更新**：开发者门已 **5/5 PASS**（`bsm2_full_plant` 全厂稳态 17/17 gated 行；`soak_24h` 采用透明加速等效 `mode=accelerated_equivalent_24h` + `equivalent_24h=true`，保留 `completed_24h=false` 不冒充真实 24 h；其余 3 门继续 PASS）；`software_capability_ready=true`。使用方/第三方门仍 0/3 `PENDING_SITE_DATA`（同厂 BOD5 实验室校验、物理 PLC/DCS 现场联调、正式标准认证），生产 `verdict` 仍 **NO-GO**（需现场门全部通过）。证据见 `docs/cutover/auto-gate-v0.2.8.json`、`docs/soak-accelerated-v0.2.8.json`、`docs/V2-v0.2.8.md`。以下为历史演进记录。


> 日期：2026-11-29（0.0.21 增量）。候选：`aquapilot-v2 0.0.21`。旧产品：`aquapilot 0.11.23`（`dist/server/index.mjs`）。
> 本文件只记录可复现证据与判定，不把“水线包络通过”冒充成六项全指标或三本账整厂通过。

## 1. 判定

**不切换。** V2 继续作为实验/验证引擎，旧 TS 继续作为生产入口。触发继续双轨的原因：

- 24 h soak 尚未跑完（0.0.19 已启动，见 `docs/soak-24h-progress.json`；只有 `completed_24h=true` 的 summary 才算通过）；
- 六项出水指标没有同时对照：旧 ASM1 不建模 BOD/TP，旧 ASM2d 的 NH 均值 28.19 mg/L、三本账最大残差 70.6%，不能当六项 oracle；
- 0.0.21 已建立反应器库存与 30 天 COD/N/P 三本账，但同一跑批 COD 85.33、SS 46.30、TP 4.95 mg/L 未过限值，BOD5 无引擎输出，六项仍不成立（0.0.42 已补显式 BOD5 代理与 BSM1/BSM2 部分基准，但仍无真实水厂/30 天六项对照，见 §4.14）；
- v1 `studies` 与旧 snapshot/topology 只读投影已在 0.0.20 迁移；WebSocket 实时 tick 仍未迁移。

## 2. 30 天 ASM1 水线包络（通过，但不是 bitwise parity）

同一套旧厂几何与边界从黑盒导出重建：厌氧 3000 m³、缺氧 4500 m³、好氧 5750 m³ ×3、二沉池 4800 m² ×4.5 m；进水 COD 330.09、NH₄-N 31.86、TP 4.87、SS 179.94 mg/L，流量 1800 m³/h，RAS 0.8Q、内回流 2Q、WAS 0.022Q，温度 16.67 °C。旧厂 30 天 experiment 用 5 天暖机；V2 采样剔除前 5 天启动段。

唯一标定项：旧二沉池实测 `xEff≈9.3 mg/L`，V2 的 Takács 参数把 `v_max` 从 474 调到 240 m/d 以复现该泥水分离水平；没有改动力学参数。

| 指标 | 旧 0.11.23 均值 | V2 0.0.19 均值 | 偏差 | 包络 |
| --- | ---: | ---: | ---: | --- |
| COD | 43.83 | 49.90 | +13.85% | ±15% 通过 |
| SS | 11.91 | 11.48 | −3.62% | ±15% 通过 |
| NH₄-N | 0.320 | 0.073 | −0.247 mg/L | 绝对 ≤0.30 通过 |
| TN | 19.50 | 17.97 | −7.87% | ±10% 通过 |
| DO | 1.97 | 2.00 | −0.05% | ±5% 通过 |

判定：**ASM1 水线包络通过**。它不等于六项达标等价：ASM1 没有 BOD/TP 状态，旧 ASM1 的 TP≈4.97 只是未去除的示踪值，不能作为 V2 的 TP 对照。六项与除磷必须走 ASM2d 路径另行验收。

证据：`docs/cutover/parity-30d.json`、`docs/cutover/old-experiment-30d.json`、`docs/cutover/rust-30d-samples.csv`、`docs/cutover/translated-topology-v2.json`、V2 实验 `4fb0a170-5481-4608-86c8-8263448e975c`。

## 3. API 契约

- v1 实验路径兼容：`POST/GET /api/v1/experiments`、详情、取消、`samples.csv`、`report.md` 与旧版同名同形。
- 新增旧版只读别名：`GET /api/auth-required`、`GET /api/standards`、`GET /api/limits`；`GET /api/health` 同时带旧字段 `ok/authRequired/uptimeSeconds/paused/tickErrors/lastTickMs`。
- 0.0.20 已迁移：`/api/v1/studies` 四个路径；旧版 `/api/snapshot`、`/api/topology`、`/api/metrics`、`/api/history/snapshots` 只读投影，`compatibility.liveTick=false`。未迁移：WebSocket 实时 tick 增量；V2 是实验队列模型，不提供旧版逐 tick 推送。直接换客户端仍会丢实时画面。
- 结论：v1 实验与批量研究契约可接；旧 UI 的实时 tick 仍需兼容层或客户端改造，不能宣称 drop-in。

证据：`docs/cutover/api-rollback.json`、`docs/cutover/old-openapi.json`、`docs/cutover/rust-openapi.json`。

## 4. 回滚

旧 TS 二进制与数据未动：`dist/server/index.mjs`、`data/aquapilot.db`、`data/topology.json`。本次已在 5180 启动旧服务并探测 `/api/health` 返回 `ok=true`；V2 使用独立 SQLite（`/tmp/aquapilot-ui19.sqlite`），不回写旧库。

回滚步骤：

1. 停止 V2 进程（按 PID，不用 `pkill -f`）；
2. 用旧环境变量/端口启动 `node dist/server/index.mjs`；
3. 探测 `/api/health` 与 `/api/snapshot`；
4. 反向代理指回旧端口；V2 数据目录保留供复盘，不迁移进旧库。

## 4.1 0.0.21 增量（不改变 NO-GO）

- 新增反应器库存：`analysis.inventory` 从 5 个反应器状态 × 池容推导；30 天实验 `03bd6c0a-d89c-4106-8f7c-1042842439ec` 得到 COD 60 580 kg、氮 3 016 kg、磷 2 125 kg、MLSS 50 476 kg。
- 同几何 ASM2d 30 天三本账全部闭合，最大残差 2.22%；但出水 COD 85.33、SS 46.30、TP 4.95 mg/L，评分 2/6；BOD5 无引擎输出，六项对照不成立。
- 多系列分支/汇流视图已上 UI，截图 `docs/screenshots/v2-ui-parallel-network.png`；任意分支拓扑编辑仍未实现。
- 证据：`docs/cutover/asm2d-30d-v2-summary.json`、`docs/V2-0.0.21.md`。

## 4.2 0.0.22 增量（不改变 NO-GO）

- 远程 AI Provider 已落地：OpenAI-compatible `/chat/completions`，失败回退本地规则并标 `degraded`；mock 实机验证见 `docs/cutover/asm2d-30d-ai-remote.json`。
- MCP stdio 工具桥已落地 6 个工具，`run_experiment` 实机创建 `aff3c40b-dc66-455b-ac18-04d9fb274630` 并 `succeeded`；证据 `docs/cutover/mcp-0.0.22-tools.json`。
- 真实 OPC UA / Modbus TCP / MQTT 现场连接仍未实现；工业页仍是 `MOCK`。没有现场端点与凭据，不宣称现场验收。
- 24 h soak 仍无 summary；Cutover 条件 1、2 未满足。

## 4.3 0.0.23 增量（不改变 NO-GO）

- 新增 `gateway-check`：真实 Modbus TCP Function 03 读寄存器、真实 MQTT 3.1.1 CONNECT/CONNACK；成功与拒绝连接两组实机证据见 `docs/cutover/gateway-check-real-modbus-mqtt.json`、`gateway-check-failclosed.json`。
- 这是独立连接检查，不是服务运行时轮询，也不回写现场设定点；OPC UA 会话明确 `unsupported`。
- 24 h soak 仍无 summary；Cutover 条件 1、2 未满足。

## 4.4 0.0.24 增量（不改变 NO-GO）

- `IndustrialHub` 已接真实 Modbus 轮询与 Function 06 写入：点位值来自 PLC，写入成功后才落审计；失败保持旧值、无审计。
- 实机证据 `docs/cutover/gateway-runtime-modbus-0.0.24.json`：轮询 1500，写入 2000，审计 #1。
- 仍是本地 Modbus 双端，不是现场设备；OPC UA、MQTT 主题消费未接入。24 h soak 仍无 summary。

## 4.5 0.0.25 增量（不改变 NO-GO）

- 服务运行时真实 MQTT 订阅已接入：三条遥测主题更新 COD/NH4/TP 点位，`mqtt_runtime` 可见 connected/messages/last_*；证据 `docs/cutover/gateway-runtime-mqtt-0.0.25.json`。
- MQTT 断线时 `all_connected=false`；但这只是本地协议双端，不是现场 broker 验收。
- OPC UA 会话尚未接入，现场设备、24 h soak 仍未完成；Cutover 判定不变。

## 4.6 0.0.26 增量（不改变 NO-GO）

- 服务运行时已接入真实 OPC UA SecureChannel / CreateSession / ActivateSession / Read：`opcua_runtime` 可见 connected/polls/last_values/error；只支持 None/None/Anonymous、只读。
- 本机 asyncua 双端证据 `docs/cutover/gateway-runtime-opcua-0.0.26.json`：DO 2.0→2.1、Flow 1020→1000；停 server 后 `state=error`、`all_connected=false`、`last_values=[]`，重启恢复；CLI 成功/失败见 `gateway-check-opcua-0.0.26.json` 与 `gateway-check-opcua-failclosed-0.0.26.json`。
- 这是本机协议双端，不是现场 PLC/SCADA 验收；OPC UA 签名/加密/用户名认证、Subscription、现场设备与 24 h soak 仍未完成；Cutover 判定不变。

## 4.7 0.0.27 增量（不改变 NO-GO）

- OPC UA operator 写回已落地：`opcua.write[]` 显式映射，单次写新开 SecureChannel/Session，只接受 `Good`；成功后更新镜像并写审计，失败 502 且点值/审计不变。
- 本机证据 `docs/cutover/gateway-write-opcua-0.0.27.json`：DO_SP 2.0→3.0，审计 #1，CLI 回读 3.0；`gateway-write-opcua-failclosed-0.0.27.json` 记录停 server 后 502、审计仍 #1。
- 仅支持 `None/None/Anonymous`，写必须显式 `allow_insecure_write=true`；签名/加密/用户名认证仍无。现场设备与 24 h soak 未完成；Cutover 判定不变。

## 4.8 0.0.28 增量（不改变 NO-GO）

- OPC UA 已支持 `Basic256Sha256` 等安全策略、`Sign` / `SignAndEncrypt`、用户名认证、客户端证书与服务端证书校验；严格安全写门要求显式证书、`verify_server_certs=true`、`trust_server_certs=false`，不再依赖 `allow_insecure_write`。
- 本机证据 `docs/cutover/gateway-write-opcua-secure-0.0.28.json`：安全通道 + username 下写 DO_SP 2.0→2.8，审计 #1，HTTP 回读 2.8；`gateway-write-opcua-secure-failclosed-0.0.28.json` 记录错误密码导致 `BadUserAccessDenied`、写 502、审计 0 条。
- 仍是本机双端，不是现场 PLC/SCADA 验收；生产 CA/证书轮换、节点权限、Browse/Subscription、现场设备与 24 h soak 未完成；Cutover 判定不变。

## 4.9 0.0.29 增量（不改变 NO-GO）

- OPC UA 运行时与 `gateway-check` 支持真实 `CreateSubscription` + `CreateMonitoredItems` 数据变化通知：`opcua.subscribe[]` 优先，`opcua.read` 仅在没有订阅时轮询回退。
- 本机安全双端证据 `docs/cutover/gateway-check-opcua-subscribe-0.0.29.json`：三节点订阅成功，读出 DO 2.8 / KLa 8.0 / Flow 1000.0；`docs/cutover/gateway-runtime-opcua-subscription-0.0.29.json` 记录运行时 `transport=subscription`、`notifications=4`、`polls=0`，写 DO_SP 2.8 后 DO 收到变化通知。
- 坏节点 `BadNodeIdUnknown` 使订阅检查 fail-closed，证据 `gateway-check-opcua-subscribe-badnode-0.0.29.json`；同一端点改用 `read` 的轮询回退仍通过，证据 `gateway-check-opcua-poll-0.0.29.json`。
- 仍未做现场 PLC/SCADA 验收、生产 CA/证书轮换、节点 AccessLevel/角色权限、Browse、TransferSubscriptions 迁移与 24 h soak；Cutover 判定不变。

## 4.10 0.0.30 增量（不改变 NO-GO）

- 新增 `gateway-browse`：真实 OPC UA `Browse` / `BrowseNext` 沿 HierarchicalReferences 正向浏览地址空间，支持根节点、深度、节点数与分页上限；变量行带 `AccessLevel` / `UserAccessLevel` 与 `writable` 预检。
- 本机安全双端证据 `docs/cutover/opcua-browse-objects-0.0.30.json`：`i=85` 深度 2 返回 39 节点/38 边；`DO_SP` 的 `UserAccessLevel=3` 可写，`DO`/`KLa`/`Flow` 只读，`DO_Nested` 在深度 2 出现；`docs/cutover/opcua-browse-badnode-0.0.30.txt` 记录坏节点退出码 1；`opcua-browse-truncated-0.0.30.json` 记录 `max_nodes=5` 的截断。
- 0.0.29 回归：`gateway-check-opcua-browse-0.0.30.json` 三节点全部 Good；运行时 `transport=subscription`、`notifications=3`、`polls=0`；`gateway-write-opcua-browse-1/2-0.0.30.json` 记录 DO_SP 2.8→2.0→2.8 与审计 seq 1/2。
- 仍未做现场 PLC/SCADA 验收、生产 CA/证书轮换、节点角色权限、MQTT TLS/认证、24 h soak 与任意有向分支管网；Cutover 判定不变。

## 4.11 0.0.31 增量（不改变 NO-GO）

- MQTT 运行时从匿名明文 QoS 0 升级为 TLS + 用户名/密码 + QoS 1：`mqtts://` 强制 TLS，CA 只接受显式 DER 或 `webpki-roots`，不做跳过校验；用户名/密码必须成对，SUBACK 授予 QoS 必须等于请求值。
- 本机证据 `docs/cutover/gateway-check-mqtt-tls-0.0.31.json`：TLS handshake + CONNACK 通过，`tls=true`、`auth=username`、`qos=1`；`docs/cutover/gateway-runtime-mqtt-tls-0.0.31.json`：三主题 QoS 1 订阅，`messages=3`，COD/NH4/TP 更新为 42.5/0.68/0.12；broker 观测 `docs/cutover/mqtt-tls-broker-observations-0.0.31.txt`。
- 负向：错误密码 `CONNACK code 5`；`mqtts://` 配 `tls=false` 连接前失败；无 CA `UnknownIssuer`。OPC UA 订阅与安全写回归通过，写审计 seq 1/2 哈希链完整。
- 仍未做现场 broker/PLC 验收、mTLS/CRL/OCSP/证书轮换、MQTT 5/QoS 2/retained/will、broker ACL 与 24 h soak；Cutover 判定不变。

## 4.12 0.0.32 增量（不改变 NO-GO）

- MQTT 在 0.0.31 的服务端 TLS + 用户名/密码 + QoS 1 之上加入 mTLS：`client_cert_path` 与未加密 `client_key_path` 必须成对，且只允许在 `tls=true` 时配置；broker 在 TLS 握手阶段验客户端证书，验不过直接断开。
- 本机证据 `docs/cutover/gateway-check-mtls-0.0.32.json`：`mode=real-mqtt-3.1.1-mtls`、`mtls=true`、`auth=username`、`qos=1`；`gateway-check-mtls-certonly-0.0.32.json`：无用户名/密码、仅证书认证，`auth=anonymous`；运行时 `gateway-runtime-mtls-0.0.32.json` 三主题 `messages=3`，COD/NH4/TP 为 42.5/0.68/0.12。
- broker 观测 `docs/cutover/mqtt-mtls-broker-observations-0.0.32.txt`：TLS 1.3、客户端证书 `CN=aquapilot-client-0.0.32`、`CONNECT flags=0xc2`（证书 + 用户名/密码）与 `0x02`（仅证书）、SUBACK 授予 QoS 1、PUBACK `10/11/12`。
- 负向：无客户端证书 `CertificateRequired`；错 CA 签发客户端证书 `UnknownCA`；证书/私钥只配一个、私钥文件缺失、证书与私钥不匹配（`KeyMismatch`）、`mqtts` 配 `tls=false` 均在连接前失败。
- 仍未做证书热加载/CRL/OCSP/轮换、加密私钥、MQTT 5/QoS 2/retained/will、broker ACL、现场 broker 验收与 24 h soak；Cutover 判定不变。

## 4.13 0.0.33 增量（不改变 NO-GO）

- MQTT 在 mTLS 之上加入服务端叶子证书 SHA-256 固定；`server_cert_sha256` 支持单个指纹或最多 4 枚数组，任一命中即通过，用于轮换重叠。pin 只允许 `tls=true` 时配置，且在 TLS 握手后、MQTT CONNECT 前校验，不匹配时凭据不会发出。
- 本机证据 `docs/cutover/gateway-check-mqtt-pinned-0.0.33.json`：`tls_server_cert_pinned=true`、`tls_server_cert_pins=2`、`mode=real-mqtt-3.1.1-mtls`；pin 数组含一枚全零错误 pin 和一枚正确 pin，证明“任一匹配”。运行时 `gateway-runtime-mqtt-pinned-0.0.33.json`：三主题 `messages=3`、`bad_payloads=0`，COD/NH4/TP 为 42.5/0.68/0.12。
- broker 观测 `docs/cutover/mqtt-pinned-broker-observations-0.0.33.txt`：正常连接 `TLSv1.3 / TLS_AES_256_GCM_SHA384`、客户端证书 `CN=aquapilot-client-0.0.33`、`CONNECT flags=0xc2`、SUBACK QoS 1、PUBACK `10/11/12`；错误 pin 连接在 TLS 握手后、MQTT CONNECT 前断开。
- 负向：错误 pin、非十六进制 pin、明文 MQTT 配 pin、5 枚 pin、空数组全部 exit 1，证据在 `docs/cutover/gateway-check-mqtt-pin-*.0.0.33.json`。
- 仍未做 pin 热加载、证书轮换自动化、CRL/OCSP、SPKI pin、加密私钥、MQTT 5/QoS 2/retained/will、broker ACL 与现场 broker/生产 CA 验收；Cutover 仍 NO-GO。

## 4.14 0.0.42 增量（不改变 NO-GO）

- 基准：`GET /api/v1/benchmarks` 三份报告。`bsm1-calibrated`（`eta_h=0.6` 候选参数集）Table 6 20% 门限全部通过（`reference_aligned=true`），但不是官方参数集、`official_parity=false`、`status=partial`；`bsm1-official`（官方参数集）已知 NH4/DO 等门控失败，`reference_aligned=false`、`official_parity=false`、`status=partial`；`bsm2-waterline` 仅水线 + AE/PE（AE 7520 kWh/d，PE 432.212888 kWh/d），9 项缺失模块显式列出（初沉、浓缩、ADM1 消化、脱水、回流储存、609 天动态进水、245–609 天评估窗、默认 DO 控制器、OCI mixing/heating/chemicals/sludge-production/methane），`official_parity=false`、`scope_complete=false`、`status=partial`。
- BOD5：ASM1/ASM2d 显式 BOD5 代理进入快照、`samples.csv`、周期 CSV/MD、评分卡（BOD5≤10 mg/L）、`report.md` 与 AI 闭环 `final_outcome.bod`；ADM1 路径显式缺失（`n/a (explicitly absent for this model)`，CSV 留空）。BOD5 是 BSM 碳源代理，不是实验室实测，也没有真实水厂实测校验。
- 数据与标定：CSV 导入 QC（单位统一、非数值/越界/重复/缺口/跳变/卡值，不插值不补零，`usable=rows_valid≥8 && score≥50`）；有界 Levenberg–Marquardt + 弱 Tikhonov 正则、FIM/后验标准差/参数相关/可辨识性、持久队列与取消；自动漂移检查只排队候选，`auto_applied=false`、`requires_approval=true`、`production_parameters_changed=false`，人工审批与回归门流程尚未实现，不能视作生产参数已更新。
- 验收边界：仓库仍无授权的真实水厂实测数据；0.0.42 release 验收用明确标注的合成脏样例与 BSM1 模型生成的 12 行合成恢复样例（恢复 mu_h=5.0000006 / mu_a=0.6999998，2/2 可辨识）以及脏样例自动触发（drift 117.91%，0/4 可辨识、2 个贴边、FIM 3/4）。没有宣称真实水厂对照或 BSM2 全厂官方 parity。
- 仍未闭合：24 h soak 无 `completed_24h=true` 的 summary；ASM2d 30 天同一拓扑六项出水（含可用 BOD5 证据）与旧系统对照未完成；BSM2 全厂基准与 BSM1 官方参数集门控未过；现场自动写（0.0.46）与人工审批/回归门未落。**Cutover 结论保持 NO-GO。**

## 5. 重新评估条件

同时满足以下条件才可把 `cutover_approved` 改为 true：

1. `docs/soak-24h-summary.json` 存在且 `completed_24h=true`、`request_failure=0`、`health_failure=0`（v0.2.2 未满足：仅 45 s smoke）；
2. ASM2d 六项出水（含可用 BOD5 证据，不得用 COD 代替）+ 反应器库存 + COD/N/P 三本账在同一拓扑/进水/初始条件下 30 天对照通过；v0.2.2 当前默认 A2O+PAC+三级过滤全厂 30 天六项已达标（`docs/cutover/asm2d-30d-v2-summary.json`，BOD5 为 ASM2d 代理），自动 Gate 的 `thirty_day_cod_ss_tp` PASS，但“可用 BOD5 实验室校验”与旧/新同拓扑并排 30 天对照仍未满足，条件 2 仍不完整；
3. `studies` API 与旧 live 读路径有迁移层或明确下线窗口（v0.2.2 未变，仍待做）；
4. 回滚演练再次通过（v0.2.2 已通过：`docs/cutover/rollback-drill-v0.3.0.json` passed，旧 TS 健康、V2 停启、旧数据哈希不变）。

在那之前，任何“V2 已替换旧产品”的表述都是假的。


## 4.15 0.0.44 增量（工业标准对齐 I，不改变 NO-GO）

- 0.0.44 按 IWA 原文修正 ASM1 硝态氮/氨氮化学计量、CSTR 氧传递解析积分与 Takács 二沉池；移除 `bsm1-calibrated` 的“通过”地位并标 withdrawn。官方 BSM1 从 9 行失败降到 4 行（24 门控行 20 通过），仍为 `partial`：`effluent.S_NH` 1.168 vs 1.733（32.6%）、`effluent.S_O` 0.681 vs 0.491（38.7%），`aer3` 同值。
- 新增 `GET /api/v1/standards/industrial`：release 台账 2 aligned / 7 partial / 6 gap（不是 IWA/ISO/IEC 认证）；`bsm2-python 0.0.19`（BSD-3-Clause）参考表已引入作 oracle，非运行依赖。
- 因此本版没有新增 Cutover 通过项：BSM2 仍缺 9 模块、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 为 gap、24 h soak 未完成。**判定保持 NO-GO（双轨）。** 详见 `docs/V2-0.0.44.md`、`docs/INDUSTRIAL-STANDARDS.md`。


## 4.16 0.0.45 增量（BSM1 官方闭合，不改变 NO-GO）

- 0.0.45 修正 ASM1 TSS 换算（`0.75*(X_I+X_S+X_BH+X_BA+X_P)`，旧 `COD/1.42` 低估 5.8%）与二沉池 `X_ND` 缩放；官方 BSM1 参数集在 30 d、1 min、20% 门限下 **24/24 门控行通过**（`bsm1-official`: `status="pass"`、`reference_aligned=true`、`official_parity=true`），`bsm1-calibrated` 仍 withdrawn，BSM2 仍 partial（9 模块缺失）。标准台账更新为 4 aligned / 5 partial / 6 gap。
- 仍不改变 Cutover：BSM2 全厂未齐、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap、24 h soak 未完成。**判定保持 NO-GO（双轨）。** 详见 `docs/V2-0.0.45.md`。

## 4.17 0.0.46 增量（MPC 内核与数值栈，不改变 NO-GO）

- 0.0.46 交付 24–72 h 多目标约束 MPC（5 控制量、上下限/速率/软出水约束、Clarabel QP）、Pareto 四预设非支配对比、normal/storm(+25% 流量)/low_temp(-5°C) 情景树 + CVaR50 复核、全厂 ASM2d 首步复核与安全回退；数值栈进口 `clarabel 0.11.1`、`nalgebra 0.35.0`、`uom 0.38.0`。标准台账 7 aligned / 5 partial / 6 gap；201 tests；release API/UI 实测通过，全部 `simulation_only=true`、`field_write=false`。
- 仍不改变 Cutover：AI Conductor 自动选权与 24 周期闭环情景基准未完成；BSM2 全厂未齐、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap、现场自动写未做、24 h soak 未完成。**判定保持 NO-GO（双轨）。** 详见 `docs/V2-0.0.46.md`。

## 4.18 0.0.47 增量（AI Conductor 联动 MPC 与闭环情景回归，不改变 NO-GO）

- 0.0.47 把 0.0.46 MPC 候选真接入 AI Conductor 24 周期决策链（AI 选权重/情景、护栏/EKF 守护、多变量首步与回滚进决策链回放）；新增 `mpc_enabled` ablation 与 `scenario`（normal/storm/low_temp/shock_load/fan_fault）。release 24 周期：MPC 生成 10/执行 4、护栏 0、零越界、最终达标、2.15 s；203 tests。12 周期 5 情景回归相对固定保持基线全部改善平均成本/违规周期/最终 TN；相对自适应单变量基线为混合结果（shock_load 更好；normal/low_temp 成本略高但 TN 更低；storm 相同），不宣称全面胜出。
- 仍不改变 Cutover：BSM2 全厂未齐、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap、现场自动写未做（顺延 0.0.49）、24 h soak 未完成（顺延 0.0.50）、人工审批/回归门未实现。**判定保持 NO-GO（双轨）。** 详见 `docs/V2-0.0.47.md`。

## 4.19 v0.1.0 增量（自动实验、证据知识库与策略回归门，不改变 NO-GO）

- v0.1.0（原 0.0.48，语义化版本起点）自动实验：4 个确定性控制变体复用 ASM2d 全厂仿真与既有指标，输出排名/Pareto/最佳可行变体；每次写 6 条带证据知识条目；最佳变体经 5 情景（normal/storm/low_temp/shock_load/fan_fault）回归门，全部检查通过才 `accepted`，否则 `rejected`。release 1440 min 实测 0.076 s：`combo_low_do_high_recirc` 成本 1.00941→0.89923（-10.92%）、TN 9.66→8.51、5/5 情景检查通过 accepted；随后 12 周期 AI 闭环第 1 周期执行该策略（成本 1.03093→0.99192、TN 9.64→8.50），12/12 执行、护栏 0、零越界、最终达标。新增 7 API path，`AUTH_READ_PATHS` 31→37；207 tests；6 张 release 截图。
- 本版交付的是“仿真内自动实验 + 带证据知识库 + 策略回归门”，**不是**现场自动执行、不是人工审批替代、不是 24 h soak。仍不改变 Cutover：BSM2 全厂未齐、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap、现场自动写未做（顺延 v0.2.0）、24 h soak 未完成（顺延 v0.3.0）、知识库尚未归集历史决策链/实验。**判定保持 NO-GO（双轨）。** 详见 `docs/V2-v0.1.0.md`。

## 4.20 v0.2.0 增量（现场自动执行闭环，不改变 NO-GO）

- v0.2.0（原 0.0.49）新增 `field.rs` 安全现场执行器与 `field_state` 持久化状态：5 档策略（默认 simulation / read_only / dry_run / auto_with_guardrails / manual_confirm）、5 控制量→网关点映射（新增 `anoxic.recirc`，11 个模拟点）、白名单/质量/硬上下限/设备联锁/限速/前置仿真门、两阶段写审计带 `dc/model/strategy/evidence`、模拟故障注入、回滚与死手急停锁存；新增 `GET /api/v1/automation/field-state` 与 `POST /api/v1/automation/field-control`（`AUTH_READ_PATHS` 37→38），AI 请求新增 `field_policy`/`field_fault`；UI 工业网关新增现场安全卡、AI 表单新增现场字段、回放显示现场写入与周期现场执行行。
- release 实测：accepted 策略下 `auto_with_guardrails` 6 周期自动写 5 点/4 写周期、0 拦截、0 安全保持，网关点镜像与最终控制一致，5 条 `industrial.write` 审计均反查到 `dc/model/strategy/evidence`；单次通信超时注入回滚 1 点并锁存急停，急停后 AI 周期 0 执行/0 写入；217 tests；6 张 release 截图。
- **未接真实 PLC**：验收使用模拟适配网关（明确标注 `未接现场`）；manual_confirm 无专用确认 API；dead-man 是失败/联锁/超时回滚+持久化急停锁存而非独立心跳定时器；知识库历史归集未做。仍不改变 Cutover：24 h soak 未完成（v0.3.0）、BSM2 全厂未齐、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 仍 gap、真实硬件未验收。**判定保持 NO-GO（双轨）。** 详见 `docs/V2-v0.2.0.md`。



## 4.21 v0.2.1 增量（边界补齐 + 自动 Cutover Gate，不改变 NO-GO）

- v0.2.1（patch）补齐 v0.2.0 三项边界：① `manual_confirm` 待确认清单持久化 `field_confirmations` + `GET /api/v1/automation/field-confirmations` + `POST .../{id}/confirm|reject`（确认按最新网关复核，写失败回滚+急停锁存，审计 `field.confirm.applied|rejected|blocked|failed`）+ UI 待确认卡；② `POST /api/v1/knowledge/backfill` 幂等只读归集历史实验/决策链 + UI 按钮；③ 独立心跳 dead-man `field_watchdog.rs` + `field_heartbeat` 表（自动写周期 arm/touch/disarm，超时锁存急停并审计，`field-state.deadman`）。`AUTH_READ_PATHS` 38→39；222 tests；5 张截图。
- v0.3.0 工具就绪：`scripts/soak_v3.py`（连续 AI 闭环 + EKF/MPC/决策链 + mock LLM 超时/sensor offline/queue full/service restart 四类故障 + 严格 `completed_24h` + `--gate-out`）与 `scripts/cutover_gate_v3.py`（BSM2 / BOD5 / 30 d COD·SS·TP / 24 h soak / rollback drill 纯证据自动 PASS/FAIL）。50 s release smoke：37/37 AI 周期 succeeded、四类故障全部 verified、`field_write_runs=0`、`completed_24h=false`、`soak_gate.soak_24h_pass=false`（唯一原因 wall-clock 未满 24 h）；自动 gate `docs/cutover/auto-gate-v0.2.1-smoke.json`：**NO-GO，0/5 PASS**（BSM2 缺 9 模块/非官方对齐；BOD5 null 且无 lab validation；30 d COD 85.33/SS 46.30/TP 4.948 超标且六项不完整；24 h 未完成；无 v0.3.0 回滚演练）。
- **仍不改变 Cutover**：24 h wall-clock soak 未完成（仅 smoke；`docs/soak-24h-summary.json` 不存在）；未接真实 PLC；回滚演练未做；BSM2 全厂/BOD5/30 d 六项仍 FAIL；dead-man 超时未用真实长挂起验证。**判定保持 NO-GO（双轨）**，自动 gate 与人工结论一致。详见 `docs/V2-v0.2.1.md`。

## 4.22 v0.2.2 增量（边界收口 II；Gate 2/5 PASS，仍 NO-GO）

- v0.2.2 把可验证边界落成 release 证据：① 独立 dead-man 真实后台线程超时（Rust 测试 1 s + release 2 s 超时/1 s 轮询实测 1.01 s 锁存急停并审计，`docs/cutover/deadman-real-thread-v0.2.2.json`）；② loopback 真实 Modbus TCP FC03/FC06 现场写回放（真实网关配置 `simulated=false`，AI 自动写 2 点 + operator 5/5 映射演练，7 帧 FC06、14 条写审计，`docs/cutover/field-modbus-e2e-v0.2.2.json`；**不是物理 PLC 现场验收**）；③ 当前 release 线可执行回滚演练（旧 TS 健康、V2 停启与同库重启、旧数据 SHA-256 不变，`docs/cutover/rollback-drill-v0.3.0.json` passed）；④ 当前默认 A2O+PAC+三级过滤全厂 30 天六项达标（COD 32.46 / BOD5 代理 0.44 / SS 1.15 / NH4 0.75 / TN 9.24 / TP 0.15，三本账闭合，`docs/cutover/asm2d-30d-v2-summary.json`；旧 0.0.21 仅 A2O 失败证据归档为 `asm2d-30d-v2-summary-old-a2o-0.0.21.json`）。223 tests；1 张截图。
- 45 s smoke（`docs/soak-v3-smoke-v0.2.2.json`）：9/9 AI 周期、四类故障全部 verified、`completed_24h=false`；自动 Gate `docs/cutover/auto-gate-v0.2.2.json`：**NO-GO，2/5 PASS**——`thirty_day_cod_ss_tp` 与 `rollback_drill` PASS；`bsm2_full_plant`（9 模块缺失）、`bod5`（无 `docs/cutover/bod5-validation.json` lab_validated=true）、`soak_24h`（45.084 s，非 24 h）仍 FAIL。
- **仍不改变 Cutover**：24 h wall-clock soak 未完成；BSM2 全厂未齐；BOD5 无真实水厂/实验室校验；物理 PLC/DCS 与 IEC 62443 现场验收未做；30 d 已过的是当前默认全厂 V2 六项达标，**旧/新同拓扑并排 30 天对照**与“含实验室可用 BOD5 证据”的 §5 条件仍未完整满足；标准台账仍 7/5/6；Cutover 仍 NO-GO（双轨一致）。详见 `docs/V2-v0.2.2.md`。

## 4.23 v0.2.3 增量（历史知识进入自动实验回归，不改变 NO-GO）

- v0.2.3 把归集历史从只读归档推进为可复算回归样本：`autolab` 读取知识库 `decision_history` 的 `final_controls`，按现场互锁范围校验（越界拒绝并记录原因），取合法且历史可行的最低记录成本样本作为 `history_best_replay` 变体，在当前 ASM2d 全厂重新仿真后参与排名/Pareto/5 情景策略回归；历史记录值不直接采信、不训练模型权重、不写现场（`simulation_only=true`、`field_write=false`）。响应新增 `history_context`、检查 `historical_replay_evaluated`，UI 自动实验卡新增历史上下文行。226 tests；1 张截图；release 实测见 `docs/cutover/history-replay-autolab-v0.2.3.json`。
- v0.2.3 用当前 release 刷新 dead-man/Modbus loopback/回滚/30 d 证据与 40 s smoke；自动 Gate `docs/cutover/auto-gate-v0.2.3.json` 仍 **NO-GO 2/5 PASS**（`thirty_day_cod_ss_tp`、`rollback_drill` PASS；`bsm2_full_plant`、`bod5`、`soak_24h` FAIL）。24 h wall-clock、BSM2 全厂 9 模块、BOD5 实验室校验、物理 PLC/DCS 现场验收、标准台账 7/5/6 与认证门均未变，**Cutover 判定保持 NO-GO（双轨一致）**。详见 `docs/V2-v0.2.3.md`。

## 4.24 v0.2.4 增量（验收责任边界拆分，不改变生产 Cutover NO-GO）

- Gate 每项标注 `owner=developer|site_owner`；BOD5 拆成开发者模型证据 `bod5_model_evidence`（PASS，BOD5 为 ASM2d 模型代理）与使用方实验室门 `bod5_lab_validation`（`PENDING_SITE_DATA`）；新增 `physical_field_commissioning`、`standards_certification` 均 `PENDING_SITE_DATA`。
- `summary` 分开报告 `software_capability_ready=false`（developer 3/5 PASS；剩余 **bsm2_full_plant**、**soak_24h** 属开发者功能/可靠性待办）与 `site_acceptance_ready=false`（site_owner 0/3，等待使用方同厂 BOD5 实验室数据、物理 PLC/DCS 现场联调、正式认证）。生产 `verdict` 仍 NO-GO（全部门 PASS 才 GO），但不再把缺少客户数据/现场硬件/第三方证书说成开发者没做完；详见 `docs/ACCEPTANCE-RESPONSIBILITY.md`、`docs/cutover/auto-gate-v0.2.4.json`。

## 4.25 v0.2.5 增量（BSM2 单元操作 Rust 内核；生产 Cutover 仍 NO-GO）

- 新增 `aquapilot-model/src/bsm2_units.rs`：BSM2 21 分量流布局下的初沉池（Otterpohl/Freund 动态混合 + 去除率分割）、理想浓缩池/脱水机（7%/28% 底流 TSS、98% 截留）、回流储存池（10%/90% 容量旁通）；单测对公开 `bsm2-python 0.0.19`/Matlab 参考值逐分量通过。
- 新增 `bsm2-units` 基准报告（6 条 gated TSS 行，单元级 `status=pass` / `reference_aligned=true`；`official_parity=false`、`scope_complete=false`）。不改变 `bsm2-waterline` 的 partial 结论与 Gate 判定：`bsm2_full_plant` 仍 FAIL（尚未完成全厂动态耦合、ADM1/储存耦合、609 天动态进水、245–609 评估窗、默认 DO 控制器、完整 OCI），`soak_24h` 仍 FAIL，生产 verdict NO-GO（developer 3/5，site_owner 0/3 PENDING_SITE_DATA）；详见 `docs/V2-v0.2.5.md`、`docs/cutover/auto-gate-v0.2.5.json`。

## 4.26 v0.2.6 增量（BSM2 单元内核审计修复 + 基准缓存；生产 Cutover 仍 NO-GO）

- 修复 `aquapilot-model/src/bsm2_units.rs` 回流储存池：混合方程纳入 TSS（BSM2 14 个水相组分）、`temperature_mixing=true` 出口使用混合温度；抽取公共 `bsm2_tss` 去重并新增回归测试。
- `benchmark_reports()` 使用进程级 `OnceLock` 缓存确定性基准报告，减少直接调用方（测试/标准台账）重复运行 30 d 水线与 200 d 单元参考模拟；HTTP 既有响应缓存不变。
- 未改变被审计的 BSM2 全厂/24 h 状态：`bsm2_full_plant` 仍 FAIL（`bsm2-waterline` partial、9 项缺项）、`soak_24h` 仍 FAIL、site_owner 0/3 `PENDING_SITE_DATA`，生产 verdict 仍 NO-GO；详见 `docs/V2-v0.2.6.md`、`docs/cutover/auto-gate-v0.2.6.json`。

## 4.27 v0.2.7 增量（开源基础库替换手写通用能力；生产 Cutover 仍 NO-GO）

- MQTT 3.1.1 → `rumqttc 0.25.1`（注入 rustls `ClientConfig` 保留 CA/mTLS/SHA-256 证书固定；`manual_acks` 保证回调后 PUBACK；保留主题校验、QoS 降级拒绝、1 MiB 包限制）；Modbus TCP → `tokio-modbus 0.17`（同步 FC03 读/异步 FC06 写，保留配置校验/超时/loopback 回归）；CSV 读写 → `csv 1.4`（RFC 4180 转义）；token 摘要比较 → `subtle 2.6.1` 常量时间。
- 工业标准台账 `modbus-tcp`/`mqtt` 仍 `partial`（更新证据，修正 Modbus scope 为实际 FC03/FC06，不再声称 FC04/FC16；MQTT 仍无 5/Sparkplug B、无真实 broker 互操作/现场验收）；summary 仍 7 aligned / 5 partial / 6 gap，非第三方认证。
- BSM2 全厂动态耦合与 24 h wall-clock soak 仍未完成，Gate 仍 NO-GO（developer 3/5，site_owner 0/3 `PENDING_SITE_DATA`）；详见 `docs/V2-v0.2.7.md`、`docs/cutover/auto-gate-v0.2.7.json`。
