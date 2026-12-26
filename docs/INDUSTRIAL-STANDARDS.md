# AquaPilot 工业标准对齐总册

> 日期：2026-12-26（0.0.44 启动，0.0.45 BSM1 闭合，0.0.46 MPC 数值栈，v0.2.2 loopback 协议回放，v0.2.7 协议/CSV/鉴权基础库替换：`tokio-modbus`/`rumqttc`/`csv`/`subtle`；标准状态仍 7 aligned / 5 partial / 6 gap，非第三方认证）
> 目标：把 AquaPilot 用到的模型、数值方法、接口与工程配套逐项对齐到可核验的工业/行业标准；缺什么就引进或替换，直到每一项都有**明确标准、可复算证据、已声明边界**。
> 事实源：`GET /api/v1/standards/industrial` 返回机器可读状态；本文件解释标准、证据与下一步。**状态只代表代码/测试/基准证据，不代表第三方认证。**

## 1. 什么叫“达到工业标准”（本项目的判定口径）

一项能力要标 `aligned`，必须同时满足四条；缺一条最多 `partial`：

1. **方程/协议有公开标准出处**：IWA 报告、ISO/IEC/OASIS 规范、论文或公开参考实现；不自造“看起来像”的简化公式后冠标准名。
2. **有可复算的数值/一致性证据**：官方基准表、参考实现 oracle 或协议一致性测试；容差与失败项如实保留。
3. **有回归测试锁住**：单元测试 + 集成测试 + release 实机验收；失败关闭，不靠人工口头保证。
4. **边界写清楚**：模型不适用的场景、未通过的基准、未做的认证与现场验收门单独列出，不冒充全厂/现场/认证通过。

无法靠代码单独完成的（ISO 15839 实验室比对、IEC 61508 SIL 评估、OPC UA 一致性认证、IEC 62443 评估、真实水厂标定、法定报表签字）一律列为**现场/第三方验收门**，不写成“软件已通过”。

## 2. 0.0.46 状态总览（18 项：7 aligned / 5 partial / 6 gap）

