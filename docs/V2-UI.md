# V2 可视化编排台

> **v0.2.38 MLP 设备自适应 GPU 与 CPU 降级提示（2026-12-30，patch）**：ML 实验室总览 KPI 下新增训练设备状态条 `#ml-device-bar`：GPU 可用时显示「GPU 可用 · MLP 将使用 CUDA GPU / Metal GPU 加速」；不可用时琥珀色警示「GPU 不可用 · MLP 已自动降级为 CPU 训练」+ 具体原因 + CPU 核心数 + 徽标「GPU 不可用 · 降级 CPU」。训练表单新增 `#ml-train-device` 设备策略下拉（自动 / 仅 CPU / CUDA GPU / Metal GPU），下方 `#ml-train-device-note` 实时提示（如「请求 CUDA 不可用：…；训练将自动降级为 CPU，并在结果与报告中标注」）；MLP 选项文案更新为「candle · 自动 GPU / CPU」；模型切到 Ridge / 随机森林时提示固定 CPU。提交 GPU 请求且设备不可用时立即 toast 警告；训练任务列表显示 `CPU 降级` 徽标（或 `CUDA GPU`/`Metal GPU`）；训练详情在指标上方显示「GPU 不可用，已降级为 CPU 训练：<原因>」警示框，并展示「请求 cuda → 实际 CPU · 已降级 CPU」与 CPU 核心数，模型与超参数区新增「训练设备」「设备说明」两行。移动端 390×844 无横向溢出。控制台 `web/index.html` 3,665,192 B（sha256 `915b8a28...`，gzip 1,640,260 B，ETag `"915b8a28baf6114e38ee918f9539cd6f"`）；OpenAPI 89 paths / 41 POST / 55 read。证据：`docs/cutover/ui-ml-gpu-v0.2.38.json`（本地桌面+移动端，0 error/bad HTTP）、`docs/cutover/public-v0.2.38-browser.json`（公网游客设备条降级提示）、`docs/cutover/auth-probe-v0.2.38.json`；截图 `docs/screenshots/v2-ui-v0.2.38-{data,gpu-fallback,mobile-train}.png`、`aquapilot-sparrow-v0.2.38-public.png`。详见 `docs/V2-v0.2.38.md`。


> **v0.2.37 ML 实验室与可视化 DAG 流程编排（2026-12-29，patch）**：顶栏新增第 9 个页签「ML 实验室」（1600 px 宽 9 个页签全部可见），页内 4 个分级子导航：**数据集与划分 / 训练与评估 / 模型注册表 / 可视化编排**，顶部 4 个 KPI（数据集/训练任务/冠军模型/流程编排，空态显示 0）。数据集页支持来源选择（合成污水厂示例 / UCI 公开 30 天 / 已有数据集 / 已完成实验 / CSV 上传）、统计表单列布局、前 8 行预览、下载 CSV、特征复选（全选/清空）、划分比例与预览条（训练/验证/测试 630/135/135）、一键带入训练；训练页支持模型选择（Ridge 岭回归 / MLP 神经网络 / 随机森林，参数区随模型切换）、任务列表轮询并刷新详情，结果区显示 train/val/test MAE·RMSE·R²·MAPE%·MaxAbs、MLP 损失曲线、预测 vs 实际折线、置换特征重要性 Top-N、测试样本表、数据与划分元数据、超参与阶段、下载报告与晋级；注册表页显示 champion 卡片、候选列表、推理面板（首行特征 JSON 可改后运行）；可视化编排页为 Cytoscape.js 画布（节点库 7 种节点、3 个模板、节点/连线点选、右侧节点参数表单、连线模式与 Esc、自动排布、删除节点/连线、保存版本递增、校验 DAG、后台运行并逐节点展示输出/错误/耗时与历史）；移动端 390×844 无横向溢出。控制台 `web/index.html` 3,657,157 B（sha256 `76c9b3baf01fee51cb01ea7a76e3d862dd48daf590f2258bf3fc3575e3fbc69c`，gzip 1,637,422 B，ETag `"76c9b3baf01fee51cb01ea7a76e3d862"`）；OpenAPI 88 paths / 41 POST / 54 read。证据：`docs/cutover/ui-ml-lab-v0.2.37.json`（本地桌面+移动端，0 error/bad HTTP）、`docs/cutover/public-v0.2.37-browser.json`（公网游客：9 页签、KPI 0、3 模板/7 节点库）、`docs/cutover/auth-probe-v0.2.37.json`；截图 `docs/screenshots/v2-ui-v0.2.37-{data-split,train-mlp,registry,flow-run,mobile-train}.png`、`aquapilot-sparrow-v0.2.37-public.png`。详见 `docs/V2-v0.2.37.md`。


> **v0.2.36 CSP 兼容采样曲线（2026-12-29，patch）**：`web/src/app.js` 的 `parseCsv()` 由 `d3.csvParse(text, row => ...)` 改为 `d3.csvParseRows()` + 显式表头映射，避免 d3-dsv 行对象转换器在严格 CSP（无 `unsafe-eval`）下被拦截；「实验结果」的采样趋势图恢复渲染，不再弹出 `采样加载失败`。界面结构、控件与交互不变，控制台 3,537,922 B（公网 gzip 1,609,288 B，ETag `"403ef89aa34e9c709206c0c9b84e217d"`）；回归见 `docs/cutover/ui-csv-csp-v0.2.36.json` 与 `public-v0.2.36-csv-csp.json`。
>
> **v0.2.35 真实物理引擎与高级特效（2026-12-29，patch）**：`#render-dialog` 在实时指标与高级参数之间新增 `#render-fx`「物理引擎与高级效果」面板：物理引擎卡（`cannon-es 0.20.0`，实时 `hero · 刚体 N/目标 · 池 6 · 碰撞 · 涟漪`）、高级效果卡（基础模式 / 已开启 + 效果清单）、按钮「投放浮球 +3 / 脉冲扰动 / 重置浮球」、`电影化特效` 复选框（手动覆盖，存 `fxOverride`）与双击池体投放提示。双击任意反应池/二沉池可向该池投放 1 枚示踪浮球；脉冲触发水花扩散环、上抛液滴、相机微震与水体涌动。物理数量随档位 低 12 / 均衡 15 / 高 18 / 极致 24；高/极致自动开启（自定义在 `detail≥1.4` 或 `AO≠off` 或 `AA=SMAA` 或 `bloomStrength≥0.22` 时开启）：电影化 `ShaderPass`（色散 0.0014 / 对比 1.045 / 饱和 1.07 / 冷阴影暖高光 / 暗角 0.34 / 颗粒 0.026）、水体 `uFx` Fresnel 0.46 + 高光 5.5 + 焦散 0.10、3 根动态体积光柱；通道顺序 Render → Bloom → SSAO/GTAO → Output → Cinematic → FXAA/SMAA。快捷命令新增「投放示踪浮球」「物理脉冲扰动」。低档渲染上限保持 v0.2.34 下限但新增 12 枚轻量物理浮球（不再宣称与 v0.2.33 逐像素一致）。控制台 `web/index.html` 3,537,472 B（+158,788 B / +4.70%，sha256 `c144968e44f5cd67c3d29610f26aec4cf578c717d62b87373eff03d54fe1762e`，gzip 1,609,146 B / -54.51%，ETag `"c144968e44f5cd67c3d29610f26aec4c"`）；新增离线 `vendor-cannon.js` 124,242 B（gzip 36,138 B，MIT，`CANNON-LICENSE.txt`）。证据：`docs/cutover/ui-physics-fx-v0.2.35.json`（11/11：低 12 刚体/6 池/沉降 0.0573 m、面板/按钮/双击、高 18、复选覆盖、极致 24、拓扑 24/6 池、恢复自动、移动端 353 px 面板与脉冲）、`ui-render-quality-v0.2.35.json`（8/8，顶点 58,834/80,286/106,259/145,734）、`ui-acceptance-v0.2.35.json`、`ui-accounts-audit-v0.2.35.json`（`e2e_24765556`）、`public-v0.2.35-browser-acceptance.json`；截图 `docs/screenshots/v2-ui-v0.2.35-physics-{low,dialog,impulse,topology}.png`、`v2-ui-v0.2.35-fx-{high,ultra}.png`、`v2-ui-v0.2.35-mobile-physics-dialog.png`、`aquapilot-sparrow-v0.2.35-public.png`。详见 `docs/V2-v0.2.35.md`。
>
> **v0.2.34 GPU 自适应渲染画质上限（2026-12-29，patch）**：右下角新增常驻「◈ 画质」浮动按钮（`#render-open`，回到顶部上方，移动端可见）和 `#render-dialog` 渲染面板。面板包含 GPU 诊断卡（WebGL2/厂商/最大纹理/MSAA/各向异性上限/内存/线程/DPR/自动建议）、软件渲染提示、5 个预设（自动/低/均衡/高/极致）、生效档位/内部渲染分辨率/实时 FPS/Draw+三角数，以及 `<details>` 高级参数（渲染倍率 0.5–3×、像素比上限 1.6–4×、帧率保护、几何细分 1–2×、粒子密度 0.5–2.5×、纹理各向异性 1–16×、阴影贴图 1024/2048/4096 与刷新 24/12/6/2 帧、环境光遮蔽 off/SSAO/GTAO、后期抗锯齿 off/FXAA/SMAA、泛光强度/半径/阈值、环境反射、曝光）。低档与 v0.2.33 完全一致且豁免 36 MP 上限与帧率保护；`自动` 在软件 WebGL/移动端/WebGL1 保持低档、核显→均衡、独显→高、高性能独显→极致。高/极致启用官方 Three.js r160 `SSAOPass`/`GTAOPass` + `FXAAShader`/`SMAAPass`，像素比最高 4×（非低档 36 MP 上限）、4096 阴影、16× 各向异性、1.8× 几何细分与 2× 粒子；AO 通道排除透明/加色/精灵/点线/拾取盒，玻璃水体光柱无黑块。几何/粒子变化会释放旧几何、保留轨道并重建活动场景（其余 7 个 3D 页签懒重建）；低于 24 FPS 约 1.4 s 内部分辨率 −0.1（下限 0.55×），高于 50 FPS 约 5 s 后 +0.05 回升；配置本机持久化 `aquapilot-render-quality-v1`，「恢复自动」清空自定义；快捷命令面板新增「渲染与画质设置」。控制台 `web/index.html` 3,216,537 → 3,378,684 B（+162,147 B / +5.04%，sha256 `e88ca0e57600fe65fd9d56fe504edf08cdd829d524b6f0372e23f0d3794da979`，gzip 1,561,286 B，ETag `"e88ca0e57600fe65fd9d56fe504edf08"`）；离线 Three.js r160 bundle 681,976 → 793,044 B（官方 SSAO/GTAO/SMAA/FXAA/ShaderPass，MIT）。证据：`docs/cutover/ui-acceptance-v0.2.34.json`、`ui-render-quality-v0.2.34.json`（8/8 通过：低/自定义 1.25×/高/极致全部通过，hero 顶点 53,890→73,194→92,327→120,534，8 页签重建、刷新持久化、移动端面板 353 px 无溢出、0 错误）、`ui-accounts-audit-v0.2.34.json`、`public-v0.2.34-browser-acceptance.json`；截图 `docs/screenshots/v2-ui-v0.2.34-render-{dialog,custom,high,ultra}.png`、`v2-ui-v0.2.34-mobile-render-dialog.png`、`v2-ui-v0.2.34-{desktop,mobile}-default-rules.png`、`aquapilot-sparrow-v0.2.34-public.png`。详见 `docs/V2-v0.2.34.md`。

