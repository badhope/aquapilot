# AquaPilot V2 Rust 服务 API
> **当前版本 v0.2.38（2026-12-30，MLP 设备自适应 GPU 加速 + CPU 降级提示）**：
> - **HTTP/OpenAPI 契约扩展**：**89 paths / 41 POST / 55 read**（+1 path：`GET /api/v1/ml/device`，返回 `{schema:"aquapilot.ml_device.v1", cpu_cores, hardware, hardware_present, accelerator_compiled, compiled_features, gpu_available, auto_backend, degraded, reason, message, requested_options, models, fallback_policy}`；guest/viewer 只读）。训练请求 `params.device` 支持 `auto` / `cpu` / `cuda` / `metal`（其余 422）；成功运行的 `metrics.device` 与顶层 `device` 记录 `requested / backend_used / backend_label / gpu_available / degraded / reason / message / hardware / compiled_features / cpu_cores`；`/report.md` 新增训练设备行；工作流 `model.train` 节点支持 `device` 并输出 `device`。非法设备 422；不可用 GPU 自动降级 CPU 并返回 `degraded=true` + 原因，不中断训练。
> - **运行时**：Ridge / 随机森林固定 smartcore CPU；MLP 由 candle 0.11.1 执行，Linux/Windows 通过 Cargo feature `ml-cuda` 启用 CUDA（需要 CUDA Toolkit / nvcc 构建与 NVIDIA 驱动），macOS 自动启用 Metal；默认 CPU 构建可运行且无 GPU 时提示降级。`/api/metrics` 版本 `0.2.38`；前端控制台 3,665,192 B（sha256 `915b8a28baf6114e38ee918f9539cd6f461b95182d76029ee44862f818ac87a7`，gzip 1,640,260 B，ETag `"915b8a28baf6114e38ee918f9539cd6f"`）；`/api/openapi.json` 69,943 B / gzip 11,996 B（sha256 `4ba989e7a4cdefca01afad0021174b18b61fe0913d72433955e93879083cffee`）。
> - 鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为不变；说明与证据见 `docs/V2-v0.2.38.md`。
>
> **v0.2.37（2026-12-29，ML 实验室 + 可视化 DAG 流程编排）**：
> - **HTTP/OpenAPI 契约扩展**：**88 paths / 41 POST / 54 read**（由 73/34/43 +15 paths：`GET/POST /api/v1/ml/datasets`、`GET /api/v1/ml/datasets/{id}`、`GET /api/v1/ml/datasets/{id}/csv`、`POST /api/v1/ml/datasets/{id}/split`、`GET/POST /api/v1/ml/runs`、`GET /api/v1/ml/runs/{id}`、`GET /api/v1/ml/runs/{id}/report.md`、`POST /api/v1/ml/runs/{id}/predict`、`POST /api/v1/ml/runs/{id}/promote`、`GET /api/v1/workflows/templates`、`GET/POST /api/v1/workflows`、`GET/PUT/DELETE /api/v1/workflows/{id}`、`POST /api/v1/workflows/{id}/run`、`GET /api/v1/workflow-runs`、`GET /api/v1/workflow-runs/{id}`）；新增错误码 `ML_DATASET_NOT_FOUND` / `ML_RUN_NOT_FOUND` / `WORKFLOW_NOT_FOUND` / `WORKFLOW_RUN_NOT_FOUND`（404）、`ML_RUN_NOT_READY`（409）；读路径遵循既有 viewer/guest 只读，写操作需 operator+；`/api/metrics` 版本 `0.2.37`；前端控制台 3,657,157 B（sha256 `76c9b3baf01fee51cb01ea7a76e3d862dd48daf590f2258bf3fc3575e3fbc69c`，gzip 1,637,422 B，ETag `"76c9b3baf01fee51cb01ea7a76e3d862"`）；`/api/openapi.json` 69,484 B / gzip 11,864 B（sha256 `54172f4c4c94411fbff80ca2eff2090a62b2ab65af0679bbfe014ea3e75fc926`）。
> - **ML/工作流语义**：数据集支持 `synthetic_plant` / `uci_public` / `dataset` / `experiment` / `upload`，返回 SHA-256 内容/划分 hash、逐列统计、预览与 CSV；训练任务 `POST /api/v1/ml/runs` 返回 202 `{run,status_url}`，后台线程训练 Ridge（smartcore）、随机森林（smartcore）、MLP（candle CPU）；工作流保存时严格校验节点类型白名单、边端点与无环拓扑，运行按拓扑序后台执行并持久化逐节点 `output/error`。鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为不变。
> - 说明与证据见 `docs/V2-v0.2.37.md`。
>
> **v0.2.36（2026-12-29，CSP 兼容采样 CSV 解析修复）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.36`；前端控制台 3,537,922 B（sha256 `403ef89aa34e9c709206c0c9b84e217da9fda1390435ed56edf0c7cc2592696b`，公网 gzip 1,609,288 B，ETag `"403ef89aa34e9c709206c0c9b84e217d"`），仅 `parseCsv()` 改用 `d3.csvParseRows()` + 显式表头映射，避免 d3-dsv 用 `new Function()` 被严格 CSP 拦截；`/api/openapi.json` 仍 62,256 B / gzip 10,835 B。
> - 说明与证据见 `docs/V2-v0.2.36.md`。
>
> **v0.2.35（2026-12-29，cannon-es 真实刚体物理引擎 + 电影化高级特效）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.35`；前端控制台 3,537,472 B（新增离线 cannon-es 0.20.0 刚体物理与 `AquaPhysics` API、电影化 ShaderPass、水体 Fresnel、体积光束与物理/特效面板；gzip 1,609,146 B，ETag `"c144968e44f5cd67c3d29610f26aec4c"`）。
> - **纯客户端物理与特效配置**：浮球、浮力、碰撞、脉冲、水花均在浏览器端运行；画质/电影化覆盖 `fxOverride` 存于 `localStorage["aquapilot-render-quality-v1"]`，不新增/修改任何路由、环境变量、请求或响应字段；`/api/openapi.json` raw 62,256 B / gzip 10,835 B，仍为 73 paths。`window.AquaPhysics`（`getState/drop/impulse/reset/simulate`）为纯前端调试 API，不是 HTTP 接口。
> - 说明与证据见 `docs/V2-v0.2.35.md`。
>
> **v0.2.34（2026-12-29，GPU 自适应渲染画质上限 / 官方 SSAO·GTAO·SMAA·FXAA 后期通道）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.34`；前端控制台 3,378,684 B（新增 GPU 自适应渲染画质引擎与渲染面板，离线 Three.js r160 补齐官方 SSAO/GTAO/SMAA/FXAA；gzip 1,561,286 B，ETag `"e88ca0e57600fe65fd9d56fe504edf08"`）。
> - **纯客户端渲染配置**：画质档位/高级参数/帧率保护存于浏览器 `localStorage["aquapilot-render-quality-v1"]`，不新增/修改任何路由、环境变量、请求或响应字段；`/api/openapi.json` raw 62,256 B / gzip 10,835 B，仍为 73 paths。
> - 说明与证据见 `docs/V2-v0.2.34.md`。
>
> **v0.2.33（2026-12-29，亮色工业主题 / Cytoscape.js 知识图谱 / 分级子导航 / 快捷工具）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.33`；前端控制台 3,216,537 B（新增离线 Cytoscape.js 3.33.1 知识图谱、亮色主题、分级子导航与快捷工具；gzip 1,499,139 B，ETag `"0e92cd2755104f026337a6cbb50037c4"`）。
> - **图谱数据仍走既有接口**：`GET /api/v1/knowledge?limit=40` 与 `GET /api/v1/strategies?limit=8`（只读、遵循既有角色/游客只读边界），无新增/删除路由、环境变量或请求/响应字段。
> - 说明与证据见 `docs/V2-v0.2.33.md`。
>
> **v0.2.32（2026-12-29，生态与稳健性补强 IV：ChaCha12 噪声 / 流式 LLM JSON / MIME / d3-dsv）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.32`；前端控制台 2,673,530 B（离线 d3-dsv 3.0.1 内联，CSV 解析更稳健，布局与交互不变）。
> - **内部与前端替换**：状态估计噪声改用 `rand` ChaCha12 + `rand_distr` Normal；LLM 选择 JSON 改用 `serde_json` 流式提取；Content-Type 校验改用 `mime` 解析器；控制台 `samples.csv` 改用 `d3.csvParse`。无新增/删除路由、环境变量或请求/响应字段。
> - 说明与证据见 `docs/V2-v0.2.32.md`。
>
> **v0.2.31（2026-12-29，生态替换 III：JSON Merge Patch / CSPRNG 盐与令牌 / MCP UUID / Clarabel CSC）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.31`；前端 `web/index.html` 未改（2,670,127 B）。
> - **内部替换**：研究配置 Patch 改用 `json-patch` 的 RFC 7396 `merge`；Argon2 盐改用 `SaltString::generate(OsRng)`，会话令牌改用 32 字节系统随机数；CLI MCP 幂等键改用 `uuid::Uuid::new_v4()`；MPC 矩阵转 CSC 改用 Clarabel `CscMatrix::from`。无新增/删除路由、环境变量或请求/响应字段。
> - 说明与证据见 `docs/V2-v0.2.31.md`。
>
> **v0.2.30（2026-12-29，全仓深度审计与安全收口）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.30`；前端 `web/index.html` 未改（2,670,127 B）。
> - **边界修复**：CSV 导入改用 `csv` 原生注释/空行处理，RFC 4180 引号字段中的换行不再被按行预切分破坏；MQTT 主题匹配补齐 `a/#` 匹配父级 `a` 与 `$SYS` 通配符保护；长时单步模型（ADM1/泥线/耦合闭环）运行期间每 5 秒刷新运行心跳，`/api/health` 不再误报 watchdog 卡死；人工确认回滚改用确认时实时点位值并拒绝同一确认中的重复点位命令；工单合并重复备件行后重新校验 100 万总量上限；备份临时文件使用 UUID 唯一名；实例锁与原子重命名改用 `rustix` 安全 API，移除直接 `libc` 依赖。无新增/删除路由或环境变量。
> - 说明与证据见 `docs/V2-v0.2.30.md`。
>
> **v0.2.29（2026-12-29，生态替换 II：数值 / 时间 / URL / 邮箱 / 限流 / 证书）**：
> - **HTTP/OpenAPI 契约不变**：仍为 **73 paths / 34 POST / 43 read**，鉴权/RBAC、游客只读、RFC 9457 错误、SSE 与 gzip/ETag 行为均不变；`/api/metrics` 版本 `0.2.29`；前端 `web/index.html` 未改（2,670,127 B）。
> - **服务端内部替换**：标定线性代数与 12 状态 EKF 改用 `nalgebra`；研究 UTC 时间改用 `time`；本地模型端点/URL 解析改用 `url`（修复 `127.0.0.1.evil.example` 等仿冒域名被误判为本机的问题）；邮箱校验改用 `email_address`；每主体限流改用 `governor` GCRA 并定期清理过期键；MQTT PEM 证书解析改用 `rustls-pki-types`、指纹十六进制解析改用 `hex`。无新增/删除环境变量，接口请求/响应字段不变。
> - 说明与证据见 `docs/V2-v0.2.29.md`。
>
> **v0.2.28（2026-12-28，HTTP gzip 压缩 + 控制台 ETag 缓存）**：
> - 全站响应接入 `tower-http` gzip 压缩层：客户端发送 `Accept-Encoding: gzip` 时，内嵌控制台（`text/html`）与 JSON API 返回 `Content-Encoding: gzip` 与 `Vary: accept-encoding`；实测控制台 2,670,127 → 1,330,606 字节（-50.17%，解压后与原文完全一致），`/api/openapi.json` 62,256 → 10,835 字节。SSE（`text/event-stream`）、图片、gRPC 与 <32 字节响应不压缩，SSE 保持逐条增量推送。
> - 控制台 `GET /` 增加强 `ETag: "659b005139f5bf696d62e60aa65cc914..."`（SHA-256 前 16 字节）与 `Cache-Control: public, max-age=0, must-revalidate`；携带匹配 `If-None-Match` 返回 `304 Not Modified`、空响应体并保留 ETag/Cache-Control，不再重传 2.67 MB HTML；SSE 测试同时断言携带 `Accept-Encoding: gzip` 时无 `Content-Encoding`。
> - 无需新增环境变量；接口路径、鉴权/RBAC、OpenAPI 73 paths / 34 POST / 43 read 与 RFC 9457 错误契约不变；`/api/metrics` 版本 `0.2.28`。说明与证据见 `docs/V2-v0.2.28.md`。
>
> **v0.2.27（2026-12-28，本地账号注册/登录 + 游客只读）**：
> - 新增本地账号体系（`AQUAPILOT_ACCOUNTS=1` 开启；`AQUAPILOT_GUEST_READ=1` 允许匿名只读游客；`AQUAPILOT_REGISTRATION_ENABLED=false` 可关闭注册；默认不设这些变量时完全保持旧 Token-only 行为）：`POST /api/v1/auth/register`（`{username,email,password}`；账号名 3–32 字符且仅中文/字母/数字/`_`/`-`/`.`，邮箱格式校验并转小写、唯一，密码 8–128 字符；Argon2id PHC 存库；不发邮箱验证码；201 返回 `{token,expires_at,user}`，冲突 409 `USERNAME_TAKEN`/`EMAIL_TAKEN`，字段错误 422 `errors[]`）、`POST /api/v1/auth/login`（`{identifier,password}`，账号名或邮箱、大小写不敏感；成功 200 `{token,expires_at,user}`，失败统一 401 `INVALID_CREDENTIALS`）、`GET /api/v1/auth/me`（需登录，返回 `{role,subject,user}`）、`POST /api/v1/auth/logout`（只撤销当前会话，返回 `{ok,revoked}`）。会话 Token 形如 `aqs_...`，有效期 30 天，数据库只存 SHA-256；注册用户角色固定 `operator`；静态 `AQUAPILOT_TOKENS` 仍有效且优先匹配。
> - `/api/auth-required` 现在返回 `{required, role: viewer|operator|admin|guest|null, accounts_enabled, registration_enabled, guest_read, user}`。游客可访问所有鉴权 GET 读路径（`/api/v1/industrial/audit` 仍需 admin），但所有写操作与 3 个只读 POST（`/api/v1/ai/explain`、`/api/v1/ai/plan/preview`、`/api/v1/topologies/validate`）返回 401，登录账号或静态 operator Token 才可调用。
> - OpenAPI **73 paths / 34 POST / 43 read**（新增 register/login/me/logout；register/login 显式 `security: []`）；`/api/metrics` 版本 `0.2.27`；错误契约继续 RFC 9457。
> - 说明与证据见 `docs/V2-v0.2.27.md`。
>
> **v0.2.25（2026-12-28，批量研究并发修复 / 拓扑库收口 / 表单可访问性）**：
> - 前端一致性修复：批量研究详情增加 `studySeq` 请求序号与 `await loadStudy`，旧详情响应不再覆盖新研究（报告下载始终对应选中研究）；本机拓扑库默认命名 `ASM1 单池 · 自定义`、载入/删除按钮补 aria-label、载入后清理旧实验监控残留并失效在途详情；参数面板控件通过 `label for` / `id` 建立真实关联（8/8）；HTTP/OpenAPI 69 paths / 31 POST / 42 read 与错误契约不变，`/api/metrics` 版本为 `0.2.25`。
> - 说明见 `docs/V2-v0.2.25.md`。
>
> **v0.2.24（2026-12-28，流程细节打磨 / 表单校验 / 数据可用性反馈）**：
> - 前端流程修复：工艺编排失焦只更新受影响节点（不再重建流程吞掉下一次点击）、EKF 结果详情自动展示、运行表单中文校验并拒绝 0/非法值、不可用数据集在列表/详情/下拉/提交前明确说明并本地拦截、标定建议中文化、结果页新增「载入该实验配置」、取消提示中文化；HTTP/OpenAPI 69 paths / 31 POST / 42 read 与错误契约不变，`/api/metrics` 版本为 `0.2.24`。
> - 说明见 `docs/V2-v0.2.24.md`。
>
> **v0.2.23（2026-12-28，细节打磨 / 体验优化 / 多角色缺陷修复）**：
> - 控制台与 3D 数字孪生细节修复：告警中文化、`EFFLUENT_BOD_HIGH` 的 BOD 建议修复、ASM1 不再伪造 TP、自由拓扑/ADM1/泥线 3D 只画真实存在的单元、WebGL 场景按页签懒构建、顶栏单行/移动端双列预设/横向滚动提示/长文折行、JSON 弹窗 Escape+焦点陷阱+焦点恢复、skip link/ARIA Tabs/触控目标/对比度/reduced-motion。
> - 鉴权边界：无 Token 或无效 Token 时先加载公开预设并明确只读锁定，受保护请求本地拒绝，不刷 401；角色门控（viewer/operator/admin）实测通过。
> - 后端响应性：`GET /api/v1/benchmarks` 与 `GET /api/v1/industrial/standards` 首次缓存计算移入 `spawn_blocking`，不阻塞 async worker；HTTP 路径、OpenAPI 69 paths / 31 POST / 42 read 与错误契约不变，`/api/metrics` 版本为 `0.2.23`。
> - 说明见 `docs/V2-v0.2.23.md`。
>
> **v0.2.22（2026-12-28，doctor 网关/OPC UA 配置结构校验）**：
> - `aquapilot-v2 doctor` 的 gateway 检查升级为完整离线结构校验（Modbus/MQTT/OPC UA 适配器字段、映射、证书路径、安全模式等），返回 `schema_valid` 与 `adapters` 摘要，不连接网络、不输出密钥；`/api/metrics` 版本为 `0.2.22`。
> - 说明见 `docs/V2-v0.2.22.md`。
>
> **v0.2.21（2026-12-27，运维可诊断性与存储加固）**：
> - `/api/health` 新增 `"sqlite_synchronous": "normal"|"full"|"extra"`（其余字段与 healthy 判定不变）；`/api/metrics` 版本为 `0.2.21`。
> - 新增 CLI `aquapilot-v2 doctor [--db PATH] [--out FILE]`：离线只读 JSON 体检（数据库完整性/持久性/auth/AI 配置/网关配置），阻断项 exit 1；不输出任何密钥。
> - 备份 `backup_to` 发布前执行 SQLite `integrity_check`；读写/只读 SQLite 连接统一 `busy_timeout=5s`。
> - HTTP 路径、OpenAPI 69 paths、RBAC 角色与响应契约不变；说明见 `docs/V2-v0.2.21.md`。
>
> **v0.2.20（2026-12-27，结构优化 II：控制台源码化 / OpenAPI 独立模块 / SQLite 持久性选项 / 本地模型自动发现）**：
> - **API 契约不变**：OpenAPI 69 paths、POST 31、`AUTH_READ_PATHS` 42；OpenAPI 文档生成器移至 `src/openapi.rs`（1,085 行），`/api/openapi.json` 仍由 `OnceLock` 缓存后克隆；`/api/metrics` 为 `aquapilot_info{version="0.2.20"}`。
> - 本地模型 `/api/v1/ai/models` 的 `recommended_model` 与 `auto` 模型选择：跳过 embedding/rerank/语音/图像模型，优先 qwen/llama/mistral/deepseek/gemma/phi/chat/instruct 家族，再回退首个模型。
> - 新增配置 `AQUAPILOT_SQLITE_SYNCHRONOUS=normal|full|extra`（默认 normal），用于审计/现场写对掉电耐久性的要求。
> - 说明见 `docs/V2-v0.2.20.md`。
>
> **v0.2.19（2026-12-27，工业级交付收口 I：依赖安全 / CI / 验收可复现 / 文档一致性）**：> **当前版本 v0.2.19（2026-12-27，工业级交付收口 I：依赖安全 / CI / 验收可复现 / 文档一致性）**：
> - **API 契约不变**：OpenAPI 69 paths、POST 操作 31（28 写 + 3 只读 POST）、`AUTH_READ_PATHS` 42；`/api/openapi.json` 由每次请求重建改为进程级 `OnceLock` 缓存后克隆（响应内容不变）；`/api/metrics` 为 `aquapilot_info{version="0.2.19"}`。
> - 依赖供应链：`serde_json 1.0.157`、`rusqlite 0.44.0`（`libsqlite3-sys 0.41.0`）、`async-opcua 0.20.1`（`rsa 0.10.0`）；5 条 `rumqttc → rustls-webpki 0.102.8` 上游例外记录在 `rust-v2/.cargo/audit.toml` 与 `SECURITY.md`。
> - 验收脚本：新增 `scripts/auth_probe_v2.py`、`scripts/local_model_e2e_v2.py`、`scripts/ui_acceptance_v2.js`、`scripts/_harness.py`；CI 增加 `cargo audit` 与 `cargo llvm-cov --fail-under-lines 80`。
> - 说明见 `docs/V2-v0.2.19.md`。
>
> **v0.2.18（2026-12-27，本地模型一等支持 + GPU 边界澄清）**：
> - 本地模型 provider：`AQUAPILOT_LOCAL_MODEL_URL` 优先于 `AQUAPILOT_AI_BASE_URL`，裸地址自动补 `/v1`；`AQUAPILOT_AI_BASE_URL` 命中 loopback/私网/host.docker.internal/`.local` 自动归类 `provider_kind=local_model`（否则 `remote_model`；未配置 `rules`）。本地端点无需 API Key、不发 `Authorization`（`AQUAPILOT_LOCAL_MODEL_API_KEY` 可选，回退 `AQUAPILOT_AI_API_KEY`）；`AQUAPILOT_LOCAL_MODEL_NAME` 留空=`auto`，首次调用 `GET {base}/models` 取首个模型并缓存。超时：本地 `AQUAPILOT_LOCAL_MODEL_TIMEOUT_SECONDS` 默认 60（2..300），远端 `AQUAPILOT_AI_TIMEOUT_SECONDS` 默认 20（2..120）；`AQUAPILOT_AI_MAX_TOKENS` 默认 512（32..4096）；chat 请求体带 `stream:false` 与 `max_tokens`。
> - `GET /api/v1/ai/status` 新增 `provider_kind/display_name/configured_model/model_auto/local_model_configured/endpoint_source/endpoint（脱敏）/api_key_configured/api_key_required/max_tokens/local_runtimes/local_setup/note`；新增 `GET /api/v1/ai/models`（Viewer，5 秒上限探测 `GET {base}/models`）返回 `configured/local/provider/provider_kind/model/configured_model/model_auto/endpoint/reachable/models/recommended_model/error/note`；未配置/不可达/超时/非 JSON/缺 content 时 `explain` 回退本地规则并标记 `degraded=true` + `provider_error`。
> - 鉴权与契约：`AUTH_READ_PATHS` 41→42（新增 `/api/v1/ai/models`，Viewer 可读；`/api/v1/industrial/audit` 仍 Admin-only）；OpenAPI paths 68→69；POST 操作保持 31（28 写 + 3 只读 POST）；`/api/metrics` 为 `aquapilot_info{version="0.2.18"}`。
> - 控制台：「实验结果」页 AI 解读面板新增 `#ai-probe-model`「探测模型」与 `#ai-models-status`；AI 状态标签追加 `· 本地模型 / · 本地规则 / · 远端模型`；未配置显示“未配置模型端点（当前本地规则）”，可达显示模型列表与推荐模型，不可达提示自动回退。HTML 2,616,162 bytes、274 静态 ID 唯一。验收证据 `docs/V2-v0.2.18.md`。
> - **v0.2.17（2026-12-27，资产运维深挖 + 3D 法线贴图/背景雾气/物理细化）**：
> - ESD 精确复归与全厂 ESD：`assets` 新增 `pre_esd_status` / `pre_esd_failover_active`；`trip_esd` 保存触发前状态（running/standby/maintenance/fault）与备机切换标志，`reset_esd` 精确恢复原状态并仅在回到 running 且此前自动切换时恢复 `failover_active`。新增 `POST /api/v1/assets/esd`（Operator + 写限流）：`{action:"trip"|"reset", reason?}`；trip 将全部非 ESD 资产置 `esd_tripped` 并逐台写 `plant_esd_tripped` 事件 + `asset.plant_esd_tripped` 审计 + 汇总审计；reset 先逐台恢复原状态，再释放已恢复 running 主设备的自动切换备机，逐台写 `plant_esd_reset` + `asset.plant_esd_reset` 审计 + 汇总审计；返回 `action/affected/assets/asset_audit_seqs/audit_seq/audit_action`。
> - 健康磨损与双触发保养：注册资产新增可选 `design_life_hours`（100..=1000000，默认 40000）与 `calendar_due_days`（0..=3650，默认 90；0 关闭）；running 状态运行小时按 `hours/design_life_hours*100` 磨损 `health_pct`；`asset_view` 新增 `maintenance_due_reason`（runtime/calendar/both/空）、`runtime_due/calendar_due/runtime_remaining_hours/calendar_due_days/calendar_due_at/calendar_due_in_days/last_service_at/design_life_hours/health_state/pre_esd_status`；`POST /api/v1/assets/{id}/runtime` 与现场自动写运行小时均应用磨损；运行小时或日历到期（或两者同时）自动建工单，trigger 分别为 runtime/calendar/both；完成检修/最后一张工单同时重置 health=100、运行小时基线与 `last_service_at=now`。
> - 工单生命周期：`maintenance_orders` 新增 `priority`（low/normal/high/urgent）、`assignee`（≤60 字符）、`planned_hours`（1..=8760，默认 24）、`started_at/completed_at/cancelled_at/cancel_reason`；`POST /api/v1/assets/{id}/orders` 支持这些字段；`order_view` 新增 `priority/priority_label/assignee/planned_hours/due_at/overdue/started_at/completed_at/cancelled_at/cancel_reason`；列表/详情附加 `asset_status/cancel_allowed`。新增 `POST /api/v1/maintenance/orders/{id}/start`（仅 open；open→in_progress，可带 `{assignee?}`；资产非 maintenance 时转检修并激活备机，ESD 资产 409 `ASSET_INVALID_TRANSITION`；否则 409 `MAINTENANCE_ORDER_NOT_OPEN`）与 `POST /api/v1/maintenance/orders/{id}/cancel`（仅 open；资产处于 maintenance 时 409 `ORDER_KEEPING_ASSET_IN_MAINTENANCE`；写取消原因/事件/审计）。列表汇总新增 `in_progress_orders/overdue_orders`。
> - 存储与迁移：`assets` 新增 `design_life_hours/calendar_due_days/last_service_at/pre_esd_status/pre_esd_failover_active`；`maintenance_orders` 新增 7 列；`migrate_asset_columns` 同时迁移两表并回填 `last_service_at=created_at`。OpenAPI paths 65→68（新增 `/api/v1/assets/esd`、`/api/v1/maintenance/orders/{id}/start`、`/api/v1/maintenance/orders/{id}/cancel`）；POST 操作 31（28 写操作 Operator + 3 只读 POST Viewer）；`AUTH_READ_PATHS` 保持 41；`/api/metrics` 为 `aquapilot_info{version="0.2.17"}`。
> - 控制台与 3D：资产卡新增 `#asset-esd-bar`（`#asset-esd-trip` / `#asset-esd-reset` 4 秒两击确认）、健康/设计寿命/ESD 复归目标、运行剩余/日历到期/到期原因展示；工单区新增 `#asset-order-form`（设备/标题/优先级/计划工时/负责人/新建工单）与开始/取消/完成两击按钮、逾期高亮；移动端页签 4×2 网格全部可见；3D 内嵌 6 张 WebP 贴图（新增 1024² `steel_n`/`concrete_n` 法线贴图），9 材质接入 normalMap，`#abyss-bg` 雾气层 + 指针缩放视差，水面顶点振幅随 `uFlow` 变化，流动光点呼吸缩放；验收证据 `docs/V2-v0.2.17.md`。
> - **v0.2.16（2026-12-27，资产运维补完 + 3D 高清贴图/背景/物理动效）**：
> - 备机 N+1：`POST /api/v1/assets` 新增 `backup_for`（同 kind 且同 point_id/control 的备机，初始 `standby`，每主设备一台，重复 409 `ASSET_BACKUP_EXISTS`）；主设备 `fault`/`maintenance` 自动激活健康备机（`standby`、`!fault_latched`、`health>=50`）→ `running`/`failover_active`，事件 `failover_activated` + 审计 `asset.failover_activated`；主设备回 `running` 自动释放备机回 `standby`，事件 `failover_released` + 审计 `asset.failover_released`；ESD 不自动切换且始终阻断。`transition_asset` 返回 `failover:{activated,released}`；资产详情返回 `backup_assets`；视图新增 `backup_for/backup_name/failover_active`。现场互锁对 fault/maintenance 在“同点位存在健康 running 覆盖资产”时放行，`esd_tripped` 始终阻断。
> - 备件库存：新增 `GET/POST /api/v1/spare-parts`（201 + Location；重复 409 `SPARE_PART_EXISTS`）、`GET /api/v1/spare-parts/{id}`（含最近 30 条流水）、`POST /api/v1/spare-parts/{id}/adjust`（`{delta, reason, order_id?}`，入库/领用/调整，库存不足 409 `SPARE_PART_INSUFFICIENT`，写 `spare.received`/`spare.issued` 审计）。初始预置 4 种备件（`sp-bearing-6205`、`sp-mech-seal-45`、`sp-dosing-tube` 专用 dosing-pac、`sp-fuse-10a` 低库存示例）。`POST /api/v1/maintenance/orders/{id}/complete` 新增可选 `parts:[{part_id,quantity}]`（≤20 行、重复合并），单事务原子扣减库存/写流水/写 `order_part_usage` 并完成工单，任一行不足整批回滚且工单保持 open，专用备件跨资产 422 `VALIDATION_FAILED`，返回 `parts_consumed` + `spare_audit_seqs`，写 `spare.consumed` 审计。
> - 可靠性：`asset.reliability` 新增 `availability_pct`/`blocked_seconds`/`current_downtime_seconds`/`fault_count`/`maintenance_count`/`completed_repairs`/`mttr_hours`/`mtbf_hours`/`last_fault_at`；列表 summary 新增 `availability_avg_pct`/`standby_backups`/`failover_active`/`spare_parts_total`/`spare_low_stock`。
> - 存储：新增 `spare_parts`/`spare_movements`/`order_part_usage` 三表；`assets` 新增 `backup_for`/`failover_active` 列并带 `PRAGMA table_info` 前向迁移（seed 在迁移后执行，v0.2.15 旧库数据保留）；`AUTH_READ_PATHS` 39→41（新增 `/api/v1/spare-parts`、`/api/v1/spare-parts/{id}`）；OpenAPI 3.1 新增 3 条 spare-parts 路径，paths 62→65；`/api/metrics` 为 `aquapilot_info{version="0.2.16"}`。
> - 控制台：工业网关「资产与运维」新增 `#asset-stats`（平均可用率/备机与自动切换/备件低库存/保养到期）、备机/自动切换 badge、可用率/MTBF/MTTR 行、`#spare-parts-wrap`/`#spare-parts` 备件库存（入库/领用 4 秒两击确认）、维修工单 `完成工单` 按钮；3D 引擎内嵌 4 张高清 WebP 贴图（steel/concrete/water 1024² + night backdrop 1600×900）、等距柱状夜景背景、水面顶点波动 + 双 UV 细节贴图、824 气泡浮力扰动、220 污泥絮体沉降、相机指针弹簧视差；`window.__aquapilot3d.physics` 暴露实时统计；验收证据 `docs/V2-v0.2.16.md`。
> - **v0.2.15（2026-12-27，资产与运维模块）**：
> - 新增 7 条路径 / 8 个操作：`GET/POST /api/v1/assets`、`GET /api/v1/assets/{id}`、`POST /api/v1/assets/{id}/transition`、`POST /api/v1/assets/{id}/runtime`、`POST /api/v1/assets/{id}/orders`、`GET /api/v1/maintenance/orders`、`POST /api/v1/maintenance/orders/{id}/complete`。读需 Viewer，写需 Operator 并走写限流；创建资产/工单返回 `201 + Location`；重复资产 409 `ASSET_EXISTS`；非法 limit 400 `INVALID_LIMIT`。
> - 资产五态 `running/standby/fault/maintenance/esd_tripped`；8 个动作 `report_fault/reset_fault/start_maintenance/complete_maintenance/trip_esd/reset_esd/set_standby/start_running`；故障码白名单（`BEARING_OVERHEAT/SEAL_LEAK/MOTOR_OVERLOAD/VIBRATION_HIGH/CONTROL_FAULT/OPERATOR_REPORTED`）带健康度扣减；有未完成工单时 `reset_fault` 返回 409 `ASSET_MAINTENANCE_OPEN`；完成 `maintenance` 资产最后一个未完成工单释放回 `running` 并恢复 health 100%；非法转换 409 `ASSET_INVALID_TRANSITION`。
> - 现场写互锁：`fault/maintenance/esd_tripped` 资产映射点位阻断自动写（`blocked_guardrail` + 检查项 `asset_operational_interlock` + 审计 `field.write.blocked`，台账查询失败 fail-closed）；人工确认返回 409 `FIELD_ASSET_INTERLOCK`、写 `field.confirm.blocked` 且保持 pending。成功自动写按 `cycle_min/60` 为映射且 `running` 的资产累计运行小时；达到 `maintenance_due_hours` 且无未完成工单时自动生成 `trigger=runtime` 的预防性工单并写 `asset.maintenance_due` 审计。
> - 存储新增 `assets` / `maintenance_orders` / `asset_events` 三表与索引，启动预置 5 个控制回路资产（好氧曝气风机、内回流泵、RAS 泵、WAS 泵、PAC 加药泵）；`AUTH_READ_PATHS` 36→39（新增 `/api/v1/assets`、`/api/v1/assets/{id}`、`/api/v1/maintenance/orders`）；OpenAPI 3.1 为 7 条路径补全 schema/响应，paths 总数 55→62；`/api/metrics` 为 `aquapilot_info{version="0.2.15"}`。控制台「工业网关」页签新增 `#asset-card`「资产与运维」卡（4 秒两击确认，Viewer 只读）；验收证据 `docs/V2-v0.2.15.md`。
> - **v0.2.14（2026-12-27，安全与运维加固）**：
> - SIGINT/SIGTERM 均可优雅停机：停止接收新连接、排空在途 HTTP 连接（最多 10 秒；超时退出并由下次启动恢复 running/queued 工作）；`scripts/rollback_drill.py` 现在要求两次停机退出码均为 `0`（不再接受被信号直接杀死的 `-15`），证据 `docs/cutover/rollback-drill-v0.2.14.json`。
> - 全局安全响应头：`X-Content-Type-Options: nosniff`、`X-Frame-Options: DENY`、`Referrer-Policy: no-referrer`、`Permissions-Policy: camera=(), microphone=(), geolocation=()`（404/405/413 等 problem 响应也覆盖）；HTML 控制台单文件 CSP：`default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; worker-src 'self' blob:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'`。
> - OpenAPI 3.1 顶层声明 `security: [{"bearerAuth": []}]`，公开路径 `/`、`/api/health`、`/api/auth-required`、`/api/openapi.json`、`/api/v1/presets` 显式 `security: []`；其余业务操作继承 bearerAuth（与运行时鉴权一致）。
> - `/api/health` 在存储计数不可读时返回 `queue.active: null`（不再是 0）及 `queue.error`，控制台队列芯片显示 `—`；`ok=false` / `status=degraded`。
> - `scripts/cutover_gate_v3.py` 导出统一证据路径常量（默认 `rollback-drill-v0.2.14.json` / `auto-gate-v0.2.14.json`），`scripts/soak_v3.py --gate-out` 复用同一常量，修复 v0.2.13 清理后仍读取旧 `rollback-drill-v0.3.0.json` 的残留；Dockerfile 健康检查改为校验 `"ok":true`（不再只看 HTTP 200）；`.env.example` 的 token 格式与全部默认值已按代码校正。
> - **v0.2.13（Rust V2 only，2026-12-27）**：删除冻结的 TypeScript V1 原型及 V2 `legacy.rs` 只读兼容层。`AUTH_READ_PATHS` 由 39 减为 36：移除 `/api/snapshot`、`/api/topology`、`/api/history/snapshots`、`/api/standards`、`/api/limits`（均 404）；`/api/health` 移除旧字段 `authRequired`、`uptimeSeconds`、`paused`、`tickErrors`、`lastTickMs`、`simulationMinutes`。`GET /api/metrics` 为一等 V2 Prometheus 文本（`aquapilot_info{version="0.2.15"}`、`aquapilot_queue_active` / `aquapilot_queue_capacity`、`aquapilot_studies`、`aquapilot_uptime_seconds`、`aquapilot_store_healthy`；不可读时 `NaN` + `store_healthy 0`）。`scripts/rollback_drill.py` 为 V2-only 备份恢复演练（schema `aquapilot.cutover.rollback_drill.v2`），`scripts/cutover_gate_v3.py` 校验该 schema 与 `v2_stop_verified` / `backup_restore_verified` / `data_preserved`。
> - 当前公开路径：`/`、`/api/health`、`/api/auth-required`、`/api/openapi.json`、`/api/v1/presets`；`/api/metrics` 与所有 `/api/v1/*` 数据读在鉴权开启时需 Viewer。
> - 历史版本记录见 `docs/V2-v0.2.14.md`、`docs/V2-v0.2.13.md`、`docs/V2-v0.2.12.md` 及更早的 `docs/V2-v0.2.*.md` / `docs/V2-v0.0.*.md`（仅历史存档，不代表当前公开路由）。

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