| ID | 标准/依据 | 状态 | 当前证据 | 主要缺口 |
|---|---|---|---|---|
| `iwa-asm1` | IWA ASM1（Henze et al. 1987/2000，STR No.9） | aligned | 0.0.45 修正 TSS 0.75 换算与 X_ND 沉降缩放；ASM1 方程已与 IWA 原文/bsm2-python oracle 对照，BSM1 官方 24/24 门控通过 | 无现场标定（BSM1 官方是参考参数集，非水厂标定）；GMP 单列 |
| `iwa-takacs` | Takács et al. 1991；BSM1/BSM2 参数（Alex et al. 2008） | aligned | 替换为 IWA 顶向下 10 层通量方程，显式 `v0_max=250 m/d`、`f_ns=0.00228`、`X_t=3000`；1 h 层质量守恒 <1e-8；出水/底流 TSS 误差 2.2%/4.7% | 可溶物暂按穿透处理，未做 10 层动态迁移（稳态等价） |
| `iwa-asm2d` | IWA ASM2d（Henze et al. 1999/2000） | partial | 19 组分/21 过程、A2O/整厂/多系列、COD/N/P 三本账与 PAC/三级过滤测试 | 未跑完整 BSM2 全厂基准；参数非现场标定 |
| `iwa-adm1` | IWA ADM1（Batstone et al. 2002，STR No.13） | partial | 独立 CSTR、泥线、ASM2d+ADM1 回流闭环；ADM1 不伪造 BOD5 | 未进入完整 BSM2 全厂基准；缺独立 ADM1 基准数据 |
| `iwa-bsm1` | IWA BSM1（Alex et al. 2008）Table 6 | aligned | 0.0.45 官方参数集 30 d、1 min、20% 门限 **24/24 门控全过**（`status=pass`、`official_parity=true`）：S_NH 1.4066 vs 1.733（18.8%）、S_O 0.5168 vs 0.491（5.2%）、S_NO 11.0728 vs 10.415（6.3%）、TSS 12.6547 vs 12.5（1.2%）、底流 TSS 6574.9 vs 6394（2.8%）；旧 `eta_h=0.6` 候选仍 withdrawn | 无 IWA 认证/不确定度认证；确定性 Table 6 门禁不等于第三方认证 |
| `iwa-bsm2` | IWA BSM2（Nopens et al. 2010；Jeppsson et al. 2007） | partial | v0.2.8 全厂稳态报告 `bsm2-full-plant`：初沉池+5 ASM1 反应器+10 层 Takács 二沉池+浓缩池+ADM1+脱水+回流储存池+默认 PI DO 控制器+OCI 能耗；公开稳态 `y_eff` 16 项 + 控制器 DO4 共 17 条 gated 行通过（`rtol=0.3, atol=1.0`）；`official_parity=true`、`scope_complete=true`（稳态全厂范围）；旧 `bsm2-waterline` 保留为 partial 历史基线与单元参考 | 609 天动态进水复算与 245–609 天动态评估窗仍未纳入默认 CI（稳态全厂基准不冒充动态长周期）；非现场标定/非认证 |
| `iwa-gmp` | IWA Good Modelling Practice（Rieger et al. 2012，STR No.22） | gap | 有界 LM + FIM/后验/可辨识性；标定永不自动应用 | 无 GMP 检查表、整厂不确定度传播、独立验证集 |
| `iso-15839` | ISO 15839 在线水质分析仪性能测试 | gap | EKF 残差门控 + 卡死/漂移/偏置/掉线/越界 + fail-closed 保持 | 无 ISO 15839 性能测试（阶跃响应、漂移、恢复）与实验室比对 |
| `iec-62541-opcua` | OPC UA（IEC 62541） | partial | `async-opcua 0.19` 客户端，安全策略/证书/用户名/读写订阅有测试 | 无一致性认证；真实 PLC/DCS 现场验收未做 |
| `modbus-tcp` | Modbus TCP V1.0b / 应用协议 V1.1b3 | partial | `tokio-modbus 0.17`（MIT OR Apache-2.0）替换自研 MBAP/PDU：同步 FC03 读 + 异步 FC06 写；loopback 事务/异常/写路径回归保留 | 无独立一致性认证；无物理 PLC/DCS 验收；FC04/FC16 未实现 |
| `mqtt` | MQTT 3.1.1（OASIS）；MQTT 5.0 + Sparkplug B | partial | `rumqttc 0.25.1`（Apache-2.0）替换自研 3.1.1 协议栈；注入 rustls `ClientConfig` 保留 TLS/mTLS 与 SHA-256 证书固定；QoS1 手动 PUBACK 在回调后发送 | 无 MQTT 5/Sparkplug B；无真实 broker 互操作与现场验收 |
| `iec-62443` | IEC 62443 工控安全 | gap | Bearer RBAC、限流、哈希链审计、TLS/mTLS、证书固定 | 无分区/管道（zone/conduit）、风险评估、SL 目标与认证 |
| `iec-61508-61511` | IEC 61508/61511 功能安全 | gap | 软件护栏/联锁/限速/fail-closed 仿真保持 | 不是 SIS/SIL 认证；无 SIL 定级、SRS、验证与独立评估 |
| `openapi-3-1` | OpenAPI 3.1.0 + RFC 9457 | aligned | `/api/openapi.json` 与错误形状回归测试；新接口同步登记 | 缺外部消费者 schema 合约测试 |
| `fmi-3` | FMI 3.0 / FMU | gap | 未实现 | 与第三方仿真工具互换能力缺失，列为模型 parity 后可选 sidecar |
| `num-clarabel` | Clarabel 0.11.1（Apache-2.0） | aligned | 0.0.46 MPC 使用 Clarabel 内点 QP 求解（24 h/2 段 22 变量/64 约束、48 h/4 段 44 变量/128 约束均 12 迭代 `solved`），失败安全回退；MPC 单测与 API 测试锁定 | 不是安全 PLC 认证求解器；MPC 仍为仿真建议，不写现场 |
| `num-nalgebra` | nalgebra 0.35.0（Apache-2.0） | aligned | 0.0.46 MPC 的归一化增益矩阵、Hessian 与 QP 向量装配使用 nalgebra `DMatrix`/`DVector`，替代手写线性代数 | 无；后续 EKF 等模块可按需复用同一栈 |
| `num-uom` | uom 0.38.0（Apache-2.0 OR MIT） | aligned | 0.0.46 MPC 请求边界用 `Time`/`MassConcentration`/`Ratio` 校验 24–72 h、mg/L 与回流比，单测覆盖越界拒绝 | 尚未覆盖全部旧 API 与报告边界 |