> **v0.2.33 亮色工业界面、工艺知识图谱、分级子导航与快捷工具（2026-12-29，patch）**：默认主题切为亮色工业工作台（浅钢灰底 + 白卡片 + 深石板字 + 青绿/蓝/琥珀点缀），3D 场景同步日间化（明亮演播室光照、浅色 PBR 材质、低 bloom，停用旧夜景全景与粒子背景）；`scene3d.js` / `app.css` 全量覆盖旧 ABYSS 深色组件。AI 页签新增离线内联 `Cytoscape.js 3.33.1`（MIT，434,037 B）工艺知识图谱（26 节点/29 边示例：工艺链、曝气 KPI、出水 COD/NH4-N/TN/TP/SS、AI 八阶段、复盘知识库与知识/策略条目），支持筛选、搜索、快速定位节点、点击详情与动作、适应画布、cose 自动排布、2× PNG 导出、刷新；移动端默认全图概览，选节点自动放大并展开下方详情。AI/工业/基准三个页签拆为 4/3/3 共 10 个分级子导航（带实时徽标），AI 高级参数折叠进 `<details>`；新增 `⌘K`/`Ctrl+K` 快捷命令面板、`1`–`8` 页签快捷键、复制实验摘要/ID、紧凑模式（本机记忆）、回到顶部。控制台 `web/index.html` 2,673,530 → 3,216,537 B（gzip 1,499,139 B，ETag `"0e92cd2755104f026337a6cbb50037c4"`）。扩展版 UI 验收 PASS：1600×950 / 390×844 双端 8/8 页签无溢出、0 console/pageerror，`lightTheme / graphLoaded / graphInteractions / 10 子导航 / commandPalette / advancedFold / quickTools` 全部通过；账号浏览器实测 PASS（游客只读、注册自动登录、10 min ASM2d 已完成、退出、错密码中文提示、邮箱登录、移动弹窗 353 px 适配，0 非预期错误）。证据：`docs/cutover/ui-acceptance-v0.2.33.json`、`ui-accounts-audit-v0.2.33.json`、`public-v0.2.33-browser-acceptance.json`；截图 `docs/screenshots/v2-ui-v0.2.33-{desktop,mobile}-default-rules.png`、`v2-ui-v0.2.33-{desktop-graph,desktop-command,mobile-graph,desktop-guest,desktop-register,mobile-account-dialog}.png`、`aquapilot-sparrow-v0.2.33-public.png`。详见 `docs/V2-v0.2.33.md`。

> **v0.2.32 生态与稳健性补强 IV 与界面回归（2026-12-29，patch）**：界面布局与交互不变，前端资源新增离线内联 `d3-dsv 3.0.1` 以替换手写 CSV 解析（`web/index.html` 2,670,127 → 2,673,530 B，gzip 1,332,655 B，ETag `"2785fab1421d2167498c08306df35b86"`）；release 二进制复验默认模式 1600×950 / 390×844 双端 8/8 页签无溢出、0 console/pageerror，账号模式游客只读、注册自动登录、运行 10 min ASM2d「已完成」（加载真实 samples.csv 并渲染趋势图）、退出、错密码中文提示、邮箱登录、移动弹窗 353 px 适配（0 console/error、仅 1 次预期 401），公网 PC Place 游客只读→演示账号登录→10 min ASM2d「已完成」→退出通过（0 console/HTTP 错误）。证据：`docs/cutover/ui-acceptance-v0.2.32.json`、`ui-accounts-audit-v0.2.32.json`、`public-v0.2.32-browser-acceptance.json`；截图 `docs/screenshots/v2-ui-v0.2.32-{desktop,mobile}-default-rules.png`、`v2-ui-v0.2.32-{desktop-guest,desktop-register,mobile-account-dialog}.png`、`aquapilot-sparrow-v0.2.32-public.png`。详见 `docs/V2-v0.2.32.md`。

> **v0.2.31 生态替换 III 与界面回归（2026-12-29，patch）**：界面、交互与前端资源完全不变（`web/index.html` 仍 2,670,127 B，gzip 1,330,606 B，ETag `"659b005139f5bf696d62e60aa65cc914"`）；release 二进制复验默认模式 1600×950 / 390×844 双端 8/8 页签无溢出、0 console/pageerror，账号模式游客只读、注册自动登录、运行 10 min ASM2d「已完成」、退出、错密码中文提示、邮箱登录、移动弹窗 353 px 适配（0 console/error、仅 1 次预期 401），公网 PC Place 游客只读→演示账号登录→10 min ASM2d「已完成」→退出通过（0 console/HTTP 错误）。证据：`docs/cutover/ui-acceptance-v0.2.31.json`、`ui-accounts-audit-v0.2.31.json`、`public-v0.2.31-browser-acceptance.json`；截图 `docs/screenshots/v2-ui-v0.2.31-{desktop,mobile}-default-rules.png`、`v2-ui-v0.2.31-{desktop-guest,desktop-register,mobile-account-dialog}.png`、`aquapilot-sparrow-v0.2.31-public.png`。详见 `docs/V2-v0.2.31.md`。

> **v0.2.30 深度审计与界面回归（2026-12-29，patch）**：界面、交互与前端资源完全不变（`web/index.html` 仍 2,670,127 B，gzip 1,330,606 B，ETag `"659b005139f5bf696d62e60aa65cc914"`）；release 二进制复验默认模式 1600×950 / 390×844 双端 8/8 页签无溢出、0 console/pageerror，账号模式游客只读、注册自动登录、运行 10 min ASM2d「已完成」、退出、错密码中文提示、邮箱登录、移动弹窗 353 px 适配（0 console/error、仅 1 次预期 401），公网 PC Place 游客只读→演示账号登录→10 min ASM2d「已完成」→退出通过（0 console/HTTP 错误）。证据：`docs/cutover/ui-acceptance-v0.2.30.json`、`ui-accounts-audit-v0.2.30.json`、`public-v0.2.30-browser-acceptance.json`；截图 `docs/screenshots/v2-ui-v0.2.30-{desktop,mobile}-default-rules.png`、`v2-ui-v0.2.30-{desktop-guest,desktop-register,mobile-account-dialog}.png`、`aquapilot-sparrow-v0.2.30-public.png`。详见 `docs/V2-v0.2.30.md`。

> **v0.2.29 生态替换与界面回归（2026-12-29，patch）**：界面、交互与前端资源完全不变（`web/index.html` 仍 2,670,127 B）；后端替换数值/时间/URL/邮箱/限流/证书解析后，用 release 二进制复验默认模式 1600×950 / 390×844 双端 8/8 页签无溢出、0 console/pageerror，以及账号模式游客只读、注册自动登录、运行 10 min ASM2d「已完成」、退出、错密码中文提示、邮箱登录、移动弹窗 353 px 适配（0 console/error、仅 1 次预期 401）。证据：`docs/cutover/ui-acceptance-v0.2.29.json`、`ui-accounts-audit-v0.2.29.json`、`public-v0.2.29-browser-acceptance.json`；截图 `docs/screenshots/v2-ui-v0.2.29-{desktop,mobile}-default-rules.png`、`v2-ui-v0.2.29-{desktop-guest,desktop-register,mobile-account-dialog}.png`、`aquapilot-sparrow-v0.2.29-public.png`。详见 `docs/V2-v0.2.29.md`。

> **v0.2.28 页面压缩与缓存（2026-12-28，patch）**：界面与交互不变（默认模式 1600×950 / 390×844 双端 8/8 页签无溢出、0 console/pageerror；账号模式注册/登录/运行/退出/移动端弹窗复验通过）。传输层接入 gzip：`Accept-Encoding: gzip` 下首页 2,670,127 → 1,330,606 字节（-50.17%），OpenAPI 62,256 → 10,835 字节；首页返回 `ETag` + `Cache-Control: public, max-age=0, must-revalidate`，再次访问携带 `If-None-Match` 返回 `304` 空响应，省掉 2.67 MB 整页重传；SSE 保持不压缩。证据：`docs/cutover/http-compression-probe-v0.2.28.json`、`ui-acceptance-v0.2.28.json`、`ui-accounts-audit-v0.2.28.json`，截图 `docs/screenshots/v2-ui-v0.2.28-{desktop,mobile}-default-rules.png`、`v2-ui-v0.2.28-{desktop-guest,desktop-register,mobile-account-dialog}.png`。详见 `docs/V2-v0.2.28.md`。

> **v0.2.27 本地账号与游客只读（2026-12-28，patch）**：账号开启时右上角出现「登录 / 注册」（已登录显示「账号 · 用户名」）替代原 Token 按钮；未登录游客看到顶部横幅「游客只读模式：可以浏览只读内容；登录或注册后即可运行实验、编排工艺与使用 AI 闭环。」，可浏览全部只读页签与数据，但启动实验等写操作禁用并显示「登录后可用」。账号弹窗含登录/注册两个页签：注册填写账号名、邮箱、密码（提示「邮箱暂不发送验证码，填写即可注册并开始使用。」），校验失败中文化；注册成功自动登录并刷新进入工作台，刷新/重开页面保持登录；已登录弹窗可退出登录。底部「使用访问令牌（管理员 / 运维）」切换到原 Token 弹窗；不开启账号时界面完全保持旧 Token 行为。账号模式证据：`docs/cutover/ui-accounts-audit-v0.2.27.json`（桌面游客只读、注册自动登录、运行 10 min ASM2d 实验成功、退出后回到游客、错误密码中文提示、邮箱登录、390×844 弹窗无溢出，0 console/pageerror），截图 `docs/screenshots/v2-ui-v0.2.27-{desktop-guest,desktop-register,mobile-account-dialog}.png`；默认模式 `ui-acceptance-v0.2.27.json` 双端 8/8 页签通过。

> **截图留存策略（2026-12-28）**：公开仓 `docs/screenshots/` 只保留当前版本验收截图与 11 张宣传概念图；全部历史截图/宣传候选归档到本地宣传素材库（不随 Git 上传），下文历史图片引用以文字标注归档文件名。新生成截图默认被 `.gitignore` 忽略，仅人工挑选后 force-add。详见 `docs/screenshots/README.md`。

