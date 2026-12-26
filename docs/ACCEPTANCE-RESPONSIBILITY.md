# AquaPilot 验收责任边界：开发者交付 vs 使用方/第三方现场验收

> 日期：2026-12-26（v0.2.8 更新；初版 v0.2.4）
> 目的：把「软件开发者必须搞定的功能/能力」与「使用方/业主/第三方必须提供的现场数据、硬件与认证」分开。避免把现场数据缺失误报成软件没做完，也避免用软件仿真/公开数据冒充现场实测。

## 1. 一句话原则

**开发者负责交付可运行、可复现、可审计的软件能力与测试证据；使用方负责提供自己工厂的真实数据、现场硬件/网络、实验室检测与投运签字；第三方负责认证/评估。**
开发者可以用**合成夹具、公开历史数据集、公开基准/参考实现**验证效果，但不能替使用方编造同厂实测数据、不能代替现场 PLC 联调、不能代替第三方认证。

## 2. 开发者负责（software capability gates）

这些是产品的功能/能力与软件可自证质量，缺一项就是开发者没做完：

| 能力 | 验收证据 | 当前状态 |
|---|---|---|
| 模型与工艺能力（ASM1/ASM2d/ADM1/Takács、BSM1 官方 Table 6、BSM2 全厂稳态） | 官方基准/测试/参考 oracle | BSM1 已过；**v0.2.8 BSM2 全厂稳态 17/17 gated 行通过（`bsm2-full-plant`）；609 天动态长周期仍未纳入默认 CI（标准台账 iwa-bsm2=partial）** |
| 30 天默认全厂六项出水（含 BOD5 模型代理） | `docs/cutover/asm2d-30d-v2-summary.json` | **PASS**（COD 32.46 / BOD5 代理 0.44 / SS 1.15 / NH4 0.75 / TN 9.24 / TP 0.15） |
| AI 全程自动化闭环、护栏、EKF、MPC、自动实验、历史回放 | 测试 + release 实机 E2E | v0.2.0–v0.2.3 已交付 |
| 现场自动写/安全策略/急停/回滚/dead-man 心跳 | 单元/API + 模拟网关 + loopback 协议 E2E | 已交付；loopback 真实 Modbus TCP 写回放通过；**物理 PLC 现场联调不属于开发者环境** |
| 真实协议适配器能力（Modbus TCP / OPC UA / MQTT） | 协议单测 + loopback 协议端 E2E | Modbus loopback 通过；OPC UA/MQTT 有历史证据/单测；物理硬件验收属现场门 |
| 数据导入/分析/校验工具（用户提供了数据就能跑） | 数据 QC/校准/基准 API、UCI 公开历史数据测试 | 已交付；**不把公开数据冒充同厂实测** |
| 回滚演练 | `docs/cutover/rollback-drill-v0.3.0.json` | **PASS** |
| 24 h 无人值守连续运行可靠性 | 严格 wall-clock `docs/soak-24h-summary.json` **或** 透明加速等效 `docs/soak-accelerated-v0.2.8.json`（`mode=accelerated_equivalent_24h`、`equivalent_24h=true`） | **v0.2.8 加速等效 PASS**：24 批次×15 决策周期=360 周期 + 3 轮全故障（llm_timeout/sensor_fault/queue_full/service_restart）+3 次服务重启；保留 `completed_24h=false` 不冒充真实 24 h；真实 24 h wall-clock 仍可另行复跑 |
| 文档、可复现脚本、打包、质量门、版本/迁移说明 | 各版 `docs/V2-v*.md`、`quality-gate-v*.txt` | 已交付 |

开发者门汇总（见 `docs/cutover/auto-gate-v0.2.8.json`）：**5/5 PASS，`software_capability_ready=true`**。
`bsm2_full_plant`（稳态全厂）、`soak_24h`（加速等效）、`bod5_model_evidence`、`thirty_day_cod_ss_tp`、`rollback_drill` 全部 PASS；开发者侧已无未完成门。