> 注：`aligned` 只表示“在本项目声明的代码范围内按标准实现并有回归证据”，不表示 IWA 或 ISO 的官方认证。0.0.46 的数值栈 aligned 是“进口成熟库并有使用/回归证据”，不是求解器安全认证。v0.2.8 后 BSM2 全厂稳态已 aligned evidence 但动态 609 天仍缺，故 `iwa-bsm2` 为 `partial`；GMP、ISO 15839 等仍为 `gap`，必须继续补齐。当前台账 **7 aligned / 6 partial / 5 gap**。
>
> **v0.2.2 补充证据**：`modbus-tcp` 仍为 partial——loopback 真实 Modbus TCP 协议端已完成 FC03/FC06 现场写回放（AI 自动写 2 点 + 5/5 映射演练，7 帧 FC06、14 条写审计，`docs/cutover/field-modbus-e2e-v0.2.2.json`），但仍是自研客户端、无独立一致性认证、无物理 PLC/DCS 现场验收；`iwa-asm2d` 仍 partial——当前默认 A2O+PAC+三级过滤 30 天全厂六项达标（`docs/cutover/asm2d-30d-v2-summary.json`，BOD5 为模型代理，非实验室校验）。BSM2 仍 gap、BOD5 无实验室校验、标准台账不变、仍非任何第三方认证。

> **v0.2.7 库替换说明**：Modbus TCP 与 MQTT 3.1.1 不再由本项目手写协议编解码，改用 `tokio-modbus 0.17` 与 `rumqttc 0.25.1`；CSV 读写改用 `csv 1.4`；Bearer token 摘要比较改用 `subtle 2.6` 常量时间比较。能力回归测试保留（loopback Modbus FC03/FC06、假 broker MQTT CONNECT/SUBACK/PUBLISH/PUBACK、TLS/pin 配置构建、CSV 引号/CRLF/转义、CSV 导出格式）；仍未做物理 PLC/真实 broker 现场验收与第三方认证，标准状态不变（7 aligned / 5 partial / 6 gap）。

## 3. 0.0.44 已做的“引进来/按标准改”

### 3.1 按 IWA 原文修正模型（不是调参遮错）

0.0.44 对 `aquapilot-model` 与 `aquapilot-engine` 修了三类真实偏差：

