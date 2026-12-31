# AquaPilot

**AI 全程自动化的污水处理数字孪生与工业过程控制平台** —— 确定性工艺模型、可审计的 AI 闭环与可交互 3D 运行控制台，全部收敛在一个 Rust 单二进制服务里。

[English](README.md) · [V2 API](docs/V2-API.md) · [界面说明](docs/V2-UI.md) · [AI 自动化路线图](docs/V2-AI-AUTOMATION-PLAN.md) · [v0.2.55 发布证据](docs/V2-v0.2.55.md)

> **当前实现只有 Rust V2。** 已冻结的 TypeScript V1 原型及其旧版只读监控 API 已在 v0.2.13 删除，详见 [v0.2.55 发布证据](docs/V2-v0.2.55.md)。`docs/` 下更早的文档只作历史存档，不再代表当前实现。

## 核心能力

- **MLP 设备自适应 GPU 加速与 CPU 降级提示（v0.2.38）。** MLP 训练不再写死 CPU：新增 `GET /api/v1/ml/device` 探测 CPU 核心数、GPU 硬件（`nvidia-smi` / NVIDIA 驱动设备节点 / macOS Metal）、已编译加速特性、自动后端与降级原因；训练参数 `params.device` 支持 `auto`（默认）/ `cpu` / `cuda` / `metal`。Linux/Windows 以 `cargo build --release --features ml-cuda` 启用 CUDA（需要 NVIDIA CUDA Toolkit / nvcc 与驱动），macOS 自动启用 Metal；`auto` 优先可用 GPU，没有可用设备、未编译对应后端或初始化失败时自动降级 CPU，并在 `metrics.device`、运行详情、任务徽标、Markdown 报告与 toast 中明确告知「GPU 不可用 / 请求 CUDA 不可用」及原因；Ridge / 随机森林固定 CPU 且显式说明。ML 实验室总览新增训练设备状态条，训练表单新增设备策略下拉，详情显示「请求 cuda → 实际 CPU · 已降级 CPU」与 CPU 核数。OpenAPI 89 paths / 41 POST / 55 read；308 项测试；控制台 3,665,192 字节（gzip 1,640,260，ETag `"915b8a28baf6114e38ee918f9539cd6f"`）；release 二进制 38,184,656 字节。当前验收主机无 GPU/CUDA Toolkit，已实测设备探测、CPU 回退与提示闭环；CUDA/Metal 真实 GPU 运行需在对应硬件上复测。
- **ML 实验室与可视化 DAG 流程编排（v0.2.37）。** 控制台新增第 9 个页签「ML 实验室」，补齐模型全生命周期：数据集版本与质量统计（合成污水厂示例 / UCI 公开 30 天样例 / 已有数据集 / 已完成实验 / CSV 上传；SHA-256 内容与划分 hash、逐列统计、预览与下载）、训练/验证/测试划分预览（按时间顺序或固定 seed 随机，默认 0.70/0.15/0.15，完整案例过滤）、三种模型训练与评估（`smartcore 0.10.1` Ridge 岭回归 + 随机森林，`candle-core/candle-nn 0.11.1` 纯 Rust CPU MLP 神经网络）、train/val/test MAE/RMSE/R²/MAPE%、MLP 损失曲线、置换特征重要性、测试样本表、Markdown 报告、基于模型 artifact 的在线推理、按 `model_name` 分组的模型注册表与 champion 幂等晋级；以及基于 Cytoscape.js 的可视化 DAG 编排器（7 种节点、3 个模板、节点/连线编辑与参数表单、连线模式、自动排布、无环校验、服务端拓扑序后台执行、逐节点输出持久化与失败终止、指标门禁 `max_rmse/min_r2`、默认特征排除目标列与其它 effluent 出水列避免泄漏）。OpenAPI 73 → 88 paths（+15）/ 54 read；306 项测试；900 行合成示例实测 MLP test R² 0.8258 / RMSE 0.5933（Ridge 0.7939、随机森林 0.7047；均为演示合成数据，不代表真实厂记录）。控制台 3,657,157 字节（gzip 1,637,422，ETag `"76c9b3baf01fee51cb01ea7a76e3d862"`）；release 二进制 38,038,736 字节。
- **CSP 兼容的采样曲线解析（v0.2.36）。** `parseCsv()` 改用 `d3.csvParseRows()` + 显式表头映射，不再走 `d3.csvParse(text, row => ...)` 内部用 `new Function()` 生成行转换器的路径（被控制台严格 CSP `script-src 'self' 'unsafe-inline'` 拦截，导致「实验结果」趋势图弹出 `采样加载失败` 且曲线为空）；CSP 保持原样、未放宽 `unsafe-eval`。控制台 3,537,922 字节（公网 gzip 1,609,288，ETag `"403ef89aa34e9c709206c0c9b84e217d"`）；release 二进制 32,571,576 字节；299 项测试；本地与公网 `ui_csv_csp_v2.js` 均 5/5 PASS。89 秒 1080p 推广片见发布证据。
- **真实刚体物理引擎（cannon-es 0.20.0）+ 电影化高级特效（v0.2.35）。** 3D 控制台首次接入离线物理引擎（`vendor-cannon.js` 124,242 B，MIT）：每个整厂场景 5 座反应池 + 二沉池内运行带重力、浮力、黏性阻尼、碰撞与越界重生的示踪浮球，数量随画质 低 12 → 高 18 → 极致 24；双击池体即可向该池投放一枚，面板「投放浮球 +3 / 脉冲扰动 / 重置浮球」可交互，脉冲会施加切向与向上冲量并触发水花扩散环、上抛液滴、相机微震与水体涌动（`uFlow`/搅拌器/气泡同步加速）。高/极致档（或手动勾选）启用电影化后期通道（轻微色散、对比度/饱和度、冷阴影暖高光、暗角、颗粒）、水体 Fresnel 反射 + 高光闪烁 + 焦散、动态体积光束与发光示踪球；通道顺序 Render → Bloom → SSAO/GTAO → Output → Cinematic → FXAA/SMAA；面板实时显示 `hero · 刚体 N/目标 · 池 6 · 碰撞 · 涟漪`，`AquaPhysics` 提供 `getState/drop/impulse/reset/simulate`。299 项测试；控制台 3,537,472 字节（gzip 1,609,146）；release 二进制 32,567,864 字节（+0.98%）。物理层属于 3D 可视化与交互，工艺数值仍由 Rust 内核计算。
- **GPU 自适应渲染画质上限：低 → 极致（v0.2.34）。** 3D 控制台新增完整画质阶梯：`自动 / 低 / 均衡 / 高 / 极致 / 自定义`。低档与 v0.2.33 完全一致（像素比 1–1.6、1024 阴影、8× 各向异性、1.0× 几何、无 AO/抗锯齿），作为兼容下限；`自动` 按 WebGL 能力与渲染器分档：软件 WebGL / 移动端 / WebGL1 锁低档，硬件核显选均衡，独立显卡选高，高性能独显选极致。高档加入 16 采样 SSAO + FXAA + 1.5× 超采样（上限 3×）+ 2048 阴影 + 1.5× 几何；极致加入 GTAO + SMAA + 2× 超采样（上限 3.5×、36 MP 上限）+ 4096 阴影 + 16× 各向异性 + 1.8× 几何 + 2× 粒子；自定义面板开放 14 项参数（倍率/像素比上限/帧率保护/几何细分/粒子密度/各向异性/阴影贴图与刷新/AO/AA/泛光三项/环境反射/曝光）。离线 Three.js r160 补齐官方 `SSAOPass / GTAOPass / SMAAPass / ShaderPass / FXAAShader`（793,044 B，MIT），AO 通道排除透明/加色/精灵/粒子物体，玻璃水体光柱无黑块。帧率低于 24 FPS 时自动降低内部分辨率（下限 0.55×），高于 50 FPS 后逐步回升；右下角「◈ 画质」按钮打开 GPU 诊断、实时分辨率/帧率/Draw/三角统计与高级参数（`localStorage` 本机记忆）。299 项测试；控制台 3,378,684 字节（gzip 1,561,286）；release 二进制 32,252,344 字节（+1.02%）。
- **亮色工业界面、工艺知识图谱与分级导航（v0.2.33）。** 默认主题改为亮色工业工作台：浅钢灰画布、白色卡片、深石板文字、青绿/蓝/琥珀点缀，3D 场景同步日间化（明亮演播室光照、更浅的 PBR 材质、克制的 bloom、停用夜景全景）。离线内联 `Cytoscape.js 3.33.1` 工艺知识图谱把当前工艺链、曝气/PAC 控制、出水 KPI、AI 八阶段闭环与真实知识/策略条目连成可缩放、可点击的工程图，支持节点详情、筛选、搜索、快速定位、导出 PNG 与自动排布。AI、工业、基准三个页签改为分级子导航（共 10 个子分区），AI 高级运行参数收进 `<details>` 折叠块；新增 `Ctrl/⌘+K` 快捷命令面板、复制实验摘要/ID、紧凑模式、回到顶部，以及移动端图谱快速定位。299 项测试；控制台 3,216,537 字节（gzip 1,499,139）；release 二进制 31,928,248 字节（+3.53%）。
- **生态与稳健性补强 IV（v0.2.32）。** 又替换 4 处手写实现：传感器噪声仿真从手写 LCG + Box-Muller 换成 `rand` ChaCha12（`StdRng::seed_from_u64`）+ `rand_distr::Normal`；LLM 选择 JSON 改用 `serde_json` 流式提取，不再截首尾花括号；JSON Content-Type 校验改用 `mime` 解析器；控制台 `samples.csv` 改用离线内联 `d3-dsv` 解析，不再按逗号/换行硬切。299 项测试；控制台 2,673,530 字节（gzip 1,332,655）；release 二进制 30,838,328 字节（+0.05%）。
- **生态替换 III（v0.2.31）。** 又有 4 组手写基础实现换成成熟开源库：研究配置 Patch 改用 `json-patch` 的 RFC 7396 `merge`（删除本地递归 `merge_patch`）；Argon2 盐改用 `SaltString::generate(OsRng)`，会话令牌改用 `rand_core` 的 32 字节系统随机数（256 位熵）；CLI MCP 幂等键改用 `uuid` 标准 UUIDv4；MPC 稠密矩阵转 CSC 交给 Clarabel 自带 `CscMatrix::from`，不再手写 `colptr/rowval/nzval` 循环。298 项测试；release 二进制 30,823,992 字节（+0.24%）。
- **深度审计与安全收口（v0.2.30）。** 逐模块复查后修复 6 个真实边界问题：CSV 导入改用 `csv` 原生注释/空行处理，不再按行预切分破坏 RFC 4180 引号内换行；MQTT 通配符匹配按规范补齐 `a/#` 匹配父级 `a` 与 `$SYS` 保护；实验 worker 在取消检查回调里每 5 秒刷新运行心跳，长时单步模型（ADM1、泥线、耦合闭环）不再被看门狗误报卡死；人工确认回滚改用确认时实时点位值并拒绝重复点位目标；工单合并重复备件行后重新校验 100 万总量上限；备份临时文件改用 UUID 避免同秒并发冲突。同时把最后两处 `unsafe libc`（实例锁 `flock`、原子重命名 `renameat2`）替换为 `rustix` 安全 API 并移除直接 `libc` 依赖。298 项测试；release 二进制 30,749,104 字节（+0.11%）。
- **开发生态加固（v0.2.29）。** 用成熟开源库替换手写基础实现：标定线性代数与 12 状态 EKF 改用 `nalgebra`，UTC/RFC 3339 研究时间改用 `time`，URL/本地模型端点判定改用 `url`（修复 `127.0.0.1.evil.example` 等仿冒域名被误判为本机的问题），邮箱校验改用 `email_address`，每主体限流改用 `governor` GCRA 并定期清理过期键，MQTT PEM 证书与指纹解析改用 `rustls-pki-types` + `hex`。294 项测试；release 二进制 30,715,824 字节（+0.23%）。
- **Gzip 压缩 + ETag 缓存（v0.2.28）。** 2.67 MB 的单文件控制台通过 `tower-http` 协商 `Accept-Encoding: gzip`（`Content-Encoding: gzip`、`Vary: accept-encoding`，2,670,127 → 1,330,606 字节，-50.2%；剩余体积主要是已压缩的内联 WebP 贴图），并用 `ETag` / `If-None-Match` 做重新校验（`304`、空响应体、`Cache-Control: public, max-age=0, must-revalidate`），二次访问不再重复下载整页。JSON API 同样启用 gzip（`/api/openapi.json` 62,256 → 10,835 字节），SSE（`text/event-stream`）保持不压缩以确保增量推送。无需新增环境变量，界面不变；release 二进制 30,645,680 字节。
- **本地账号 + 游客只读（v0.2.27）。** 设置 `AQUAPILOT_ACCOUNTS=1` 即可用账号名 + 邮箱 + 密码注册（邮箱暂不发送验证码）、登录、退出并访问 `/api/v1/auth/me`；密码以 Argon2id 存储，30 天有效的 `aqs_...` 会话在库内只存 SHA-256。设置 `AQUAPILOT_GUEST_READ=1` 后，未登录访客可以游客身份只读浏览所有 GET 数据，但写操作与 AI 计算端点保持锁定，登录后才能使用。新注册账号固定为 `operator` 角色；原 `AQUAPILOT_TOKENS` 继续用于运维/管理，未设置新环境变量时完全保持旧的 Token-only 行为。
- **AI 全程自动化，人只定目标、划边界、接管异常。** 每个周期执行 感知 → 估计 → 预测 → 规划 → 校验 → 执行 → 审计 → 复盘。六里程碑任务计划（`aquapilot.task-plan/1`）是确定性的，可无副作用预检，并在 EKF 守护、护栏或候选可行性变化时记录重规划/安全事件。
- **底层是确定性内核。** ASM1、ASM2d、ADM1、Takács 二沉池、泥线、BSM1/BSM2 稳态基准、EKF 状态估计、Clarabel 驱动的 MPC 计算所有数值。大模型只从已过护栏的可行候选中选择并解释，不改目标、边界、控制器数值。
- **本地模型一等支持（v0.2.18，v0.2.19 加固）。** `AQUAPILOT_LOCAL_MODEL_URL` 对接 Ollama / LM Studio / llama.cpp / vLLM / SGLang / Xinference 等 OpenAI 兼容本地运行时：无需 API Key，模型名留空自动从 `/models` 发现，跳过 embedding/rerank/语音/图像模型并优先 qwen/llama/mistral/deepseek/gemma/phi/chat/instruct 等对话家族，支持 `GET /api/v1/ai/models` 与控制台「探测模型」；超时/不可达自动回退本地确定性规则并标记 `degraded=true`。Rust 后端纯 CPU；3D 控制台需浏览器 WebGL2（集显即可）；本地 LLM 运行时可选，CPU/GPU 均可。
- **硬安全边界。** 现场策略（`simulation`、`read_only`、`dry_run`、`auto_with_guardrails`、`manual_confirm`）、五点映射、联锁、单周期限速、两阶段哈希审计链、自动回滚、持久化急停、独立 dead-man 看门狗。
- **工业接口。** OPC UA（安全通道/订阅/显式写）、Modbus TCP、MQTT（TLS/mTLS + 证书固定）；默认模拟网关，配置真实网关后才接触现场点表。
- **资产与运维。** 设备五态状态机（运行/待机/故障锁存/检修/ESD 锁存）、故障码与健康度、维修工单；N+1 备机自动切换与释放、备件库存/工单原子扣减、可用率/MTBF/MTTR；ESD 精确复归触发前状态并支持全厂 ESD、设计寿命磨损、运行小时/日历双触发预防性维护、工单开始/取消/优先级/负责人/逾期；故障/检修时同点位健康备机可接管，ESD 始终阻断，所有动作可审计。
- **3D 数字孪生与工艺知识图谱。** Three.js r160 WebGL2/PBR 场景（离线内联、6 张离线 WebP 贴图：钢材/混凝土/水面反照率 + 2 张 1024² 法线贴图，并内置官方 SSAO/GTAO/SMAA/FXAA 后期通道），真实绑定工艺状态，采用日间工业配色：明亮演播室光照、更浅的金属/混凝土/水体材质、克制 bloom、水面顶点波动随流量变化、824 气泡浮力扰动、二沉池污泥絮体沉降与指针弹簧视差；可点击池体进入参数编辑、点击 AI 阶段查看决策链。v0.2.34 起渲染画质由 GPU 自适应阶梯驱动，从旧版低画质上限一路可拉到极致；v0.2.35 接入 cannon-es 真实刚体浮球与按档位解锁的电影化后期、水体与体积光特效。离线 Cytoscape.js 图谱把当前工艺链、控制与 KPI、AI 八阶段、知识条目和策略候选连在一起。
- **单二进制 + SQLite。** `aquapilot-v2` 同时提供 API、SSE、内嵌控制台、队列 worker、看门狗与网关轮询；实验、批量研究、AI 决策链、审计与网关状态全部落 SQLite，支持一致性备份。