> **v0.2.26 全页签深度巡检（2026-12-28，patch）**：高级 JSON 按模型校验配置形状（`asm2d` 不再误收 `{plant:...}` 包装），导入/应用失败不污染状态，导出下载更稳、同一文件可重复导入；空 `reactors` / `units` 时工艺链与拓扑参数面板显示空态，不再无限递归；自定义工况清空后预览复位且四个输入有 `label for`；8 个页签展开全部折叠内容后 175 个可见控件 0 无名称、0 未关联 label、0 <24 px；结果趋势图 SVG 描述改为「NH4-N 出水趋势」等中文文本；状态估计按工况动态显示最短时长（`nh4_drift` 480 / `cod_offline` 360 / `compound` 600 分钟）并在前端中文拦截。证据 `docs/cutover/ui-deep-audit-v0.2.26.json`、`ui-estimation-audit-v0.2.26.json`、`ui-results-ai-v0.2.26.json`、`ui-models-audit-v0.2.26.json`、`ui-industrial-audit-v0.2.26.json`、`ui-a11y-v0.2.26.json`、`ui-responsive-v0.2.26.json`、`ui-acceptance-v0.2.26.json` 与 `docs/screenshots/v2-ui-v0.2.26-{desktop,mobile}-default-rules.png`。详见 `docs/V2-v0.2.26.md`。
>
> **v0.2.25 并发修复与表单可访问性（2026-12-28，patch）**：批量研究 `loadStudy` 增加 `studySeq` 防旧详情覆盖、`refreshStudies` 等待详情加载（取消旧研究后新建研究，下载报告中不再串旧研究）；本机拓扑默认命名 `ASM1 单池 · 自定义`、载入/删除按钮 aria-label、载入后 `renderTelemetry` 清旧监控并 `detailSeq` 失效旧详情；参数面板 `field()`/`selectField()` 通过 `bindControlId` 生成 id 与 `label for`，好氧池 8/8 控件可被 `labels` 关联。证据 `docs/cutover/ui-polish-v0.2.25.json`、`ui-regression-v0.2.25.json`、`ui-topology-polish-v0.2.25.json`、`ui-auth-dialog-v0.2.25.json`、`ui-responsive-v0.2.25.json`、`ui-a11y-v0.2.25.json`、`ui-roles-v0.2.25.json` 与 `docs/screenshots/v2-ui-v0.2.25-{desktop,mobile}-default-rules.png`。详见 `docs/V2-v0.2.25.md`。
>
> **v0.2.24 流程细节打磨（2026-12-28，patch）**：工艺编排参数编辑只做局部刷新（`refreshFlowAfterEdit`），失焦不再重建 `#flow` / `#inspector` 吞掉下一次点击；EKF 运行完成立即渲染详情；运行表单新增中文校验（时长/采样/步长/泥线天数/步数预算）；数据集不可用在列表显示「有效 N/8 行」、详情黄色说明、标定下拉标注并提交前本地拦截，标定建议中文化；结果页新增「载入该实验配置」；取消提示中文化。自定义 `http` 证据 `docs/cutover/ui-interactions-v0.2.24.json`、`ui-a11y-v0.2.24.json`、`ui-roles-v0.2.24.json` 与双端截图 `docs/screenshots/v2-ui-v0.2.24-{desktop,mobile}-default-rules.png`。详见 `docs/V2-v0.2.24.md`。
>
> **v0.2.20 控制台源码化（2026-12-27，patch）**：2,616,162-byte 单文件控制台拆为 `web/src/{index.template.html,app.css,app.js,vendor-three.js,scene3d.js}`，新增 `web/build.py` 确定性内联生成 `web/index.html`（首拆产物与 v0.2.19 逐字节一致）；CI 新增 `web/build.py --check`，`CONTRIBUTING.md`/`AGENTS.md` 已更新。界面显示与交互无变化（274 静态 ID 唯一、3 段 inline JS `node --check` PASS）；release 双端 8/8 页签无溢出、0 console error，截图 `docs/screenshots/v2-ui-v0.2.20-{desktop,mobile}-default-rules.png`，证据 `docs/cutover/ui-acceptance-v0.2.20.json`；详见 `docs/V2-v0.2.20.md`。
>
> **v0.2.19 工业级交付收口（2026-12-27，patch）**：
> **v0.2.19 工业级交付收口（2026-12-27，patch）**：控制台 UI 无改动（HTML 2,616,162 bytes、274 静态 ID 唯一、3 段 inline JS `node --check` PASS）；新增可复现浏览器验收入库 `scripts/ui_acceptance_v2.js`（桌面 1600×950 / 移动 390×844 DPR2 全 8 页签无溢出 + AI 探测按钮默认规则/`EXPECT_LOCAL=1` 本地模型模式，输出 JSON 报告与截图）；本版 release 实测默认规则模式双端 8/8 页签无溢出、0 console error，默认规则截图 `docs/screenshots/v2-ui-v0.2.19-{desktop,mobile}-default-rules.png`；本地 mock 模式（`EXPECT_LOCAL=1`）双端同样 8/8 无溢出、0 error，探测状态 `本地模型可达 · 2 个模型：qwen2.5:7b、llama3.2:3b`，截图 `v2-ui-v0.2.19-{desktop,mobile}-local-model.png`，证据 `docs/cutover/ui-acceptance-v0.2.19.json` 与 `docs/cutover/ui-acceptance-v0.2.19-local-model.json`；详见 `docs/V2-v0.2.19.md`。
>
> **v0.2.18 本地模型状态/探测 UI（2026-12-27，patch）**：
> **v0.2.18 本地模型状态/探测 UI（2026-12-27，patch）**：AI 状态标签（`#ai-provider` 与 AI 闭环页 `#ai-loop-provider`）在 `provider · model` 后追加 `· 本地模型` / `· 本地规则` / `· 远端模型`，`title` 显示端点（脱敏）、是否需要 API Key、回退策略；「实验结果」页 AI 解读面板新增 `#ai-probe-model`「探测模型」按钮与 `#ai-models-status`：本地模型可达显示 `本地模型可达 · N 个模型：…` 与推荐模型（tooltip 含端点/当前模型），未配置显示 `未配置模型端点（当前本地规则）`，不可达显示错误摘要并 toast 提示自动回退；状态标签随 `loadAiStatus()` 轮询同步。桌面 1600×950 / 移动 390×844 DPR2：8/8 页签无横向溢出、0 console error；`#ai-provider` 本地模型实测 `local-openai-compatible · qwen2.5:7b · 本地模型`，探测状态 `本地模型可达 · 2 个模型：qwen2.5:7b、llama3.2:3b`；默认规则模式 `local-evidence · rules-v1 · 本地规则` + `未配置模型端点（当前本地规则）`。274 静态 ID 唯一，HTML 2,616,162 bytes；截图 `docs/screenshots/v2-ui-v0.2.18-ai-local-model.png`、`v2-ui-v0.2.18-mobile-ai-local-model.png`、`v2-ui-v0.2.18-ai-default-rules.png`、`v2-ui-v0.2.18-mobile-ai-default-rules.png`；验收证据 `docs/cutover/ui-acceptance-v0.2.18.json`。
>
> **v0.2.17 资产运维深挖 + 3D 法线贴图/雾气背景/全界面巡检（2026-12-27，patch）**：资产卡新增 `#asset-esd-bar`（`#asset-esd-note`、`#asset-esd-trip`、`#asset-esd-reset`，4 秒两击确认，ESD 锁存时红色激活、全 ESD 时停机禁用、无 ESD 时复归禁用）；资产卡展示健康度与状态标签（良好/关注/较差/耗尽）、设计寿命、ESD 复归目标、运行小时剩余量、日历到期天数/关闭状态、到期原因（运行小时/日历/运行+日历）；工单区新增 `#asset-order-form`（`#asset-order-asset`/`#asset-order-title`/`#asset-order-priority`/`#asset-order-planned`/`#asset-order-assignee`/`#asset-order-submit`），工单卡展示优先级徽标、负责人、计划工时、截止/已逾期，open 工单显示 `开始维修`/`取消工单`（仅 cancel_allowed）/`完成工单`，均 4 秒两击确认；`renderAssets` 汇总逾期 >0 时追加 `· 逾期 N`，统计胶囊同显；`assetEsdAction()`、`orderAction()`、`createAssetOrder()` 接线。移动端 ≤820px 页签改为 4 列×2 行网格（8 个全部可见），≤760px 工单表单设备/标题/负责人/按钮全宽。3D 新增 `steel_n`/`concrete_n` 1024² 法线贴图（9 材质 normalMap）、`#abyss-bg` 9 团 screen 雾气 + `scale(1.035)` 指针视差、水面振幅随 uFlow、流动光点呼吸缩放；6 贴图 loaded，272 静态 ID 唯一，HTML 2,613,300 bytes。验收：桌面/移动 8/8 页签无溢出、0 console error；全厂 ESD 触发/复归、工单新建/开始/完成/取消、备件 +1/-1、Viewer 20+8+2+6+3 按钮全部禁用均已实测；22 张截图 `docs/screenshots/v2-ui-v0.2.17-*.png`。
>
> **v0.2.16 资产运维补完 + 3D 高清贴图/背景/物理动效（2026-12-27，patch）**：工业网关「资产与运维」新增 `#asset-stats` 指标胶囊（平均可用率 / 备机数+自动切换中 / 备件低库存 / 保养到期）；`renderAssets()` 摘要改为 `N 台 · 运行 · 备机 · 锁定 · 保养到期 · 待处理工单`，移动端自动换行（修复 390px 下 27px 横向溢出）；资产卡新增 `备机 → 主设备` / `自动切换中` badge 与可用率/故障次数/MTTR/MTBF 行；新增折叠 `#spare-parts-wrap` / `#spare-parts` 备件库存（4 种种子备件、低库存高亮、`入库 +1` / `领用 -1` 4 秒两击确认，toast 带审计号）；维护工单列表新增 `完成工单` 按钮（4 秒两击确认）；资产操作 toast 追加备机自动接管/释放提示；Viewer 下 20 个资产按钮 + 8 个备件按钮全部 disabled。3D 引擎（第 3 段 script）内嵌 4 张离线 WebP 贴图（steel/concrete/water 1024²、backdrop industry night 1600×900），PBR 材质接入 map/bumpMap，`#abyss-bg` 与 8 个 3D 场景使用夜景全景背景；水面双 UV 细节贴图 + 顶点波动 + `uFlow` 绑定 KLa/RAS/WAS，824 气泡浮力扰动，220 二沉池污泥絮体旋转沉降，hero/topo 指针弹簧视差，阴影贴图每 24 帧/切场景刷新；`window.__aquapilot3d.physics` 暴露 `time/pointer/flocCount/bubbleCount/waterSurfaces/texturesLoaded`。release 实测桌面 1600×950 / 移动 390×844 DPR2 8/8 页签无溢出、0 console error；资产 UI 实测备件 6→7（审计 #1）、备机注册 201→故障自动接管→复位自动释放、工单完成按钮消失（审计 #8）；3D 实测 4 贴图 loaded、`frameDiff/timeAdvanced/pointerSpringActive=true`、`waterFlow=0.805`、`flocCount=220`、`bubbleCount=824`、`waterSurfaces=13`；261 静态 DOM ID 全唯一；HTML 2,082,976 bytes。截图：`docs/screenshots/v2-ui-audit-v0.2.16-{hero,assets,assets-failover,desktop,mobile,mobile-assets}.png`。
>
> **v0.2.15 资产与运维卡（2026-12-27，patch）**：工业网关页签在「现场自动执行与急停」卡后新增 `#asset-card`「资产与运维」：`#asset-summary` 汇总（总数/运行/拦截/保养到期/待处理工单），`#asset-list` 展示 5 个预置控制回路资产（名称、ID、状态徽标、点位·控制量、健康度、运行小时/维护阈值、故障码、动作按钮），`#asset-orders-wrap` 折叠展示最近 8 条维修工单（`#asset-orders` / `#asset-order-count`）。`renderAssets()` 与 `assetAction()` 接线：按钮 `data-asset-id` / `data-asset-action` 事件委托，4 秒两击确认（首次点击变「再点确认」并 toast 提示，超时复位），成功后 toast 带审计号并刷新资产/工单；`loadIndustrial()` 并行拉取 `/api/v1/assets` 与 `/api/v1/maintenance/orders?limit=8` 并 10 s 轮询；Viewer 下按钮禁用带 title，角色切换重绘。release 实测桌面 1600×950 / 移动 390×844 DPR2 8/8 页签无横向溢出、0 console error；资产卡 5 条、首击武装、再击上报故障成功：汇总 `运行 5 · 拦截 0` → `运行 4 · 拦截 1`、首条徽标「故障锁存」、toast `设备已更新：好氧曝气风机（DO 回路） → 故障锁存（审计 #1）`；255 个静态 DOM ID 全唯一。截图：`docs/screenshots/v2-ui-audit-v0.2.15-assets.png`、`...-desktop.png`、`...-mobile.png`。
>
> **v0.2.3 历史上下文行（2026-12-26，patch）**：无新增页签/控件/布局；AI 页签自动实验结果卡在基线成本行下新增 `#autolab-history-context`：显示历史归集样本数；有重算变体时显示“已将 `kn-hist-dc-…` 的控制作为 `history_best_replay` 重新仿真”，无样本/被跳过时显示原因。release 验收（1920×993）：页头 `v0.2.3`，从 UI 运行自动实验显示 5 假设/5 变体、`history_best_replay` #2 Pareto 前沿与历史行；重新加载后控制台 0 error；桌面 1920/1905 无溢出；390×844 `innerWidth=390`、`scrollWidth=390`、`bodyScrollWidth=390` 无横向溢出；截图 `docs/screenshots/v2-ui-audit-v0.2.3-history-replay.png`。