1. **硝酸盐生成系数**：ASM1 自养菌生长应为 `+1/Y_A * ρ3`；旧实现误写为 `(1 - Y_A i_XB)/Y_A * ρ3`，把同化的生物量氮又从硝态氮里扣了一次。已改为标准形式，并把氨氮同化补全为 `(i_XB + 1/Y_A) * ρ3`（旧实现漏了 `i_XB * ρ3`）。
2. **CSTR 氧传递数值偏差**：旧实现每 1 min 先显式反应 Euler、再做 `SO += KLa·dt·(S_O,sat - SO)`；在 BSM1 的 `KLa=10 h^-1` 下 `KLa·dt≈0.167`，产生 O(1) 稳态偏差（DO 偏高、硝化过强）。已改为解析解 `SO_new = S_eq + (SO_old - S_eq)·exp(-(D+KLa)Δt)`，与反应/稀释同一步积分。BSM1 官方从 9 项失败降到 4 项。
3. **Takács 二沉池**：旧实现把 `v_max=474` 同时当 `v0` 和速度上限、未减 `f_ns·X_in`、未按 `X_t=3000` 做通量限幅、feed layer 用 6（按源码索引等价 4th-from-top）与标准 5th-from-top 差一层。已按 IWA/BSM 顶向下 10 层方程改写（显式 `v0_max=250`、`f_ns=0.00228`、`X_t=3000`、feed layer=5），保留底向上公开索引并加 0.005 h 子步。

**结果（`bsm1-official`，30 d，1 min，20% 门限）**：门控 24 行中 **20 行通过**，剩余 4 行为 `effluent.S_NH`（1.168 vs 1.733，+32.6%）、`effluent.S_O`（0.681 vs 0.491，+38.7%）以及同值的 `aer3.S_NH`/`aer3.S_O`。TSS 12.23 vs 12.50（2.2%）、底流 TSS 6091 vs 6394（4.7%）、`S_NO` 9.54 vs 10.42（8.4%）、`S_S` 0.883 vs 0.889（0.7%）已过门。**旧 `bsm1-calibrated`（`eta_h=0.6` + 降 KLa）是围绕旧数值/二沉池缺陷拟合的候选，不再作为通过依据，已标为 withdrawn。**

### 3.1b 0.0.45 继续定位并闭合 BSM1 尾端

0.0.44 结束时官方 BSM1 仍有 4 行尾端未过（S_NH 32.6%、S_O 38.7%）。0.0.45 用已引入的 `bsm2-python` 参考表/实现逐项对照，定位到两处残余标准偏差：

1. **TSS 换算系数**：`Asm1State::suspended_solids()` 旧用 `particulate_cod/1.42`（≈0.704×颗粒 COD），而 BSM1 用五个颗粒组分各乘 `X_*2TSS=0.75`；旧值低估 MLSS/TSS 约 5.8%，使二沉池底流/回流偏低。
2. **X_ND 漏缩放**：`with_particulate_tss` 缩放 X_I/X_S/X_BH/X_BA/X_P，却漏了颗粒有机氮 `X_ND`；二沉池回流与出水中的 X_ND 未按 TSS 比例分配，导致 RAS 有机氮偏高、尾端硝化/供氧偏离。

修复后 30 d、1 min、20% 门限下官方 BSM1 **24/24 门控全部通过**，`status="pass"`、`reference_aligned=true`、`official_parity=true`；`bsm1-official` 实测：`S_S 0.8783 vs 0.889`（1.2%）、`S_NH 1.4066 vs 1.733`（18.8%）、`S_NO 11.0728 vs 10.415`（6.3%）、`S_O 0.5168 vs 0.491`（5.2%）、`TSS 12.6547 vs 12.5`（1.2%）、底流 TSS `6574.9 vs 6394`（2.8%）。标准台账：`iwa-asm1`、`iwa-bsm1` 由 partial 升为 aligned；汇总 **4 aligned / 5 partial / 6 gap**。`bsm1-calibrated` 继续标 withdrawn，不复活。

### 3.2 引进的第三方参考（BSD-3-Clause）

- 从 PyPI `bsm2-python==0.0.19`（FAU EVT，BSD-3-Clause）引入 5 个小型参考表（`constinfluent_bsm2.csv`、`asm1_values_ss_ps.csv`、`asm1_aerationvalues_ss_ps.csv`、`bsm2_values_ss.csv`、`evaluation_ss.csv`）到 `rust-v2/fixtures/reference/bsm2-python/`，附 `LICENSE` 与 `NOTICE.md`。
- 用途：仅作**第三方参考 oracle / 后续 parity 对照**；不链接、不执行其代码，不是运行时依赖，也不是 IWA 官方认证或法定监测数据。
- 说明：`asm1_values_ss_ps.csv` 是 BSM1 **闭环**稳态（反应器 3/4 DO 控制在 2 mg/L），不能拿来当开环 Table 6 参考；这一点在 NOTICE 中写明，避免混用。