## 快速开始

需要 Rust stable 工具链（edition 2021）。

```bash
cd rust-v2
cargo run --release -p aquapilot-cli -- serve \
  --bind 127.0.0.1:5173 \
  --db ./aquapilot.sqlite \
  --queue-capacity 32
```

浏览器打开 <http://127.0.0.1:5173/>。控制台、`/api/health`、`/api/auth-required`、`/api/openapi.json`、`/api/v1/presets` 公开；鉴权与角色通过 `AQUAPILOT_TOKENS` 或 `AQUAPILOT_API_TOKEN` 开启，也可用 `AQUAPILOT_ACCOUNTS=1 AQUAPILOT_GUEST_READ=1` 开启本地注册登录与游客只读（见 [`.env.example`](.env.example)）。

```bash
# 测试与质量门
cd rust-v2
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 一致性备份
./target/release/aquapilot-v2 backup --db ./aquapilot.sqlite --out ./aquapilot-backup.sqlite
```

v0.2.38 GPU 设备自适应：MLP 支持 CUDA（可选 `ml-cuda` feature）/ macOS Metal，自动探测设备并在不可用时降级 CPU，通过设备状态条、toast、任务徽标、详情警示框与报告明确告知原因；OpenAPI 89 paths / 41 POST / 55 read（+1），308 项测试，fmt/clippy/audit/auth probe/本地与公网浏览器验收通过；公网 `sparrow-k5s` 已升级 v0.2.38 并保留 `pre-v0.2.38.sqlite` 备份，见 [`docs/V2-v0.2.55.md`](docs/V2-v0.2.55.md)。上一版见 [`docs/V2-v0.2.37.md`](docs/V2-v0.2.37.md)，更早见 [`docs/V2-v0.2.36.md`](docs/V2-v0.2.36.md)、[`docs/V2-v0.2.35.md`](docs/V2-v0.2.35.md)。