> **v0.2.2 release 记录（2026-12-26，patch）**：无新增页签/控件/布局变化；AI 闭环页头介绍补一句 v0.2.2 边界证据说明，页头版本胶囊由 `/api/health` 显示 `v0.2.2`。release 验收（1920×993）：控制台 0 error，`innerWidth=1920`、`scrollWidth=1905` 无横向溢出；截图 `docs/screenshots/v2-ui-audit-v0.2.2-release.png`。独立心跳/Modbus loopback/回滚/30 天证据见 `docs/V2-v0.2.2.md`。

> **v0.2.1 待确认清单、知识归集与 dead-man 状态（2026-12-26，patch）**：工业网关「现场自动执行与急停」卡新增待确认写入清单 `#field-pending`：每条显示周期、状态、点位前后值、确认 ID 与「确认写入」/「拒绝」按钮（`data-field-confirm` / `data-field-reject` 事件委托）；`decideFieldPending(id, confirm)` 调 `POST /api/v1/automation/field-confirmations/{id}/confirm|reject`，toast 返回写入点数/审计号并刷新网关点；`loadIndustrial` 10 s 轮询同步 pending。Viewer 下安全控制、待确认确认/拒绝、`#knowledge-backfill` 全部 disabled 并带 title；现场状态行显示「独立心跳看门狗待命/独立心跳监控中（age/timeout）」。AI 页签「3 · 自动实验与复盘知识库」新增「归集历史记录」按钮（operator；调 `POST /api/v1/knowledge/backfill`），完成后刷新最近知识条目并显示扫描/新增/跳过/审计号。无新增页签；390×844 实测 `innerWidth=390`、`scrollWidth=375` 无横向溢出；Viewer 控制台 error `[]`。release 截图：`v2-ui-audit-v0.2.1-pending.png`、`v2-ui-audit-v0.2.1-confirmed.png`、`v2-ui-audit-v0.2.1-backfill.png`、`v2-ui-audit-v0.2.1-viewer-gated.png`、`v2-ui-audit-v0.2.1-mobile-pending.png`。

> **v0.2.0 现场自动执行与急停 UI（2026-12-26，原 0.0.49）**：「工业网关」页签顶部新增「现场自动执行与急停」卡：状态胶囊 `模拟网关 · 未接现场`/`真实网关配置`、急停状态 `急停中 · 禁止自动写`、现场执行策略下拉（5 档）+「保存策略」+「急停」+「解除急停」，显示当前策略/更新时间/最近操作原因与网关说明；operator 可操作，Viewer 下策略下拉与三个按钮全部 disabled 并带 title；10 s 轮询同步现场状态。「AI 闭环」发起表单新增「现场写入策略（覆盖）」（默认跟随现场策略并动态显示当前策略）与「现场故障注入（验收）」（无/单次通信超时/持续通信超时/联锁打开/点位质量坏）；模式文案改为「自动执行」，toast 标注现场策略。回放概览新增「现场写入 · `<effective_policy>`」统计（写入点数/拦截周期/安全保持/急停），已执行动作标注“含现场写入/仿真内”；周期快照新增「现场执行」行（策略 · 状态 · 已写点数/未写原因），来源区分“已执行（含现场写入）/现场拦截”，证据 JSON 含 `field_execution` 命令/回滚/审计序号。390×844 实测 `innerWidth=390`、`scrollWidth=375` 无横向溢出；Viewer 控制台 error `[]`。release 截图：`v2-ui-audit-v0.2.0-field-safety.png`、`v2-ui-audit-v0.2.0-estop.png`、`v2-ui-audit-v0.2.0-ai-form.png`、`v2-ui-audit-v0.2.0-ai-field-replay.png`、`v2-ui-audit-v0.2.0-viewer-gated.png`、`v2-ui-audit-v0.2.0-mobile-field.png`。

> **v0.1.0 自动实验与知识库卡（2026-12-26，语义化版本起点；原 0.0.48）**：AI 页签在「2 · 滚动 MPC」下新增「3 · 自动实验与复盘知识库」卡（只新增卡，不新增页签）：按钮「生成假设并自动实验」需 operator（Viewer 禁用并给 title）、「刷新知识库」只需 viewer；结果卡用 3 个指标（假设/变体数、最佳可行变体、策略候选回归门 通过/拒绝 + accepted + 情景数）、4 行变体表（排名/可行/成本/TN/成本变化，Pareto 前沿标记）、5 项回归检查明细、策略进入后续闭环提示、折叠完整证据 JSON；下方「最近知识条目」显示最近 6 条带 kind 胶囊与摘要的证据条目。AI 回放概览新增「自动实验策略」统计（执行 / 生成 · 已采纳；`title` 显示完整策略名），周期快照、规划/护栏/执行/复盘与 evidence JSON 显示 `自动实验策略：combo_low_do_high_recirc（DO · 内回流 · RAS · WAS · PAC）`。响应式：≤480px 指标卡改单列；≤820px AI 两列网格改 `minmax(0,1fr)`、变体表 `table-layout:fixed` 100% 宽不产生横向滚动条；390×844 实测 `innerWidth=390`、`scrollWidth=375`（无横向溢出，变体表 305px 容器内完全展开）。release 截图：`v2-ui-audit-v0.1.0-ai-form.png`、`v2-ui-audit-v0.1.0-autolab.png`、`v2-ui-audit-v0.1.0-knowledge.png`、`v2-ui-audit-v0.1.0-ai-strategy-replay.png`、`v2-ui-audit-v0.1.0-mobile-ai.png`、`v2-ui-audit-v0.1.0-mobile-autolab.png`。仅仿真 `field_write=false`。

> **0.0.47 AI 闭环联动 MPC（2026-12-26）**：AI 发起卡新增「闭环情景」（正常/暴雨/低温/冲击负荷/风机故障）与「MPC 多变量候选」（启用 AI 选权重/情景；关闭单变量基线）两个下拉，`startAiCycle` 提交 `scenario`、`mpc_enabled`；回放概览新增「MPC 联动」指标（执行/生成），周期快照“动作”与规划/护栏/执行/复盘文本显示 `MPC 多变量协同（DO · 内回流 · RAS · WAS · PAC）`，证据 JSON 带 `multi_control`/`rollback_controls`。保留 0.0.46 MPC/Pareto 卡，不新增页签；390×844 无横向溢出（`scrollWidth=390`），Viewer 下启动/MPC 按钮 disabled。release 截图：`v2-ui-audit-0.0.47-ai-form.png`、`v2-ui-audit-0.0.47-ai-mpc-replay.png`、`v2-ui-audit-0.0.47-mobile-ai.png`、`v2-ui-audit-0.0.47-mobile-form.png`。

> **0.0.46 AI 页签 MPC 卡（2026-12-26）**：在「AI 闭环」页签既有“发起无人值守闭环”卡下新增紧凑卡「2 · 滚动 MPC 多目标优化」：预测时域 24/48/72 h、目标偏好（均衡/水质优先/节能优先），按钮「求解并验证 MPC」与「对比 Pareto 前沿」（均需 operator，Viewer 禁用）；不新增页签。求解结果展示状态、全厂目标变化、求解/线性化耗时（3 指标卡）、当前 vs 建议首步控制表、4 段计划摘要与折叠完整 JSON；Pareto 展示 4 个权重预设的前沿/被支配状态、改善率、均衡评分、首步建议与推荐点。页头与结果均标明仅仿真 `field_write=false`。390×844 实测无横向溢出（`innerWidth=scrollWidth=bodyScrollWidth=390`）；release 截图：`v2-ui-audit-0.0.46-mpc-solved.png`、`v2-ui-audit-0.0.46-mpc-pareto.png`、`v2-ui-audit-0.0.46-viewer-gated.png`、`v2-ui-audit-0.0.46-mobile-ai.png`、`v2-ui-audit-0.0.46-mobile-mpc.png`。

> **0.0.45 基准页更新（2026-12-25）**：「基准标定」页签默认展开的 `bsm1-official` 现显示“通过 / 官方全厂对齐 / 官方参数集”，Table 6 行全部为“通过”（如 `effluent.S_NH 1.407 vs 1.733 误差 18.8% 通过`、`effluent.S_O 0.517 vs 0.491 5.2% 通过`）；旧 `bsm1-calibrated` 仍显示 `(withdrawn)` 与未过项；BSM2 仍显示 9 项缺失模块。无新增控件，界面结构与 0.0.44 一致；release 截图：`v2-ui-audit-0.0.45-bench-official.png`、`v2-ui-audit-0.0.45-bench-legacy.png`、`v2-ui-audit-0.0.45-mobile-bench.png`。

> **0.0.44 基准页语义更新（2026-12-25）**：「基准标定」页签默认展开 `bsm1-official`（不再默认展开 `bsm1-calibrated`）；卡片标题/notes 来自后端：官方 BSM1 显示“部分对齐 / 存在未通过项 / 官方参数集”，Table 6 行显示 `effluent.S_S 0.883 通过`、`effluent.S_NH 1.168 32.6% 未过`、`effluent.S_NO 9.544 通过`、`effluent.S_O 0.681 38.7% 未过`、`effluent.TSS 12.231 通过`、`clarifier.underflow_TSS 6091.401 通过`；旧候选卡标题显示 `BSM1 Table 6 — legacy calibration candidate (withdrawn)`；BSM2 仍列 9 项缺失模块。其余 7 个页签、Token 内联对话框、角色门控、hash/sessionStorage 不变。390×844 实测 `innerWidth=scrollWidth=bodyScrollWidth=390`、无横向溢出。截图：`v2-ui-audit-0.0.44-bench-official.png`、`v2-ui-audit-0.0.44-bench-legacy.png`、`v2-ui-audit-0.0.44-mobile-bench.png`。