## 3. 使用方/业主负责（site-owner / third-party gates）

这些不是软件开发者应提交的内容，也不应阻塞“软件能力是否做完”的结论；但它们是**生产上线/Cutover GO 的现场验收门**：

| 现场门 | 提供方 | 说明 |
|---|---|---|
| 真实水厂拓扑、池容、回流/曝气配置、进水历史与运行数据 | 使用方/业主 | 私有生产数据；开发者不掌握也不能编造。开发者可提供导入/QC/分析工具，用公开数据集/合成夹具做测试。 |
| 同厂 BOD5 实验室/在线实测校验（`docs/cutover/bod5-validation.json` `lab_validated=true`） | 使用方实验室/第三方检测 | 真实水样/实验室数据；软件里的 BOD5 是 ASM2d 模型代理，不冒充实验室结果。开发者可导入并分析使用方给的数据。 |
| 物理 PLC/DCS 点位表、接线、现场网关、网络分区与 IEC 62443 现场评估 | 使用方自动化/网络安全团队 | 开发者用 loopback 协议端证明协议与安全逻辑可工作，但不能代替现场硬件联调与风险评估。 |
| 生产凭据、证书、授权与密钥管理 | 使用方 | 不进仓库、不进对话；由使用方部署时配置。 |
| 第三方标准认证/评估（GMP、ISO 15839、IEC 62443、IEC 61508/61511、FMI 3 等） | 第三方评估机构 / 使用方 | 软件仓库里的标准台账是自评代码证据，不是认证证书。 |
| 正式 Cutover 上线批准与签字 | 使用方/业主 | 软件提供自动 Gate 证据；最终上线批准由使用方签字。 |

使用方门汇总（见 `docs/cutover/auto-gate-v0.2.8.json`）：**0/3 PASS，`site_acceptance_ready=false`**（`bod5_lab_validation`、`physical_field_commissioning`、`standards_certification` 均为 `PENDING_SITE_DATA`）。
这些 `PENDING_SITE_DATA` 是**预期等待使用方/第三方输入**，不是开发者待办。开发者能协助的是：导入/分析使用方给的数据、提供公开历史数据集或合成夹具做效果验证、必要时补接口/脚本。

## 4. 测试与历史案例怎么用

- **开发者验证效果**：用默认 ASM2d 全厂合成夹具、BSM1/BSM2 公开基准/参考 oracle、UCI Water Treatment Plant 公开历史数据、回放历史决策做回归——这些属于测试证据，不冒充现场验收。
- **使用方验证现场效果**：使用方拿自己的真实进水/出水/实验室 BOD5/PLC 点位数据跑同一套 API/脚本；开发者可提供导入模板、QC 报告、分析结果与差异解释。
- **不允许**：把公开数据集/模型代理写成同厂实验室实测；把模拟网关/loopback 写成物理 PLC 验收；把开发者自评台账写成第三方认证；向使用方索要我们本来就不该拿的私有数据/凭据。

## 5. Gate 字段说明（`scripts/cutover_gate_v3.py`）

每个 Gate item 带 `owner`：
- `owner="developer"`：软件能力门；`summary.developer_pending_ids` 是开发者待办。
- `owner="site_owner"`：现场/使用方/第三方门；`summary.site_owner_pending_ids` 是等待使用方或第三方的输入。
- `summary.software_capability_ready`：所有开发者门 PASS 才为 true。
- `summary.site_acceptance_ready`：所有现场门 PASS 才为 true。
- `verdict` / `cutover_approved`：生产 Cutover 仍需全部门 PASS，所以当前仍 **NO-GO**；这不等于“软件功能没做完”——v0.2.8 起软件开发者门 **5/5 PASS / `software_capability_ready=true`**，剩余仅使用方/第三方现场门（同厂 BOD5 实验室校验、物理 PLC/DCS 现场联调、正式标准认证）。