## 仓库结构

| 路径 | 用途 |
| --- | --- |
| `rust-v2/` | 当前 Rust workspace：`aquapilot-domain`、`aquapilot-model`、`aquapilot-engine`、`aquapilot-service`、`aquapilot-cli` |
| `rust-v2/crates/aquapilot-service/web/` | 内嵌控制台：改 `src/` 后运行 `python3 web/build.py` 生成单文件 `index.html`（应用 CSS/JS + 离线 Three.js / Cytoscape.js vendor） |
| `rust-v2/fixtures/` | 官方/BSM 基准与 UCI 公开数据切片、BSM2 参考表 |
| `scripts/*.py` | V2 验收脚本（soak、覆盖矩阵、角色旅程、回滚、协议 E2E、看板渲染） |
| `docs/` | V2 API/UI/标准/发布证据；旧文档仅作历史留存 |
| `.github/workflows/` | Rust fmt/clippy/test CI 与 tag 发布流程 |

## 验证命令

| 命令 | 证明什么 |
| --- | --- |
| `cargo test --workspace` | 299 个单元/集成测试（模型、引擎、服务、worker） |
| `python3 scripts/coverage_v2.py` | 11 个代表性端到端服务/模型用例 |
| `python3 scripts/journeys_v2.py` | 五条角色旅程（暴雨、风机故障、PAC what-if、周报、脏数据） |
| `cargo audit` | 依赖安全审计门（上游例外见 `rust-v2/.cargo/audit.toml` 与 `SECURITY.md`） |
| `python3 scripts/auth_probe_v2.py --bin rust-v2/target/release/aquapilot-v2` | 鉴权/RBAC、55 读路径、OpenAPI 与旧路由契约探测 |
| `python3 scripts/accounts_probe_v2.py --bin rust-v2/target/release/aquapilot-v2` | 注册/登录/退出、游客只读边界与关闭注册契约探测 |
| `python3 scripts/http_compression_probe_v2.py --bin rust-v2/target/release/aquapilot-v2` | 线上 gzip 协商、ETag 304 重校验与 JSON/OpenAPI 压缩探测 |
| `BASE=... node scripts/ui_accounts_audit_v2.js` | 账号模式浏览器验收：游客只读、注册自动登录、运行实验、退出/登录 |
| `python3 scripts/local_model_e2e_v2.py --bin rust-v2/target/release/aquapilot-v2` | 本地 OpenAI 兼容模型协议 E2E（mock 服务） |
| `python3 scripts/soak_v2.py --duration 60` | 服务 soak 冒烟（不是 24 h 验收） |
| `python3 scripts/rollback_drill.py` | V2 实验 → 停机 → SQLite 备份 → 恢复 → 重启回读 |
| `python3 scripts/cutover_gate_v3.py --api ...` | 机器判定的 Cutover 门；现场门未提供前生产仍 **NO-GO** |

## 边界

- 当前版本线软件能力门已具备（BSM2 全厂稳态、BOD5 模型口径、30 天 COD/SS/TP、加速等效 soak、V2 备份恢复演练），但 **真实 24 h wall-clock soak 仍待 v0.3.0**。
- **生产 Cutover 仍是 NO-GO**：同厂 BOD5 实验室校验、物理 PLC/DCS 现场联调与网络评估、正式标准认证属于使用方/第三方现场门，仍为 `PENDING_SITE_DATA`，不是开发者可伪造的交付物。
- 这是带硬仿真边界的决策支持/控制平台，不是已认证的设计级模拟器、现场投运验收或法规合规保证。

MIT 许可，详见 [`LICENSE`](LICENSE)、[`SECURITY.md`](SECURITY.md)、[`CONTRIBUTING.md`](CONTRIBUTING.md)。