> **0.0.43 状态估计页签与坏数据降级（2026-12-25）**：新增第 8 个页签「状态估计」（`#est`，hash/sessionStorage 记忆、键盘切换、直接打开 `#est` 时 init 主动加载）。三步卡片：
>
> - **1 · 选择仿真工况**：7 个工况下拉（正常/DO 卡死/NH4 漂移/COD 掉线/SS 越界/COD 偏置/复合故障），中文说明；运行名称、时长（默认 1440，min 300）、采样（默认 15，整数）；「运行 EKF 状态估计」需 operator。
> - **2 · 最近运行与估计结果**：运行列表（可信/已降级胶囊、故障数、DQ 分）+ 详情：6 个概览（数据质量、置信度、仿真自动执行、隐藏状态最大误差、传感器故障、后验不确定度）；安全/降级策略横幅（保持当前控制、推荐基线、诊断请求中文化、标定实验请求 requested）；10 张软测量与隐藏状态卡（值 ± 95% CI + 相对标准差 + “软测量·非实测”/“隐藏状态·软测量”，故障仪表对应卡高亮）；变量可选（NH4-N/DO/COD/SS/NO3-N/BOD5）的 SVG 曲线（仅画未判故障的在线读数）；6 行传感器健康（最新值/状态/是否排除/残差/z）；中文故障定位卡；隐藏状态仿真验收卡（阈值/真值/估计/误差/CI 覆盖）；折叠完整 JSON。
> - **3 · 坏数据下 AI 闭环验收**：一键跑 3 周期复合故障闭环并轮询，结果卡显示“验收通过/周期 3/3/已执行动作 0/估计保护 3/控制变更 0/越界执行 0/故障通道 cod、do、nh4_n”；按钮跳转 AI 页签回放。
> - **AI 闭环页签**：新增「传感器故障注入（EKF 守护）」下拉（无/DO 卡死/NH4 漂移/COD 掉线/复合故障）；`startAiCycle` 随请求提交 `sensor_faults`；`estimate` 摘要显示真实方法、DQ、不确定度、故障；周期快照在坏数据时显示“动作：保持当前控制 / 状态估计已阻止 / 来源 estimation-safe-hold · 未执行”；概览增加“估计保护 N 次”。
> - **门控与响应式**：viewer 下 `#est-run`/`#est-verify-loop` 禁用并给 title；列表/详情只读可见。390×844 CDP 验证 `innerWidth=scrollWidth=bodyScrollWidth=390`、页面无横向溢出（`tabnav` 内部滚动）；桌面 1920 截图 9 张（见 `docs/V2-0.0.43.md` §6）。
> - 范围：状态估计页是 ASM1 单池 CSTR 基准（仿真、非现场实时；EKF-ASM1-CSTR 不是 ASM2d 整厂观测器）；演示故障时 `warmup_min=720`，正常对照用 1440。

> **0.0.34 审计增量（2026-12-01）**：UI 修复了 auth 开启后的真实可用性问题与“缺失值伪装 0”问题。
>
> - 创建实验、取消实验、CSV/报告下载都带 `Authorization: Bearer`；下载从 `<a href>` 改为 `fetch` + Blob，auth 开启后不再 401。
> - `Number(null)=0` 的误判已修：`finiteNumber` 区分 null/undefined/空串；缺失指标显示“—”，不参与评分/不判绿；三本账 residual 缺失显示“未提供”。
> - 切换查看不同实验时清空旧 `samples`，不会把上一个实验曲线挂到新实验。
> - health `ok=false` 显示“服务降级”，tooltip 优先显示 `queue.error`，否则 `watchdog.warning`。
> - succeeded 但 analysis 不可用时评分卡显示“分析不可用（结果或采样损坏）”，不显示“等待实验”。
> - AI 远端失败追加“本地证据降级”；Modbus 写显示后端 `applied_value`，量化差异提示“寄存器量化”。
> - 告警卡只展示前 4 条时显示“另有 N 条，见 Markdown 报告”。
> - 静态首屏版本占位从写死的 `v0.0.17` 改为 `v—`，health 返回后再显示真实版本；`num()` 对 null/undefined/空串使用 fallback，不再 `Number(null)=0`。
> - 已用浏览器实机复验：`v0.0.34`、服务正常、队列 0/32、实验指标、7 告警 + “另有 3 条”、三本账、鉴权下载按钮均正常；截图见 `docs/screenshots/v2-ui-audit-0.0.34.png`。
> - 已知限制：SSE `EventSource` 无法带 Authorization；读 GET 仍公开；UI 仍无 studies 面板（0.0.35 已补批量研究面板）。详见 `docs/V2-0.0.34.md` 未决风险。

> **0.0.35 深挖增量（2026-12-01）**：右侧新增“批量研究”面板，列出最近 5 个研究；点击可看聚合进度、子实验数、best、variant 的 n/score/COD，并下载研究报告。补充 `partial`/`empty` 状态样式和 `spec_error` tooltip。0.0.34 留下的“UI 仍无 studies 面板”已补上；创建研究仍走 API/MCP。另修掉一次重复 `pollHealth` 声明导致的整页脚本语法失败（首屏停在“连接中”），并加入 `node --check` 作为 UI 语法门。实机截图见 `docs/screenshots/v2-ui-audit-0.0.35.png`。
>

> **0.0.36 UI 重构（2026-12-25）**：用户反馈“界面太复杂，不是给人用的”，把一屏三列的驾驶舱拆成 5 个任务页签：**运行实验 / 实验结果 / 工艺编排 / 批量研究 / 工业网关**，一次只做一件事；功能一个没删，API 契约不变。
>
> - 正文 16px、卡片标题 20–22px、页面标题 34px、输入框 48px、主按钮 54px；版心 1240px 居中；配色仍为纸面 / 墨绿，`--muted` 调深提高对比度。
> - 「运行实验」= 三步卡片（选预设 → 实验设置 → 启动）+ 折叠的「更多设置」「高级 JSON」；启动后自动跳「实验结果」并加载该实验。
> - 「实验结果」自带右侧「最近实验」队列，空态进入时自动加载最近一条；「工艺编排」改为全宽流程链 + 下方检查器 + 工况注入 / 我的拓扑两卡；「批量研究」左列表右详情并带空态引导；「工业网关」两卡（连接与遥测 / 写入设定点）。
> - 页签用 `sessionStorage` + `location.hash` 记忆，支持 ←/→/Home/End 键盘切换，文档标题随页签变化；修掉 ASM1 训练网络“深底深字”bug；新增内联 SVG favicon 消除 `/favicon.ico` 404（浏览器控制台零报错）。
> - 820px / 1080px 两档响应式；390px 实测五个页签无横向溢出。
> - 新增 Rust 测试 `web_console_tabs_and_ids_are_consistent`（静态 id 唯一、5 个页签与面板存在、`pollHealth` 只声明一次）；质量门 154 测试通过，release 0.0.36 浏览器实机验收。截图：`docs/screenshots/v2-ui-audit-0.0.36-run.png`、`v2-ui-audit-0.0.36-results.png`、`v2-ui-audit-0.0.36-topology.png`。详见 `docs/V2-0.0.36.md`。
>
> **0.0.37 鉴权 UI 增量（2026-12-25）**：服务端读接口统一要求 viewer 后，控制台配套改了三处。
>
> - **进度流不再用 EventSource**：`watch(id)` 改为 `fetch("/api/v1/experiments/{id}/events", {headers: authHeaders(), signal})` + `ReadableStream` 逐帧解析（`handleStreamEvent`），断流/切实验走 `AbortController.abort()`；`index.html` 中已无 `new EventSource(`。
> - **鉴权横幅**：`</header>` 下方新增 `#auth-banner`（默认隐藏）。`checkAuth()` 读 `/api/auth-required`，开了鉴权且本会话没有 token 时显示“服务已启用访问令牌（Bearer Token）… 填写 Token”；任何 `api()` 调用返回 401 也会立即弹出。点「填写 Token」或顶栏 Token → `promptToken()` 用原生 prompt 写入/清除 `sessionStorage["aquapilot-token"]`，toast 后自动重载。token 只在当前标签页会话里。
> - **非 admin 令牌不再刷 403**：`loadIndustrial()` 只在「工业网关」页签激活时加载/轮询；`GET /api/v1/industrial/audit` 首次 403 后记 `auditForbidden`，以后不再请求，审计行显示“审计不可见：当前令牌不是 admin 角色，审计链仅 admin 可见”。
> - 回归：`web_console_tabs_and_ids_are_consistent` 增加 `auth-banner` / `auth-banner-btn` / `handleStreamEvent(` / `checkAuth(` / `promptToken(` / `authHeaders()` 断言与“禁止 `new EventSource(`”断言；`node --check` 通过。实机（auth 开启，operator 令牌）验过：匿名横幅可见 → prompt 填令牌 → 自动重载横幅消失 → 运行中实验进度 42.0%→…→100% 由 fetch 流驱动 → 控制台零报错。截图：`docs/screenshots/v2-ui-audit-0.0.37-auth-banner.png`、`v2-ui-audit-0.0.37-results-running.png`、`v2-ui-audit-0.0.37-industrial-operator.png`。详见 `docs/V2-0.0.37.md`。
>