### 3.3 机器可读标准台账

- 新增 `GET /api/v1/standards/industrial`（Viewer 可读，匿名 401；`AUTH_READ_PATHS` 30→31），返回 `version / summary{aligned,partial,gap} / standards[15] / reference_oracles`；每项带 `standard/scope/status/evidence[]/gaps[]/next_action`。
- `GET /api/v1/benchmarks` 语义更新：`bsm1-official` 默认置顶并如实 `reference_aligned=false`；`bsm1-calibrated` 标题改为 `legacy calibration candidate (withdrawn)` 且 `reference_aligned=false`；`bsm2-waterline` 仍 `scope_complete=false` + 9 项 `missing_modules`。
- UI「基准标定」默认展开官方 BSM1 报告（`benchOpen: "bsm1-official"`），旧候选卡标题显示 withdrawn；390×844 无横向溢出。

## 4. 达到工业标准为止：分阶段引进/替换计划

### 阶段 A（0.0.44，本轮）— 模型纠偏 + 标准台账 + 参考 oracle
- 已做：上述三项模型修正、标准台账 API、`bsm2-python` 参考表引入、官方 BSM1 默认展示、旧候选撤回。
- 验收：195 tests；fmt/clippy/release/JS 语法门；release 实机 HTTP/UI。

### 阶段 B（0.0.45 已部分完成，0.0.46 继续）— 数值/优化/模型继续补齐
1. **BSM1 尾端 4 行闭合**：✅ 已在 0.0.45 闭合（TSS 0.75 与 X_ND 沉降修复；24/24 门控通过），不需要也不能靠调 `eta_h`/KLa。
2. **全厂 BSM2**：引入官方 609 天动态进水与 BSM2 初态/评估窗，按模块补齐初沉、浓缩、ADM1 消化、脱水、回流储存、默认 DO 控制器与 OCI 能量项；缺一项就仍报 `gap`。
3. **进口成熟数值库（许可证干净：MIT/BSD/Apache）**：✅ 0.0.46 已进口并在 MPC 使用/回归：`nalgebra 0.35.0`（Apache-2.0，增益矩阵与 QP 装配）、`clarabel 0.11.1`（Apache-2.0，内点 QP）、`uom 0.38.0`（Apache-2.0 OR MIT，时域/浓度/回流比类型校验）；标准台账新增 3 项 aligned。旧模块的全面替换/EKF 复用仍按需推进，不导入 GPL/AGPL。
4. **现场自动执行闭环（v0.2.0）**：新增 `field.rs` 安全执行器（5 档策略、点表白名单、硬上下限、设备联锁、单周期限速、前置仿真、两阶段写审计带 dc/model/strategy/evidence、失败回滚与持久化急停锁存）与 `field_state`；验收仅在模拟网关（明确标注未接现场），**未接真实 PLC/硬件，不等于 IEC 62443/IEC 61511 现场安全认证**；IEC 62443 差距评估仍为现场门后续项；标准台账不变（7 aligned / 5 partial / 6 gap）。
4b. **v0.2.1 边界补齐**：`manual_confirm` 持久化确认/拒绝 API 与 UI（确认时复核白名单/质量/硬限/联锁/限速，失败回滚+急停锁存）；历史知识幂等只读归集；独立心跳 dead-man 看门狗（`field_heartbeat` + `field_watchdog`，超时锁存急停）。仍是模拟网关（未接现场），未做真实 PLC 挂起/掉线演练；标准台账仍 **7 aligned / 5 partial / 6 gap**，无认证；Cutover 自动 gate（`scripts/cutover_gate_v3.py`）结果 NO-GO 0/5（BSM2 缺 9 模块、BOD5 缺失、30 d COD/SS/TP 超标、24 h soak 未完成、回滚演练缺失）。
5. **自动实验/知识/策略回归门**：v0.1.0 新增自动实验（4 确定性变体 → 排名/Pareto → 6 条带证据知识/次 → 5 情景回归门 accepted/rejected → accepted 策略进入仿真内 AI 闭环候选）；仍只做仿真、不写现场，不改变标准台账 7 aligned / 5 partial / 6 gap，也不是 IWA/ISO/IEC 认证；知识库尚未归集历史决策链/实验。
6. **MPC + Pareto/CVaR**：0.0.46 已交付线性化增益 MPC（24–72 h、5 控制量、上下限/速率/软出水约束）、Pareto 四预设非支配对比、暴雨/低温/冲击负荷情景树 + CVaR50 复核与安全回退；0.0.47 已将 MPC 接入 AI Conductor 24 周期决策链（AI 选权重/情景，多变量首步过护栏并回放），新增 `fan_fault` 情景与固定保持/自适应单变量对照（相对固定保持基线全 5 情景改善，相对自适应单变量为混合结果）；**仍欠** 蒙特卡洛随机采样、自适应基线全面胜出与 BSM2 全厂；仅仿真不写现场。