### 0.0.19 取消与旧版只读别名（历史；旧别名已在 v0.2.13 删除）

长模型 `adm1`、`sludge-line`、`asm2d-adm1-loop` 现在都接收同一取消信号：ADM1 每个外层积分步、闭环每次迭代/每步检查 `cancel_requested`，命中即返回 `RunError::Cancelled`，worker 落 `cancelled`，不会把半截状态写成成功。0.0.19 曾为旧监控脚本补充 `/api/standards`、`/api/limits` 与 `/api/health` 旧字段，`/api/snapshot`、`/api/topology`、`/api/history/snapshots` 为 0.0.20 的只读迁移投影；**这些路由与旧字段已在 v0.2.13 全部删除并返回 404**，仅 `/api/auth-required` 保留为公开的角色探针（响应 `{required, role}`）。当前公开路径与鉴权读路径以本文件开头的 v0.2.14 说明和 OpenAPI 为准。

### 0.0.20 批量研究（历史；只读迁移层已删除）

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

只读迁移层 `/api/snapshot`、`/api/topology`、`/api/history/snapshots` 已在 v0.2.13 删除；`/api/metrics` 保留为一等 V2 Prometheus 指标端点（Viewer 权限）。旧版投影里的能量/SRT/F/M 字段不再提供；需要历史或控制值请使用 `/api/v1/experiments/*` 与 `/api/v1/automation/field-state`。


### 0.0.22 远程 AI 与 MCP

- `GET /api/v1/ai/status`：v0.2.18 起返回 `provider/model/mode/remote_configured/fallback` 及本地模型状态字段（`provider_kind/display_name/configured_model/model_auto/local_model_configured/endpoint_source/endpoint/api_key_configured/api_key_required/max_tokens/local_runtimes/local_setup/note`）；key 永不出现在响应。
- `GET /api/v1/ai/models`（v0.2.18，Viewer）：探测 `GET {base}/models`（5 秒上限），返回 `configured/local/provider/provider_kind/model/configured_model/model_auto/endpoint/reachable/models/recommended_model/error/note`。
- `POST /api/v1/ai/explain`：优先按 `AQUAPILOT_LOCAL_MODEL_URL`（本地，无需 Key）或回退 `AQUAPILOT_AI_BASE_URL`（OpenAI-compatible `/chat/completions`，本地地址自动归类本地模型）；模型失败/超时/不可达回退本地规则，响应带 `degraded`、`provider_kind`、`local`、`model` 与 `provider_error`。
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