> **0.0.38 角色收口 + 断线自愈 + 研究可创建（2026-12-25）**：
>
> - **界面知道自己的角色**：`checkAuth()`（`init` 里 `await`）带 Bearer 调 `/api/auth-required`，记下 `state.authRequired / state.role`；顶栏按钮直接显示 `Token · viewer/operator/admin`。`hasRole()/applyRoleGates()` 把需要 operator 的操作直接禁用并写明原因：viewer 看到「启动实验」禁用 + `需 OPERATOR`、「取消实验」「写入设定点」「创建批量研究」同样禁用——不再点下去才吃 403。未开鉴权时一律按 admin 放行。
> - **不再白撞 403**：`loadIndustrial()` 用 `hasRole("admin")` 判断，viewer/operator 根本不发 `GET /api/v1/industrial/audit`（0.0.37 遗留的“非 admin 首次进工业网关 1 次 403”清零；11.5 s 轮询窗口 4xx = 0），审计行仍显示“审计不可见…”。`refreshQueue/refreshStudies/loadIndustrial` 的 401 显示“需要 Bearer Token”引导，网络断开显示“服务暂时连不上（可能正在重启或网络抖动；恢复后会自动刷新）”，不再把 `Failed to fetch` 直接丢给用户。
> - **SSE 断线自愈**：`watch(id)` 改为可重连 fetch 流：网络异常/读流提前结束/429/5xx 时按 1s→2s→4s…最多 15s 退避，在进度条旁 `#stream-note` 显示“进度流中断，N 秒后重连…”；重连前先拉一次实验详情，仍在运行才重开 `/events`，若断线期间已终态就直接展示结果并拉采样；401/404/410 与 `event: error` 停流不重试。实测杀掉 release 进程后页面冻结在 23.0% 并提示 4 秒后重连，同 DB 重启后自动恢复进度。
> - **批量研究可创建**：「批量研究」页签顶部新增全宽「新建研究」卡片：研究名称、每变体重复 1/2/3 次、变体行（变体名 + 好氧 DO / 内回流比 / RAS 比 / WAS 比 / PAC 投加，留空沿用基准，可增删行，预填 do-1.5/2.5/3.5 三行）。基准沿用「运行实验」当前预设与参数并实时写明；提交走 `POST /api/v1/studies`（带 Idempotency-Key），成功后自动选中新研究；`refreshStudies()` 每 12 s 静默刷新当前选中的研究详情（`loadStudy(id, quiet)`）。实测 2 变体 1 天实验 12 s 内刷新为 `succeeded 100%` 并显示各变体分数/COD。
> - 回归：新增 `auth_required_reports_role_of_presented_token`；`web_console_tabs_and_ids_are_consistent` 增加 `stream-note` / `study-*` / `hasRole(` / `applyRoleGates(` / `createStudy(` 等断言；`node --check` 通过；157 测试通过。截图：`docs/screenshots/v2-ui-audit-0.0.38-viewer-gates.png`、`v2-ui-audit-0.0.38-study-created.png`、`v2-ui-audit-0.0.38-sse-reconnect.png`。详见 `docs/V2-0.0.38.md`。
>
> **0.0.39 角色实时收口 + 研究目标/草稿 + 审计先记意图（2026-12-25）**：
>
> - **角色实时探测**：`refreshRole()` 取代原来只在启动时跑一次的探测；启动、窗口 `focus`、`visibilitychange` 回前台与每 60 秒都会重读 `/api/auth-required`（`roleProbeBusy` 防重入，网络失败保留上次已知角色）。角色变化时 toast 告知并重置 `state.industrial.auditForbidden`，正停在「工业网关」时立刻重拉（admin 升权后审计行无需刷新即可见，降权后回到“审计不可见”）。`noteUnauthorized()` 收到 401 后立刻把角色置空、禁用启动/取消/写入/创建研究按钮并显示横幅；`downloadWithAuth()` 与取消实验的 `fetch` 也在 401 时调用它。横幅文案改为“还没有填写**有效** Token”。
> - **批量研究表单补齐**：新增「优化目标」区（`#study-objectives`，最多 4 条；8 个指标取自 `metric_path`：出水 COD/SS/NH₄-N/TN/TP、最大平衡残差、综合评分、达标判定；方向默认按指标推荐，切换指标自动带出推荐方向，仍可手改；未知/重复/超限在提交前拦截，空=请求体不带 `objectives`）；`+ 加一个优化目标` 追加、× 删除，无目标时显示“还没有优化目标。”。标签页草稿写入 `sessionStorage["aquapilot-study-draft-v1"]`（名称/重复次数/变体名+已填参数/目标），`renderStudyBase()` 优先恢复草稿并显示“已恢复上次草稿（本标签页）”；创建成功后清空草稿并 `resetStudyForm()` 回到默认三行与默认名。详情 `loadStudy()` 有目标时显示目标行、按 `ranking` 编号 `#1 …` 展示各目标均值、显示“最优”与“Pareto 前沿”；无目标保持 0.0.38 的 `变体 · n · 分 · COD` 写法。≤820 px 目标行折两列（指标独占一行）。
> - **工业写审计行**：`#audit-line` 对 `industrial.write` 以外的 action（`industrial.write.intent` / `industrial.write.failed`）显式显示 action 名；写成功 toast 的 `审计 #N` 现在从 2 起（1 = intent）。
> - **`hashchange` 切页签**：`window.addEventListener("hashchange", …)` 让直接改地址栏 `#studies` / `#industrial` 等真正切换面板、标题与懒加载。
> - 回归：`web_console_tabs_and_ids_are_consistent` 增加 `study-objectives` / `study-add-objective` / `study-objective-empty` / `study-draft-state` / `refreshRole(` / `addObjectiveRow(` / `saveStudyDraft(` / `resetStudyForm(` 与 `focus` / `visibilitychange` / 60 s 探测 / `hashchange` 等断言；`cargo test --workspace` 158 passed；release 0.0.39 实机验过：草稿跨刷新恢复、带目标研究 10 s 内 succeeded 并显示排名/Pareto、401 即时锁定按钮、focus 重探 viewer→admin、两阶段审计（toast 审计 #2、audit 链 intent→write）、390 px CDP 仿真无横向溢出。截图：`docs/screenshots/v2-ui-audit-0.0.39-study-objectives.png`、`v2-ui-audit-0.0.39-study-result.png`、`v2-ui-audit-0.0.39-role-revoked.png`、`v2-ui-audit-0.0.39-mobile-objectives.png`。详见 `docs/V2-0.0.39.md`。
>
> **0.0.40 批量研究自选基准/取消研究/状态中文化（2026-12-25）**：
>
> - **新建研究四列**：`研究名称` / `基准预设`（`#study-base-preset`）/ `研究时长（天）`（`#study-duration-days`）/ `每个变体重复`；宽屏 4 列、≤1080 px 2 列、≤820 px 单列。基准首项为“沿用「运行实验」当前配置（…）”，其余为全部内嵌预设；选预设会用该模型的默认步长/采样/时长/泥线参数组装 `base`，并自动带出时长（天）。提示行写明“在这里换基准或时长不会改动「运行实验」里的配置。”，实测切换 ADM1 后运行页仍保持 ASM2d 整厂与 PAC 三级过滤。时长校验 `>0 且 ≤365 天`，换算 `durationMin = max(1, round(days × 1440))`。
> - **草稿**：`aquapilot-study-draft-v1` 新增 `basePresetId`/`durationDays`，旧草稿缺省回退“沿用运行实验 + 当前时长”；刷新后基准/时长/变体/目标一并恢复；`switchTab` 首次渲染加 `if (name === "studies" && state.booted)` 门槛，避免 presets 未加载时覆盖草稿里的预设选择。
> - **取消研究**：`loadStudy()` 对 `queued/running/cancelling` 研究显示红色 `#study-cancel`（`data-study-cancel="{id}"`）；第一次点击变为 `再点一次确认取消` + `.btn.danger.armed` 并 toast 提示，5 秒未再点复位，第二次点击才调用 `POST /api/v1/studies/{id}/cancel`；成功 toast 汇报 `N 个立即取消、N 个运行中等待停下、N 个已经结束`。`applyRoleGates()` 对只读角色禁用该按钮并写 title `当前角色 X 只读，取消研究需要 operator`，角色实时变化后同步。
> - **状态中文化**：`STATUS_LABELS`/`statusLabel()` 把 `idle/queued/running/cancelling/succeeded/partial/failed/cancelled/empty` 显示为 `待运行/排队中/运行中/取消中/已完成/部分完成/失败/已取消/空`，用于实验结果状态、最近实验队列、研究列表与研究详情；DOM 仍保留 `data-status="{raw}"` 与 `title="原始状态：{raw}"`。
> - 回归：`web_console_tabs_and_ids_are_consistent` 增加 `study-base-preset`/`study-duration-days`、`statusLabel(`/`studyDefaultsForModel(`/`studyBaseRuntime(`/`armStudyCancel(`/`cancelStudy(` 及 0.0.40 行为断言；新增 `study_cancel_requires_operator_and_cancels_children`；`cargo test --workspace` 159 passed；release 0.0.40 实机验过：基准切换不改运行实验、草稿恢复、自选基准建研究、运行中/排队中两步确认取消、viewer 禁用取消、四处中文状态、390 px CDP 单列无横向溢出。截图：`docs/screenshots/v2-ui-audit-0.0.40-study-base-form.png`、`v2-ui-audit-0.0.40-study-queued-cancel.png`、`v2-ui-audit-0.0.40-cancel-armed.png`、`v2-ui-audit-0.0.40-study-cancelled.png`、`v2-ui-audit-0.0.40-viewer-cancel-gated.png`、`v2-ui-audit-0.0.40-experiment-status-zh.png`、`v2-ui-audit-0.0.40-mobile-study-base.png`。详见 `docs/V2-0.0.40.md`。
>
> **0.0.41 AI 闭环页签 + 内联 Token 对话框（2026-12-25）**：
>
> - 新增第六个页签「AI 闭环」（`#ai`）：发起卡片（周期数 24 / 每周期 60 分 / 预热 1440 分 / 曝气负荷上限 36000 / 模式 auto·advise·explain / 名称），左侧最近闭环，右侧「决策链回放」。详情含状态/模式/本地或远端与 `已降级 · 本地策略` 徽标、六格统计（周期、已执行动作、控制变更、护栏拦截与回退、越界执行、降级回退）、目标行、上一/下一周期与下拉/最新周期导航、当前周期快照、8 张阶段卡片（观察/估计/预测/规划/护栏校验/执行/审计/复盘，含 reason、摘要与“查看证据 JSON”折叠）。运行中每 2.2 s 轮询详情并跟随最新周期，结束后自动刷新列表；默认名称会随周期数自动同步。viewer 只读时启动按钮禁用并写明需要 operator。≤1080 px 两栏折上下，≤820 px 单列、统计两列；390×844 实测无横向溢出。
> - **Token 输入改内联 `<dialog id="auth-dialog">`**：替换 0.0.37 的 `window.prompt`，含密码框、取消/清除 Token/保存并重新加载；令牌仍只写 `sessionStorage["aquapilot-token"]`。顶栏 Token 与横幅「填写 Token」都打开该对话框。
> - 回归：`web_console_tabs_and_ids_are_consistent` 增加 `ai` 页签与面板、`ai-*` ids、AI 对话框 ids、`loadAiCycles/loadAiDetail/startAiCycle/renderAiDetail/aiStepSummary/openTokenDialog/applyTokenFromDialog` 等断言与 `!contains("window.prompt(")`；`cargo test --workspace` 167 passed；release 0.0.41 实机验过 24 周期闭环、8 阶段回放、上一周期切换、LLM 不可达降级标识、viewer 禁用、内联 Token 对话框、390 px 无溢出。截图：`docs/screenshots/v2-ui-audit-0.0.41-token-dialog.png`、`v2-ui-audit-0.0.41-ai-24cycles.png`、`v2-ui-audit-0.0.41-ai-replay-steps.png`、`v2-ui-audit-0.0.41-ai-replay-audit.png`、`v2-ui-audit-0.0.41-ai-degraded.png`、`v2-ui-audit-0.0.41-viewer-gated.png`、`v2-ui-audit-0.0.41-mobile-ai-detail.png`。详见 `docs/V2-0.0.41.md`。

> **0.0.42 第七页签「基准标定」+ 导入体检 + AI 自动标定（2026-12-25）**：
>
> - **基准与自动标定**（`#bench`，`data-tab="bench"`，TAB_NAMES/TAB_TITLES/switchTab 同步，hash/sessionStorage 记忆、懒加载）：页面标题「基准与自动标定」，三步纵向卡片，手机单列。
> - **1 严格基准对照**：三份折叠报告（`bsm1-calibrated` 默认展开；`bsm1-official`/`bsm2-waterline` 默认折叠避免刷屏）；标题显示状态胶囊、对齐徽标、参数集/范围完整性标签；展开有点评 notes、作用域、`missing_modules` 琥珀提示（BSM2 列 9 项）与逐项指标行（实测/参考/误差/门限/判定）；BSM2 基线行含 COD/BOD5/NH4/N03/TN/TSS/DO 与 AE 7520 / PE 432.213 / 合计 7952.213 kWh/d。
> - **2 导入数据并体检**：名称、CSV 文本框、「填入合成样例」（只读 GET，703 字节）「导入并体检」；说明明确合成样例非真实水厂；数据集列表显示「可用/暂不可用 · QC 分 · 行数」与原始行/有效/跳过/重复计数；详情含质量分/可用徽标、issue chips（重复时间/采样缺口/越界/连续卡值等）、每指标均值/范围/缺失/有效、列映射与单位统一、可折叠规范化 CSV 预览，导入后自动选中。问题示例：重复时间×1、采样缺口×1、越界×1、连续卡值×1。
> - **3 AI 自动标定**：护栏横幅写明「标定结果仅用于仿真候选，不会自动改生产参数，需人工审批与回归门」；数据集下拉（标出不可用项）、阈值（默认 15%）、任务名、默认参数标签；「AI 检查偏差并自动触发」「直接排队标定」；任务列表中文状态+数据集名；详情显示仅仿真候选/不会自动应用/需人工审批三个徽标、目标函数与残差归一 RMSE/残差条数、FIM 秩与条件数、可辨识统计、参数行（初值→标定值、Δ、±后验、相对标准差%、贴边/较弱/可辨识徽标）、强相关参数对、AI 建议、`auto_applied=false · requires_approval=true · production_parameters_changed=false`、前 8 条残差与完整 JSON 折叠；queued/running 显示「取消标定」，前端 1.8 s 轮询详情、12 s 静默刷新列表，终态停止快速轮询。
> - **角色门控**：`applyRoleGates` 对 viewer 禁用 `#ds-import/#cal-create/#cal-auto/[data-cal-cancel]` 并写 title「当前角色 viewer 只读，此操作需要 operator」；`#ds-sample` 作为只读样例拉取保持可用；已有数据与标定结果仍只读可见。
> - **样式与响应式**：新增 `.bench-list/.bench-card/.bench-row/.bench-pill/.dataset-detail/.issue-chip/.cal-param/.cal-result/.cal-banner` 等；≤1080 px 折行、≤820 px 单列；390×844 CDP 实测 `scrollWidth == innerWidth`、面板无横向溢出元素，桌面 1920 scrollWidth 1905。
> - **回归**：`web_console_tabs_and_ids_are_consistent` 增加 `bench` 页签与面板、`data-cal-job=`、`data-cal-cancel=`、非生产护栏文案、懒加载与初始化断言；`cargo test --workspace` 179 passed；`node --check` 通过（内联 script 3,925 行 / 212,126 bytes，`new EventSource(` 0 处）。release 0.0.42 实机验过：BSM1 Table 6 行、BSM2 9 项缺失模块、合成样例导入（13 行 / 88.7 分）、脏样例页面内自动触发（drift 117.91%，0/4 可辨识如实展示）、12 行恢复任务（2/2 可辨识，mu_h 5.0000 / mu_a 0.7000）、viewer 禁用、390×844 无溢出。截图：`docs/screenshots/v2-ui-audit-0.0.42-bench-top.png`、`v2-ui-audit-0.0.42-bsm2-partial.png`、`v2-ui-audit-0.0.42-dataset-qc.png`、`v2-ui-audit-0.0.42-calibration-recovery.png`、`v2-ui-audit-0.0.42-calibration-auto-trigger.png`、`v2-ui-audit-0.0.42-viewer-gated.png`、`v2-ui-audit-0.0.42-mobile-bench.png`、`v2-ui-audit-0.0.42-mobile-calibration.png`。详见 `docs/V2-0.0.42.md`。

