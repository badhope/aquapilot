# AquaPilot 剩余任务展开设计（收口执行稿）

日期：2026-12-31；基线：`fe511b1`（v0.2.58 + RNG 替换）。本文件把 `FINAL-CLOSURE-PLAN.md` 中所有「待做 / 部分完成」项展开成可开工的设计；完成判据仍以代码落点 + 测试/oracle + 真实截图/API + 文档 + 三端推送为准。

## 1. 未完成项总览（当前真实状态）

| Wave | ID | 当前状态 |
|---|---|---|
| A | B3-C3 | 待做 |
| A | B3-C5 | 待做 |
| B | B4-M2 | 核心算法完成（mlops.rs）；API/UI 待接 |
| B | B4-M3 | 待做 |
| B | B4-M4 | 算法 + `POST /api/v1/ml/drift` 完成；UI 待接 |
| B | B4-M5 | 待做 |
| B | B4-M6 | ModelCard + `/model-card` API 完成；预处理、特征重要性、UI 待接 |
| C | B5-D1 | 待做 |
| C | B5-D2 | 待做 |
| C | B5-D3 | 待做 |
| C | B5-D4 | 待做 |
| C | B5-D5 | 待做 |
| D | B6-I1 | 待做 |
| D | B6-I2 | 导出/解析/预校验 API 完成；导入落库、资产/测点映射 UI 待做 |
| D | B6-I3 | 待做 |
| D | B6-I4 | 待做 |
| D | B6-I5 | 待做 |
| E | B7-V1 | 待做 |
| E | B7-V2 | 待做 |
| E | B7-V3 | 待做 |
| E | B7-V4 | 待做 |
| F | B1-E1/E2/P3/T3 | 待做（仅 ElectroNP 单元/成本完成） |
| F | B1-E3/W1/P1 | 待做（仅进水解析 CLI + 60 d 恒定闭环） |
| F | B1-P2 | 待做 |
| F | B1-W3/W4/WT | 待做 |
| G | B2-N2 | ASM1 RK45 完成；ADM1/全厂刚性待做 |
| G | B2-N3 | 引擎层并行完成；study worker 待接 |
| G | X 发布 | release/公网部署/线上回读待做 |

## 2. 逐项设计

### Wave A — 控制/估计收尾
- **B3-C3 约束处理与初始化（IDAES 对照）**：在 `estimation.rs` 现有 EKF 增加状态投影函数 `project_state_bounds`（非负、DO≤sat、S_ALK 下界），每步更新后投影并记录约束违反计数；在 `calibration.rs` 参数评估前用 `clamp` 到 bounds 并记录越界；新增单测覆盖越界初值/负浓度/DO 饱和，现有 EKF 与标定回归不变。
- **B3-C5 约束 MHE/故障联合估计**：新增 `estimation::mhe_estimate`，滑动窗口长度可选（默认 6 样本），决策变量为窗口内状态初值，用 `nalgebra` Gauss-Newton / 有限差分最小化预测-观测残差 + 状态先验 + 故障偏置变量（6 传感器可选 bias）；输出每步状态与 bias 估计、约束违反数；用现有故障注入（stuck/bias）做回归，比较 EKF 与 MHE RMSE 不劣化；API/报告增加 `mhe` 可选字段。

### Wave B — ML 实验室与 MLOps
- **B4-M2 API/UI**：`POST /api/v1/ml/cv` 接收 `{dataset_id, target, features, model_kind, k, seed, labels?}`，复用 `ml.rs` 训练器做 K 折并返回 `mlops::summarize_folds` 项目；ML 页面训练表单增加「K 折评估」按钮，展示每折与均值/95% CI。
- **B4-M3 超参搜索**：新增 `ml::hyperparam_search` 随机搜索 + 连续减半剪枝（`max_trials`, `max_epochs`, `seed`），每个 trial 记录 params/分数/阶段/是否剪枝；最优 trial 自动创建注册 run；API `POST /api/v1/ml/search`，UI 试验表与最优 trial 徽标。
- **B4-M4 UI**：ML 页面增加「漂移检测」卡：选 baseline/current 数据集或填 JSON 数组，调用 `/api/v1/ml/drift`，展示 PSI/KS/均值漂移/是否漂移徽标；真实截图。
- **B4-M5 lineage/alias**：`MlRunRecord` 增加 `parent_run_id`、`dataset_sha256`、`alias`（或新表），注册表 API 支持 alias 查询；训练创建时写入 lineage；模型卡与页面展示；旧数据迁移保持可读。
- **B4-M6 预处理/特征重要性/UI**：新增 `PreprocessSpec`（缺失值中位数填充、标准化、类别 one-hot 的最小实现），训练/推理共享同一 spec 序列化进 artifact；特征重要性从线性系数/RF 重要性/MLP permutation 输出；ML 运行页下载模型卡。
- **文档**：每项补单测 + `docs/reference/mlops.md` 更新 + 桌面/移动端截图。