### 阶段 C（0.0.46–0.0.47，v0.2.7 已替换协议栈）— 协议、安全与现场门
- MQTT：v0.2.7 已用 `rumqttc 0.25.1`（Apache-2.0）承担 MQTT 3.1.1 客户端，注入 rustls `ClientConfig` 保留 CA/mTLS 与 SHA-256 证书固定，QoS1 手动 PUBACK；主题校验与降级拒绝回归保留。MQTT 5/Sparkplug B 与真实 broker 互操作/现场验收仍待做。
- Modbus：v0.2.7 已用 `tokio-modbus 0.17`（MIT OR Apache-2.0）替换自研 TCP 栈（同步 FC03 读、异步 FC06 写），保留严格配置校验与 loopback 回归；不宣称 TÜV/Modbus 认证，FC04/FC16 未实现。
- 通用基础能力：v0.2.7 CSV 导入/导出改用 `csv 1.4`（MIT）RFC 4180 读写与转义；鉴权 token 比较改用 `subtle 2.6` 常量时间摘要比较（SHA-256 仍由 `sha2` 提供）。
- OPC UA：跑 vendor-neutral conformance profile；补齐 IEC 62443 zone/conduit 部署指南与风险评估；现场自动写（v0.2.0）前必须过“未授权不部署、现场验收门”。
- ISO 15839：增加传感器阶跃/漂移/恢复/比对测试夹具；实验室湿样比对列为现场门。
- IEC 61508/61511：保持“软件护栏不是 SIS”；SIL 定级/安全要求规格/独立评估列为现场门。
- FMI 3.0：模型 parity 收口后评估可选 sidecar。

### 阶段 D（v0.3.0 soak/Cutover）
- 24 h 无人值守 soak、故障注入、内存/句柄/SQLite 稳定性；Cutover Gate 由脚本计算，任何 `gap/partial` 未闭合都保持 NO-GO。

## 5. 明确不承诺

- 本仓库的任何 `aligned` 都不构成 IWA、ISO、IEC 或 OPC Foundation 的认证。
- 0.0.44 结束时 **BSM1 官方仍有 4 行 Table 6 未过、BSM2 为 gap、GMP/ISO 15839/IEC 62443/IEC 61508/61511/FMI 3 为 gap**；因此 Cutover 仍为 NO-GO。
- 0.0.44 不改现场写入、不改生产参数；仿真真值/参考 oracle 不冒充实测。