> **0.0.42 补充：公开真实数据入口与移动端溢出修复（2026-12-25）**：
>
> - 第 2 步新增按钮「载入真实公开数据（UCI）」（`#ds-public`，只读 `GET /api/v1/datasets/public`），一键填入 **UCI Water Treatment Plant**（CC BY 4.0，DOI 10.24432/C5FS4C）30 天连续日均切片（30 行，1,014 字符/1,014 字节），说明文字区分真实公开数据与合成样例；导入后 QC 100.0、issues 0，指标显示 BOD5 15.40 / COD 83.87 / SS 18.53 / pH 7.78 / 流量 1667.18 **m3/h**（修正 QC 单位曾显示源列 `m3/d` 的问题）。
> - 真实数据在页面内点「AI 检查偏差并自动触发」→ 轮询到已完成：drift 337.63%，目标 15704.7600→15695.3260，FIM 3/4 cond 3,851,583,909.2，0/4 可辨识、4 参数全部贴边，非生产三标志如实显示。
> - 移动端修复：`.queue-item .q-time` 增加 `min-width:0; max-width:42%; overflow:hidden; text-overflow:ellipsis`，390×844 CDP 实测 `innerWidth=390`、`scrollWidth=390`、无右边界超视口元素（修复前面板队列里长数据集名/ID 撑出 20 px 的问题）；桌面 1920 无溢出。
> - 回归复跑：`web_console_tabs_and_ids_are_consistent` 增补 `/api/v1/datasets/public`、`id="ds-public"`、UCI 文案断言；`cargo test --workspace` **181 passed**；`node --check` 通过（内联 script 3,941 行 / 212,751 bytes，`new EventSource(` 0 处）。新增截图：`v2-ui-audit-0.0.42-public-uci.png`、`v2-ui-audit-0.0.42-public-calibration.png`、`v2-ui-audit-0.0.42-mobile-public-uci.png`。详见 `docs/V2-0.0.42.md` §4.1、§9。

> **下面第 1–6 节的正文写于 0.0.19，讲的是各项能力“是什么、怎么改”；其中“左侧 / 右侧 / 下方”的位置描述已过时——这些控件现在分别位于「工艺编排」「运行实验」「实验结果」等页签内。**

> 版本 0.0.19。服务启动后直接打开 `http://127.0.0.1:5173/`。这是 V2-3 之后补上的可交互前端，不是只读仪表盘：A2O 工况可以在画布上改，ASM1 可以增删节点和连接，提交后进入同一条持久实验队列。

*（历史截图已本地归档：V2 工艺编排台，v2-ui-editor.png，未随仓库跟踪）*

*（历史截图已本地归档：PAC 参数面板，v2-ui-pac.png，未随仓库跟踪）*

*（历史截图已本地归档：30 d 出水评分卡与日/周汇总入口，v2-ui-scorecard.png，未随仓库跟踪）*

*（历史截图已本地归档：7 d 未闭合三本账告警，v2-ui-alarm.png，未随仓库跟踪）*

*（历史截图已本地归档：ASM1 只评四项，不伪造 TP，v2-ui-asm1-alarm.png，未随仓库跟踪）*

*（历史截图已本地归档：ASM1 自由拓扑：删掉厌氧池、补一条进水流后仍可编译和运行，v2-ui-topology.png，未随仓库跟踪）*

*（历史截图已本地归档：自由拓扑工况：高流量 ×1.5 后进水/连接全部 1500 m³/h，服务端已编译，1 d 实验 succeeded，v2-ui-topology-scenarios.png，未随仓库跟踪）*

## 1. 之前为什么没有前端

V2-3 的交付顺序是后端优先：先把实验请求、持久队列、worker、SSE、CSV/Markdown 和取消/恢复做成可测试的服务，再补界面。V2-3 的服务 router 当时只有 API，没有 `/` 路由；用户只能自己拼完整 `config` JSON。这是事实，不是“已经做了但没展示”。

现在 `aquapilot-service` 在同一进程内托管单文件页面，页面与 API 同源，不需要 Node 构建链，也没有额外前端进程。可视化层只负责生成和展示 `config`，最终仍由服务端做 422 校验。

## 2. 打开方式

```bash
cd rust-v2
cargo run -q -p aquapilot-cli -- serve \
  --bind 127.0.0.1:5173 \
  --db ./aquapilot.sqlite \
  --queue-capacity 32
```

浏览器打开 `http://127.0.0.1:5173/`。`GET /api/v1/presets` 返回内嵌的 6 个预设；页面首次加载会拉取预设并选中 `PAC + 三级过滤`。

## 3. 能改哪些工况

### 3.1 场景预设

| preset id | 模型 | 用途 |
| --- | --- | --- |
| `a2o-basic` | `asm2d` | A2O 基础，无 PAC、无三级过滤 |
| `a2o-pac-tertiary` | `asm2d` | PAC 20 mg/L + 三级过滤 |
| `a2o-loop` | `asm2d-adm1-loop` | A2O 与 ADM1 泥线回流闭环，泥线用默认配置 |
| `bsm1` | `asm1` | BSM1 基准 |
| `adm1` | `adm1` | ADM1 消化器教程参数 |
| `sludge-line` | `sludge-line` | 浓缩 + 消化 + 脱水 + 沼气 + 滤液 |

### 3.2 画布上的直接编辑

只对 `asm2d` 和 `asm2d-adm1-loop` 展开 A2O 工艺链；`asm1`、`adm1`、`sludge-line` 用高级 JSON。

- **反应器**：点选池体，在下方改名称、池型（厌氧/缺氧/好氧）、池容、温度、KLa、DO 设定；支持拖拽改串联顺序、新增、复制、删除、前移/后移。
- **二沉池**：面积、深度、层数、进料层、RAS 回流到哪个反应器、RAS/WAS 流量。
- **内回流**：点击画布下方回流胶囊，改起点、终点和流量；`+ 内回流` 可新增一条，删除后不会留下悬空端点。拖拽或前移/后移池体会同步重映射回流端点、RAS 回流点和 PAC 投加点。
- **PAC**：点画布下方 `PAC` 胶囊进入面板，改投加点（只能选好氧池）、产品剂量、Al₂O₃ 品位、MeOH/Al。
- **三级过滤**：点 `三级过滤` 胶囊进入面板，改 TSS 去除率、PO₄ 去除率；旁路就是把两个去除率设为 0。
- **进水**：流量、NH₄-N、PO₄-P、易降解 COD、发酵产物、惰性 COD、慢速 COD、惰性颗粒、异养菌 XH。
- **运行参数**：模型、模拟时长、步长、采样间隔、泥线天数、实验名称。

### 3.3 一键工况注入

画布上方/左侧的 scenario chips 会直接改当前 `plant`：

- 高流量冲击：进水 1500 m³/h；
- 低 DO 胁迫：好氧池 KLa 120、DO 1.0；
- 冬季 12 °C：所有反应器温度 12 °C；
- PAC 停加：PAC 剂量 0；
- 过滤旁路：三级过滤两个去除率 0；
- 厌氧扩容：首池池容 6000 m³；
- 回到预设：重新载入当前 preset。

注入后画布、校验和提交的 `config` 同步变化；不是只改前端标签。

### 3.4 高级 JSON

`高级 JSON` 打开当前完整 `config`：

- 可视化模型接受 `{ "plant": {...} }` 或直接 `{ "reactors": [...] }`；
- ADM1/泥线的完整参数在 JSON 中编辑；ASM1 画布只暴露常用字段，沉降参数、初始场和完整组分仍在 JSON 中；
- 支持导出 `{model, config}`、导入同结构文件；
- 服务端仍按 `ExperimentRequest` 做 422 校验，前端不替服务端放行。

### 3.5 ASM1 自由拓扑画布

左侧 `ASM1 三池自由拓扑` 或 `ASM1 单池` 预设会切到自由拓扑模式，A2O 工况 chips 替换为自由拓扑工况：

- `高流量 ×1.5`：进水与所有连接流量同乘 1.5，节点流平衡不变；
- `低 DO 胁迫`：所有好氧池 KLa=120、DO 设定=1.0；
- `冬季 12°C`：进水与反应器初始温度改 12°C；
- `回到预设`：重新载入当前 preset。

- 画布按前向边自动分层排布；工具栏 `+ 好氧池 / + 缺氧池 / + 厌氧池 / + 二沉池 / + 出水` 增节点；
- 选中节点后在下方编辑名称、池型、池容、初始 COD/MLSS/DO、KLa、DO 设定；进水节点可编辑流量与 COD/NH₄-N/NO₃-N/TP/SS/碱度/DO/温度；二沉池可编辑面积、深度、层数、进料层；
- 删除节点会同时删除它的所有连接；进水和出水边界不可删；
- “新增连接”表单可指定起点、终点、显式流量和边类型（普通过程边/内回流/RAS/WAS）；回流边画成琥珀色虚线，并作为 back-edge 不参与前向拓扑排序；
- 每次修改先本地检查（唯一进/出水、正流量、非回流边不成环等），再异步调用 `POST /api/v1/topologies/validate`；底部状态栏显示“服务端已编译”或具体编译错误。工况注入同样先本地检查再走服务端编译，不绕过拓扑校验；
- 提交仍走同一个 `POST /api/v1/experiments`，服务端会再编译一次；前端不替服务端放行。

浏览器实测：三池预设中删除厌氧池，补一条 `in → anx 1000 m³/h`，得到 4 节点 / 3 连接 / 2 反应器，服务端编译成功；1 d 实验 `succeeded`，评分卡严格按 ASM1 四项打分（D、1/4），并给出 COD/SS/TN 三条超标告警。因为没有二沉池，SS 穿透被如实显示，而不是被评分卡掩盖。

### 3.6 本机拓扑库

自由拓扑画布上方有“我的拓扑”：输入名字点保存，当前拓扑会先走本地检查和服务端编译，再写入浏览器 `localStorage`；列表可载入、删除，最多 12 个。它只存在本机浏览器，不冒充服务端持久化；换浏览器或清缓存会丢失。