### Wave C — DAG 编排 UX
- **B5-D1 重试/超时/缓存/恢复**：`NodeDef.params` 支持 `retry`, `retry_backoff_ms`, `timeout_secs`, `cache`；节点执行包装为独立线程/带超时等待（或明确不可中断节点不启用 timeout），结果按 `kind + node params + 输入 run id/hash` 存缓存表；workflow run 记录 `node_states`，失败后 `resume=true` 跳过已成功节点。
- **B5-D2 typed ports/部分重跑**：每种节点定义输入输出端口类型（dataset/model/metrics），`parse_definition` 校验边类型不匹配即错误；API 支持 `from_node` 部分重跑并校验下游；运行历史保留 definition 版本号。
- **B5-D3 调度/backfill**：新增 `workflow_schedules` 表（cron 表达式/参数/启停），worker tick 计算 next_run 并触发 run，唯一约束防重复；backfill 按日期区间顺序创建 run；API/UI 列表。
- **B5-D4 画布 UX**：保持离线 Cytoscape.js；右侧参数面板按选中节点渲染 typed 表单；工具栏撤销/重做（定义 JSON 栈）、框选、缩放适应、节点状态徽标；移动端抽屉。
- **B5-D5 模板/版本对比**：`workflow_templates` 导出/导入 JSON schema 校验；版本历史保留旧 definition；行级 diff 展示新增/删除/变更节点与边；校验报告复用 parse_definition 错误。

### Wave D — 工业网关/SCADA/数字孪生
- **B6-I1 组态/报警/趋势**：工业页新增组态画布（SVG/DOM 图元：泵/阀/池/仪表），报警状态机（active/acked/shelved/cleared）+ 趋势 sparkline/历史回看，API `/api/v1/industrial/alarms`（确认/抑制）与 `/api/v1/industrial/trends`。
- **B6-I2 导入落库/映射 UI**：`POST /api/v1/assets/aas/import` 解析 bundle 后按 idShort/pointId 匹配，仅更新允许字段（name/kind/status? 白名单）并审计；资产页增加导出/导入校验按钮。
- **B6-I3 连接器**：MQTT topic 映射规则表、Webhook 转发（签名/重试/超时）、OPC UA browse/subscription 状态展示；DWSIM 导出 CSV 交换评估文档；不绕过审计/安全边界。
- **B6-I4 SWaT/WADI**：新增 `analysis.rs` 异常检测评估器（滑动窗口特征 + 阈值/孤立森林），支持外部 CSV 导入（不进仓）、指标 precision/recall/F1/延迟；测试用合成切片而非大数据。
- **B6-I5 联锁**：告警—资产—维护工单—ESD 回读状态机；单测 + UI 截图。

### Wave E — 3D 表现
- **B7-V1 数据联动**：`scene3d.js` 订阅 run/estimation/industrial 数据，映射液位高度、泵/阀颜色、管流粒子速度、仪表标签数值；真实截图对比（高/低值）。
- **B7-V2 告警定位**：expose `focusAsset(id)` 相机 lerp + 设备高亮；告警列表点击调用；截图。
- **B7-V3 导览**：预设视点数组 + 自动巡游（暂停/继续/退出），移动端手势适配；工具栏按钮；截图。
- **B7-V4 动态物理**：液位波动、阀门开度、管流粒子与 quality tier（低/高/极致）自适应，保留降级保护；截图与性能守护测试。

### Wave F — BSM2P 与 609 d 全厂
- **B1-E1/E2/P3/T3 BSM2P**：`adm1p` 化学计量（P/S/Fe 组分与沉淀）、`asm2d` 生物除磷扩展、BSM2P 全厂装配 + ElectroNP 耦合；与 EXPOsan/WaterTAP 公共值对照，P 账闭合；新增 benchmark 门控。
- **B1-E3/W1/P1 609 d 动态**：外部 fixture 读取（哈希校验、可分片），全厂动态回放 245–609 d 55 周评价，流加权重、违规 occasions/time/percent、95 分位、EQI/IQI/OCI 时间平均；CLI/API/报告输出；`docs/reference/bsm2.md` 记录耗时与容差。
- **B1-P2 能源管理**：`energy.rs` CHP/沼气储罐/压缩机/曝气优化模型，接入 MPC 成本与报告，不降低出水约束。
- **B1-W3/W4/WT UI**：风险/动态时间序列 CSV/JSON 导出、55 周图表与告警热区、统一基准证据页。

### Wave G — 求解器/并行/发布
- **B2-N2 刚性隐式求解器**：在 `sim.rs`/`adm1.rs`/`asm2d_plant.rs` 增加可选 BDF/Radau（优先 `diffsol` 或自研简化 BDF 并保留固定步回退），误差控制 + 事件/DAE 约束；与 QSDsan/BSM2/ADM1 oracle 回归，刚性场景精度/耗时对比。
- **B2-N3 study 并行**：`study.rs`/calibration worker 接 `simulate_batch_ordered`，结果顺序稳定、幂等、吞吐对比。
- **X 发布**：release 构建、tag、按 `INFRA-OPS-NOTICE.md` 部署、线上健康检查/版本/截图回读。

## 3. 连续执行顺序

1. Wave A：B3-C3 + B3-C5（控制/估计收尾）
2. Wave B：M2 API/UI → M3 → M4 UI → M5 → M6
3. Wave C：D1 → D2 → D3 → D4 → D5
4. Wave D：I1 → I2 → I3 → I4 → I5
5. Wave E：V1 → V2 → V3 → V4
6. Wave F：E1/E2/P3/T3 → E3/W1/P1 → P2 → W3/W4/WT
7. Wave G：N2 → N3 → 发布

每项完成必须回写 `FINAL-CLOSURE-PLAN.md` 状态并保留回归测试/截图；未完成不得标完成。