*（历史截图已本地归档：本机拓扑库：保存 BSM1 副本后刷新仍可载入，9 节点/10 连接服务端已编译，v2-ui-topology-library.png，未随仓库跟踪）*

### 3.7 拓扑撤销/重做

ASM1 画布的工具栏有 `↶ 撤销` / `↷ 重做`。增删节点、增删连接、工况注入、池型/边类型修改会压入历史栈（最多 50 步）；撤销会恢复节点、连接与选中状态，并重新走服务端编译。切换预设、载入本机拓扑或应用高级 JSON 会清空历史。支持 `Ctrl+Z`、`Ctrl+Shift+Z` / `Ctrl+Y`，输入框内不拦截。

*（历史截图已本地归档：拓扑撤销/重做：6 节点/5 连接，撤销与重做按钮可用，v2-ui-topology-history.png，未随仓库跟踪）*

### 3.8 告警解释

告警列表不再只显示代码和一句话：点开每条告警，可以看到证据、可能原因和建议动作。解释来自同一份 `analysis.alarms`，不另做一套前端规则；后端不可用时不会伪造解释。

*（历史截图已本地归档：告警解释：ASM1 三池 1 d 实验，D 1/4，三条出水告警，展开 SS 告警的证据/原因/建议，v2-ui-alarm-explain.png，未随仓库跟踪）*

实测数据落在 `docs/alarm-explain-check.json`：同一实验的 `analysis.alarms[]` 带三段解释，`report.md` 含 `### Alarm explanations`。

默认 PAC + 三级过滤 7 d 的 `MASS_BALANCE_OPEN` 也在界面验证：评分 A、6/6，但最大账本残差 6.55%，展开后给出证据、四条可能原因和四条建议动作，不把“出水达标”和“质量平衡闭合”混成一件事。

*（历史截图已本地归档：质量平衡告警解释：7 d、A 6/6、MASS_BALANCE_OPEN 6.55%，展开证据/原因/建议，v2-ui-mass-balance-explain.png，未随仓库跟踪）*


### 3.9 自定义工况

自由拓扑模式在固定 chips 下方增加“自定义工况”，四个字段都可以留空：

- 流量倍率 ×：把进水与所有连接流量同乘一个 0.2–5 的系数，节点流平衡不变；
- 好氧 DO / KLa：只改所有好氧池的 DO 设定和 KLa，不改缺氧/厌氧池；
- 进水/池温：同时改进水边界与反应器初始温度；
- 应用前做范围校验，至少填一项；应用会压入撤销栈，连续应用在当前画布上叠加，可用撤销恢复；没有好氧池时拒绝 DO/KLa。

*（历史截图已本地归档：自定义工况：流量 ×1.5、DO 3.0、KLa 120、温度 12°C，1 d 实验 succeeded，D 1/4，v2-ui-custom-scenario.png，未随仓库跟踪）*

实测：三池 5 节点/4 连接，应用后进水/四条连接均为 1500 m³/h、好氧池 KLa=120、DO 设定=3、进水温度=12°C；1 d 实验 `succeeded`，D 1/4，三条出水告警。机器可读证据在 `docs/custom-scenario-check.json`。

0.0.17 增加两张运维卡片：右侧“工业网关”显示 OPC UA/Modbus/MQTT 三个模拟适配器、可写设定点下拉与写入原因，写入后显示审计序号和哈希前 16 位；评分卡下增加“AI 解读”，调用本地 evidence provider 并把评分、告警、可能原因与建议显示在卡片内。两张卡片都不改变工艺画布，截图 `docs/screenshots/v2-ui-industrial-audit.png`、`docs/screenshots/v2-ui-ai-explain.png`。

0.0.16 把 ASM2d 多系列接进同一张编排台：模型下拉新增 `ASM2d 多系列 2×500`，载入 `a2o-2train` 后画布上方出现系列 A/B 标签，每个标签显示本系列进水与池数；点击切换系列，下方监看器只编辑当前系列的池体、回流与二沉池。系列各自有独立进水、内回流、RAS/WAS 和二沉池，运行结果由服务端按总流量加权汇总。自定义工况会一次作用到所有系列：流量倍率乘全部系列的进水/内回流/RAS/WAS，DO/KLa 改全部好氧池，温度改全部反应器；撤销/重做用同一历史栈恢复整份多系列配置。`validate` 会逐系列检查重复 id、回流端点、RAS/PAC 投加点与进水流量，再汇总系列数、池数与总进水。证据：`docs/visual-multi-train-check.json`，截图 `docs/screenshots/v2-ui-asm2d-multi-train.png`。

0.0.15 把同一个自定义面板接到 ASM2d / A2O 可视化工艺链。流量倍率不只乘进水，还乘所有内回流、RAS 与 WAS，保持整厂流量比例；DO/KLa 只改好氧反应器；温度改所有反应器。应用后可用面板里的 `↶`/`↷` 或 `Ctrl+Z` 撤销/重做。

*（历史截图已本地归档：ASM2d 自定义工况：流量 ×1.5、DO 3.0、KLa 120、温度 12°C，进水 1500、内回流 3000、RAS 1500、WAS 30，1 d A 6/6，v2-ui-asm2d-custom-scenario.png，未随仓库跟踪）*

实测：默认 PAC + 三级过滤 5 池/1 内回流/1 二沉池，应用后进水 1500、内回流 3000、RAS 1500、WAS 30 m³/h，5 个反应器均 12°C，三个好氧池 KLa=120、DO 设定=3；1 d 实验 `succeeded`，A 6/6，`MASS_BALANCE_OPEN` 30.83% 作为短时账本告警保留，不改写成 30 d 闭环。机器可读证据在 `docs/visual-custom-scenario-check.json`。

## 4. 运行与观测

点“启动实验”后，页面用 `POST /api/v1/experiments` 提交（带 `Idempotency-Key`），随后打开 `GET /api/v1/experiments/{id}/events` 的 SSE：

- 状态 `queued → running → succeeded | failed | cancelled`，running 取消后显示 `cancelling`；
- 成功后展示 COD、NH₄-N、TN、TP、SS、PO₄-P，出水评分卡（A/B/C/D）、告警、三本账残差、CSV 趋势，以及 `samples.csv`、`daily.csv`、`weekly.csv` 和 Markdown 报告入口；
- 评分卡只对出水限值打分；短时三本账未闭合会单独给出 `MASS_BALANCE_OPEN` 告警，不会把 A 伪装成整厂闭环；
- 三本账面板会区分短时实验与 30 d 闭环：短时残差来自初始场/库存变化，不当作失败；
- 队列卡片可回读最近 12 个实验；
- 失败/422 以 toast 展示服务端 `problem+json` 的 `code`、`detail`、`errors`，不伪造成功。

## 5. 边界

- A2O（ASM2d / loop）画布仍是**线性反应器链 + 显式内回流/二沉池回流**，不是任意管道 P&ID；任意分支管网目前只对 ASM1 开放。
- ASM1 画布支持增删节点和连接，但布局是自动分层，不是可拖拽的自由坐标画布；节点 id 由预设/新增自动生成，不能直接改 id。
- ADM1、泥线仍只走高级 JSON，不画节点。
- PAC 仍是三价金属当量模型；三级过滤仍是理想化 TSS 捕集 + 经验 PO₄ 抛光，不含反冲洗、滤料级配和穿透。
- 前端没有鉴权；生产部署需要在外层加反向代理、TLS 和访问控制，V2-3 本身也没有 Bearer/RBAC。
- 页面是单文件、内联 CSS/JS，便于单二进制交付；代价是前端代码不适合做大型组件化扩展。V2-4 若要做完整编排器，应拆出独立前端工程。

## 6. 验收

- 页面由服务真实托管：`GET /` 返回 `text/html`，`GET /api/v1/presets` 返回 8 个 preset；
- 浏览器实测：默认 PAC + 三级过滤 30 天成功，出水 COD 32.46、NH₄-N 0.75、TN 9.24、TP 0.150、SS 1.15、PO₄-P 0.05 mg/L；三本账 COD/N/P 2.13% / 1.09% / 1.49%；评分卡 A、6/6 达标、0 告警；`daily.csv` 30 行、`weekly.csv` 5 行；
- 同页切换 BSM1 预设，9 节点 / 10 连接（含 RAS 与内回流）在自由拓扑画布中编译成功；1 天实验成功；
- 场景注入与新增反应器已在浏览器中验证，校验从 `5 池 · 1 内回流 · 1 二沉池` 变为 `6 池 · 1 内回流 · 1 二沉池`；
- PAC 面板改为数字索引（投加点 2）、剂量 25 mg/L；二沉池 RAS 回流点改为好氧池 3（索引 4）；1 天实验提交成功，未出现 422，说明 select→number 的绑定已生效；
- `+ 内回流` 新增 4→1 回流、删除恢复；厌氧池后移后校验仍为 `5 池 · 1 内回流 · 1 二沉池`，回流端点随池序重映射；
- 7 d 实验评分卡 A、6/6 达标，但 `MASS_BALANCE_OPEN` 残差 6.55%；`daily` 7 行、`weekly` 1 行，证明边界样本不会被拆成第 8 天/第 2 周。
- BSM1/ASM1 1 d 实测：只显示 COD/NH4-N/TN/SS 四项，评分 D、2/4 达标，`EFFLUENT_SS_HIGH` 与 `EFFLUENT_TN_HIGH` 两个告警；页面不显示 TP/PO4 假通过。
- 代表性端到端矩阵见 `docs/coverage-matrix.json`：11/11 通过，覆盖 5 个模型 + 5 个工况，95.938 s；loop 30 天单例 74.65 s，最大三本账残差 2.85%。
- 五条角色旅程见 `docs/journeys-v2.json`：5/5 通过（3.513 s），覆盖暴雨、风机故障、三级过滤开/关、7 d 周报、脏数据；仍明确 `completed_24h=false`。
- 自由拓扑验收旅程见 `docs/topology-journey.json`：3 个 ASM1 预设全部 200 编译；删除厌氧池并补 `in → anx` 后 4 units / 3 connections 编译成功；1 d 实验 succeeded，D、1/4，三条出水告警；`completed_24h=false`。截图见 `screenshots/v2-ui-topology.png`。 0.0.10 自由拓扑工况验收见 `docs/topology-scenario-check.json`：高流量 ×1.5 编译 200、进水/出水 1500 m³/h、1 d 实验 succeeded、D 1/4、三条出水告警；低 DO 与冬季 12°C 编译 200。截图见 `screenshots/v2-ui-topology-scenarios.png`。

## 0.0.19 ADM1 / 泥线只读画布与自定义工况预览

ADM1 和完整泥线不再只有“高级 JSON”一块黑箱：载入 `adm1` 后画布显示“进料 → ADM1 消化器 → 消化液/沼气”，载入 `sludge-line` 后显示“污泥进料 → 重力浓缩 → 厌氧消化 → 机械脱水 → 泥饼/滤液”；节点带体积、流量、HRT、温度、气液比或底流/捕集率。它是只读摘要，完整动力学、初始场、气体初值仍在高级 JSON 编辑，不把只读画布说成可编辑工艺链。

自定义工况的四个输入改为“留空跳过”占位，并在下方实时显示“将应用：流量 ×1.50，DO 3.00 mg/L，KLa 120 1/h，温度 12°C；空字段跳过”。这样 placeholder 不再长得像已生效数值；填了什么、会改什么，在点“应用自定义”之前就能看清。

截图：`docs/screenshots/v2-ui-adm1-flow.png`、`docs/screenshots/v2-ui-sludge-line-flow.png`、`docs/screenshots/v2-ui-custom-preview.png`。
