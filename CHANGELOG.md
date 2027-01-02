## [0.2.77] — 2027-01-02

- **B5-D1 缓存/恢复核心**：`workflow.rs` 新增 `StepCache`（workflow/node/definition hash 键、结果缓存）与 `resume_remaining`（按拓扑顺序跳过已完成节点）；`cache_resume_tests` 单测通过。
- 边界：worker 执行器接线与超时控制未做。
## [0.2.76] — 2027-01-02

- **B3-C3 DAE 初始化/标定边界诊断核心**：新增 `dae_init.rs`：`consistent_initialize`（盒约束阻尼 Newton + 线搜索求解 F(z)=0，返回残差/迭代/收敛状态）、`diagnose_parameter_bounds`（标定参数触下/上界诊断）；2 个单测通过。
- 边界：未接标定流水线与状态估计初始化路径。
## [0.2.75] — 2027-01-02

- **B4-M2 重复 CV/置信区间核心**：`mlops.rs` 新增 `RepeatedCvSummary`、`aggregate_repeated_cv`（多 seed 折分池化、均值/标准差/95% CI、非法输入拒绝）；单测通过。
- 边界：训练报告 JSON 与 UI 未接。
## [0.2.74] — 2027-01-02

- **B4-M5 数据哈希/alias/lineage 核心**：`mlops.rs` 新增 `content_hash`（SHA-256）、`AliasTable`（alias 单调版本校验与解析）、`LineageGraph`（父实验链、祖先/子节点查询、环路检测）；`lineage_tests` 2 个单测通过。
- 边界：未落 SQLite store / API / UI。
## [0.2.73] — 2027-01-02

- **B5-D2 typed ports 核心**：`workflow.rs` 新增 `node_ports`（各节点输入/输出负载类型）与 `validate_typed_ports`（未知节点、缺失端点、output→input 兼容性、必需输入缺失检测）；新增 `typed_port_tests` 单测通过。
- 边界：运行前校验接线、部分重跑与运行历史版本化未做。
## [0.2.72] — 2027-01-02

- **B6-I5 告警—资产—控制联锁核心**：新增 `interlock.rs`：`Interlock` 报警/跳闸阈值与回差、跳闸锁存（ESD）、每次跳闸生成一张高优先级维护工单、仅当过程回到安全带才允许人工复位；单测覆盖正常→报警→跳闸→重复读数不重复工单→安全复位→非法输入。
- 边界：资产/网关联动接线与 UI 未做。
## [0.2.71] — 2027-01-02

- **B5-D1/B5-D3 连带交付**：`workflow.rs` 新增 `RetryPolicy`/`retry_delay_ms`（指数退避封顶）、`run_with_retries`（仅瞬时错误重试、永久错误立即停、记录每次错误）、`backfill_windows`（非重叠区间与幂等 key）；`policy_tests` 2 个单测通过。
- 边界：执行器接线、持久化状态与调度器/UI 待做。
## [0.2.70] — 2027-01-02

- **B6-I1 报警状态机核心**：新增 `alarm.rs`：Active/Acknowledged/Cleared/Suppressed 状态迁移（重复触发不重复入历史、确认/清除前置条件、抑制窗口过期恢复）、`replay_conditions` 回放；2 个单测通过。
- 边界：报警列表/趋势图/组态图元 UI 与 API 未接。
## [0.2.69] — 2027-01-02

- **B6-I4 异常检测评价核心**：新增 `anomaly.rs`：`evaluate_pointwise`（TP/FP/TN/FN、precision/recall/F1，除零安全）、`evaluate_events`（按连续异常段计事件，容忍窗口内报警计检出、记录平均检出延迟与误报事件数）；2 个单测通过。
- 边界：SWaT/WADI 公开数据导入与工业页 UI 未接。
## [0.2.68] — 2027-01-01

- **B1-E1/P 化学除磷与生物除磷核心**：新增 `bsm2p.rs`：`ferric_chloride_dose`（按 PO4-P 去除量、Fe:P 摩尔比与商品浓度计算 FeCl3 溶液投加）、`simulate_bio_p_balance`（厌氧释放/好氧吸收/剩余污泥/出水 P 守恒）、`phosphorus_ledger`（全厂 P 账闭合差）；2 个单测通过。
- 边界：ADM1p 完整 P/S/Fe 化学计量与 mASM2d 全状态、BSM2P 全厂装配未接。
## [0.2.67] — 2027-01-01

- **B1-P2 能源管理核心**：新增 `energy.rs`：`chp_dispatch`（沼气 CHP 发电/产热、额定功率封顶与余气放散）、`biogas_storage_step`（储气柜充放/溢散/缺口守恒）、`compressor_power_kw`（多变压缩功率）、`blower_power_kw`（鼓风机功率）、`select_aeration_option`（按需氧量在扩散器方案中选最低功耗，不放松需氧）；3 个单测通过。
- 边界：尚未接入 BSM2 全厂动态仿真与 MPC 成本。
## [0.2.66] — 2027-01-01

- **B3-C5 约束 MHE 核心**：新增 `mhe.rs`，`solve_constrained_mhe` 联合估计初始状态与传感器偏置，最小化量测残差 + 偏置/先验正则，支持状态/偏置盒约束，投影梯度求解；新增单测（无噪系统恢复 x0=1.5 与 bias=5.0、紧约束下投影生效、量测长度不匹配拒绝）。
- 测试：定向 `mhe::` 1 个测试通过。
- 边界：多噪声模型/故障切换接入 API 与 UI 尚未做。
## [0.2.65] — 2027-01-01

- **B5-D5 核心**：`workflow.rs` 新增 `export_workflow_definition`（校验后规范 JSON）、`import_workflow_definition`（JSON 解析+结构/无环校验）、`diff_workflow_definitions`（节点增删改与边增删）；`definition_roundtrip_tests` 覆盖往返、差异、环路与坏 JSON 拒绝。
- 测试：定向 1 个新测试通过。
- 边界：模板导入导出 HTTP API 与 UI 版本对比未接。
## [0.2.64] — 2027-01-01

- **B4-M6 预处理/特征重要性核心**：`mlops.rs` 新增 `median_impute`（列中位数缺失填充，空列补 0）、`standardize`（z-score，常量列 scale=1）、`permutation_importance`（固定种子逐列置换、均值下降）；2 个单测。
- 测试：mlops 9→11 通过。
- 边界：预处理/重要性尚未接入训练流水线、特征 schema 与 UI。
## [0.2.63] — 2027-01-01

- **连续减半搜索闭环**：`mlops.rs` 新增 `successive_halving_search`，按 `HalvingRung` 调度逐轮评估候选（资源递增）、每轮按分数确定性排序剪枝至 1 个；拒绝空范围、非法范围、0 trials 与非有限分数；新增 `successive_halving_search_keeps_best_and_respects_schedule` 单测（8→4→2→1 共 15 次评估，最优 x 接近 0.3）。
- 测试：mlops 8→9 通过。
- 边界：trial 持久化、最优模型自动注册、HTTP API/UI 待做。
## [0.2.62] — 2027-01-01

- **搜索报告**：`mlops.rs` 新增 `search_report_markdown`，输出 trial 总数、最佳 trial 与按最佳优先排序的参数/得分 Markdown 表；新增 `search_report_puts_best_first` 单测。
- 测试：mlops 7→8 通过。
- 边界：trial 持久化、最优自动注册、API/UI 仍未接入。
## [0.2.61] — 2027-01-01

- **B4-M3 随机搜索循环**：`mlops.rs` 新增 `ParamRange`、`SearchTrial`、`random_search`（种子可复现、参数边界校验、trial 数上限 10000、非有限分数拒绝）与 `best_trial`（同分取小 id）；新增 `random_search_is_reproducible_and_finds_best` 单测。
- 测试：mlops 6→7 通过。
- 边界：trial 持久化、最优模型自动注册、API/UI 尚未接入。
## [0.2.60] — 2027-01-01

- **B4-M3 超参搜索核心（剪枝/连续减半）**：`mlops.rs` 新增 `successive_halving_schedule`（trials/min_resource/reduction_factor 生成逐轮资源与候选数）、`top_k_indices`（确定性降序择优，同分保持索引序）、`prune_trials`（按比例剪枝，至少保留 1 个）；新增 2 个单测。
- 测试：mlops 4→6；workspace **380 passed**（cli 3 / engine 12 / model 71 / service 293 / worker 1）；`fmt --check` 通过。
- 边界：随机/TPE 搜索循环、trial 持久化、最优模型自动注册与 UI 尚未接入。
## [0.2.59] — 2027-01-01

- **B4-M2 CV API**：新增 `POST /api/v1/ml/cv`（Viewer 鉴权 + 限流），支持 `kfold`、`stratified`（需 labels）、`time_series` 三种划分，返回 `strategy/n/k/seed/folds`；n 限 1..=10000，非法参数 422。
- 复用 `mlops.rs` 4 个既有单测；workspace 378 passed 保持。
## [0.2.58] — 2026-12-31

- **B4-M6 模型卡 API**：新增 `GET /api/v1/ml/runs/{id}/model-card`（Viewer），从 run 的 features/target/kind/dataset sha256/metrics/params/status/error 生成 `mlops::ModelCard` 与 Markdown 文本，返回 `{card, markdown}`；数据集已删除时 hash 留空不报错。
- 测试：workspace 378 保持全绿；fmt/clippy/web-check 全绿。
## [0.2.57] — 2026-12-31

- **B4-M4 漂移检测 API**：新增 `POST /api/v1/ml/drift`（Viewer 鉴权 + 限流），请求 `{expected:[...], actual:[...]}`（各 ≤20000 个有限数值），返回 `mlops::drift_report` 的 PSI / KS 统计量 / 均值漂移百分比 / drifted 判定 / 说明；空数组、超限或非有限值返回 422。
- **测试**：复用 mlops 漂移/稳定/边界单测；workspace 378 测试保持全绿。
## [0.2.56] — 2026-12-31

- **B6-I2 AAS 导入预校验**：`aas.rs` 新增 `parse_bundle`，按 submodel 引用 id 配对 shell/submodel，拒绝数量不一致、悬空引用或畸形子模型。
- **API**：新增 `POST /api/v1/assets/aas/validate`（Viewer 只读，不写库），合法返回 `{valid:true,count,assets}`，非法返回 `{valid:false,count:0,error}`。
- **测试**：新增 `bundle_roundtrip_matches_shells`；service 290→291；workspace **378 passed**（cli 3 / engine 12 / model 71 / service 291 / worker 1）。
- **边界**：AAS 导入写回数据库/设备资产映射 UI 仍未做。
## [0.2.55] — 2026-12-31

- **B6-I2 AAS 资产模型导出（第一阶段）**：新增 `aas.rs`，按 AAS 3.0 风格生成 `AssetAdministrationShell` + `PlantAsset` 子模型（name/kind/pointId/control/status/healthPct/runtimeHours/critical/maintenanceDueHours/faultCode），提供 `export_bundle` 与 `parse_asset_shell` 往返校验。
- **API**：新增只读路由 `GET /api/v1/assets/aas`（全资产导出）与 `GET /api/v1/assets/{id}/aas`（单资产导出），沿用 Viewer 鉴权。
- **测试**：3 个 AAS 单测（往返、拒绝畸形、bundle 数量）；service 287→290；workspace **377 passed**（cli 3 / engine 12 / model 71 / service 290 / worker 1）。
- **边界**：AAS 导入写回/设备—资产映射 UI 尚未接入，B6-I2 仍为部分完成。
## [0.2.54] — 2026-12-31

- **计划收口与旧文档清理**：`docs/OPEN-SOURCE-BENCHMARK-PLAN.md` 原内容合并至 `docs/FINAL-CLOSURE-PLAN.md`，旧文件改为唯一跳转页；`docs/reference/README.md`、`PROGRESS.md` 和 README 版本标签同步（清除 README 里残留的 v0.2.38/旧计划引用）。
- **B4-M2/M4/M6 MLOps 核心算法**：新增 `mlops.rs`（纯 Rust，无 Python）：
  - K 折、分层 K 折、时间序列 expanding folds（确定性种子，无未来泄漏）；
  - fold 指标汇总：均值、样本标准差、95% 置信区间；
  - 漂移诊断：基线 decile PSI（epsilon 1e-4）、两样本 KS、均值漂移百分比、`drifted` 判定（PSI≥0.25 或 KS≥0.20）；
  - `ModelCard` 结构与 Markdown 输出。
- **参考对照**：新增 `docs/reference/mlops.md`（MLflow/DVC/Optuna/scikit-learn/Evidently/MLRun 许可证与能力落点）。
- **测试**：新增 4 个 `mlops` 单测；service 283→287；workspace **374 passed**（cli 3 / engine 12 / model 71 / service 287 / worker 1）。
- **边界**：API/UI 接线、Optuna 式超参搜索/剪枝、lineage/alias、自动预处理仍未完成，不计入 Batch 4 完成。
## [0.2.53] — 2026-12-31

- **最终收口计划**：新增 `docs/FINAL-CLOSURE-PLAN.md`，把 Batch 1–7 与 X1–X6 所有剩余项合并为唯一清单（Wave A–G），不再逐版本等待确认。
- **B3-C1 控制参考对照**：只读 clone `do-mpc`（LGPL-3.0）与 `acados`（BSD-2-Clause）到仓库外 refs；新增 `docs/reference/control.md` 能力对照与不引入 Python/C 运行时结论。
- **B3-C2 终端 MPC**：`MpcObjective` 新增 `terminal_effluent_weight`（默认 0，终端阶段出水权重倍增）与 `terminal_limit_scale`（默认 1.0，范围 0.5–1.0，终端阶段软约束裕度缩放）；默认数值逐项不变。
- **测试**：新增 `terminal_constraint_parameters_validate_and_solve`（合法求解 + 非法 scale/负权重拒绝）；service 282→283；workspace **370 passed**（cli 3 / engine 12 / model 71 / service 283 / worker 1）。
- **边界**：本版只收口 Wave A 的 B3-C1/B3-C2；B3-C3/B3-C5、Batch 4–7、609 d 全厂/BSM2P、release/公网部署仍在 `docs/FINAL-CLOSURE-PLAN.md` 待做清单。
## [0.2.52] — 2026-12-30

- **全界面巡检（9 个主 tab × 桌面/移动端）**：运行实验、实验结果、工艺编排、批量研究、AI 闭环、状态估计、基准标定、工业网关、ML 实验室全部真实启动截图；0 console error、桌面与 390×844 移动端均无横向溢出。
- **移动端 3D 标签去重叠**：
  - 基准标定 3D 六柱：移动端默认隐藏全部 HTML 标签，仅点击选中柱体时显示该条标签（原来 6 个标签挤在一起互相遮挡）；桌面保持全部显示。
  - 状态估计 6 传感器标签：移动端只在异常/选中时显示，避免 `NO3-N`/`NH4-N`/`SS` 标签重叠；桌面保持全部显示。
- **顶部导航即时高亮**：去掉 `.tabnav-btn` 0.18s 背景过渡，避免重型 WebGL 页面切页时旧 tab 残留绿色高亮/两个 tab 同时像选中。
- **视觉回归**：全 tab 桌面 1600×1000 + 移动 390×844 截图；桌面/移动拼图 `docs/screenshots/v2-ui-v0.2.52-all-tabs-{desktop,mobile}.png` 与 AI/基准/状态估计关键页入库。
- **测试**：无 Rust 行为变更；workspace **369 passed** 保持（cli 3 / engine 12 / model 71 / service 282 / worker 1）。
## [0.2.51] — 2026-12-30

- **B3-C4 参数不确定性（profile likelihood + MCMC）**：新增 `uncertainty.rs`：
  - `profile_likelihood_1d`：单参数 SSE/卡方 profile 扫描，χ²1 95% 阈值 3.841，线性插值置信端点；到参数边界未穿越标为不可辨识/边界受限；
  - `metropolis_chains`：确定性随机游走 Metropolis-Hastings 多链采样，输出接受率、Gelman-Rubin R-hat、自相关 ESS、95% 等尾可信区间；
  - 标定报告新增 `uncertainty`：始终输出 Laplace 95% CI；请求 `uncertainty: true` 时追加**真实仿真 SSE profile** 与基于 FIM 二次后验的 Laplace MCMC 诊断；`CalibrationRequest` / `AutoCalibrationRequest` 均支持该开关；
  - 标定 UI 增加「计算不确定性」勾选项，报告展示 Laplace CI、profile 置信区间与 MCMC 诊断（接受率/R-hat/ESS）。
- **测试**：新增 3 个 uncertainty 单测（解析 χ² 区间、边界不可辨识、2D 正态后验 MCMC 均值/方差/R-hat/ESS），标定恢复测试启用 uncertainty 并断言论文级字段；service 279→282；workspace **369 passed**（cli 3 / engine 12 / model 71 / service 282 / worker 1）。
- **边界**：B3-C1/C2 的 MPC 鲁棒/软约束/时间上限已有实现但对照报告 `control.md` 尚未补齐；B3-C3/C5 估计器/IDAES 未做。
## [0.2.50] — 2026-12-30

- **B2-N2 可选自适应求解器（ASM1）**：`Simulator` 新增 `SolverMode::AdaptiveRk45`（Dormand-Prince 5(4)，每外层步内自适应，DO 含 KLa 项并夹在饱和值内），默认 `FixedStep` 逐位不变；CLI `simulate --solver fixed|adaptive`。
- **实测**：单好氧池 60 min 粗步 `dt_min=1.0` vs 细参考 `dt_min=0.05`，固定步误差 `9.017e-4` → RK45 `3.873e-5`（约 23× 更准）。
- **B2-N3 批量并行**：新增 `simulate_batch_ordered`（std 线程、输入顺序确定），6 个 case 与串行结果一致；service study worker 尚未切换（留 Batch 5/性能轮）。
- **边界**：ADM1/全厂刚性路径未改；diffsol 隐式接入与全厂 BSM2 回归仍待后续。
- **测试**：engine 10→12；workspace **366 passed**（cli 3 / engine 12 / model 71 / service 279 / worker 1）；桌面/移动端截图 0 console error。
## [0.2.49] — 2026-12-30

- **Batch 2 求解器 spike（B2-N1）**：克隆核对 diffsol（MIT，`5f49ac1`）与 SUNDIALS（BSD-3，`312fc0f`）许可证/功能；procr 目标仓未找到、仅记录 crates.io 早期存在，不引入。新增 `docs/reference/solvers.md`。
- **自适应 RK45 spike**：`aquapilot-engine/src/adaptive.rs` 实现 Dormand-Prince 5(4) 自适应步长/误差控制（不接入生产路径）；ASM1 批式 24 h 实测：固定 RK4 `dt=1e-3h` 24000 步/约 54–68 ms → RK45 124 步（9 拒绝、799 RHS）/约 0.57–0.70 ms，最大相对误差 `9.562e-6`。
- **结论**：ASM1 低刚性场景 v0.2.50 接可选显式自适应；ADM1/全厂刚性走 diffsol 或自研隐式自适应（Rosenbrock/BDF），SUNDIALS 不引 C 依赖，procr 不引入。
- **测试**：engine 8→10（RK45 线性衰减 + ASM1 批式 spike）；workspace **364 passed**（cli 3 / engine 10 / model 71 / service 279 / worker 1）。
## [0.2.48] — 2026-12-30

- **QSDsan P2 收口（B1-Q1/Q2/Q3）**：
  - ASM1 增加 QSDsan 第 14 组分 `S_N2` 显式速率/状态视图：`Asm1Rates.s_n2`、`values_14()`、`Asm1State14`、`sn2_rate()`；阴氧生长产 N2 与 QSDsan 的 `7/20*(1-Y_H)/Y_H*rho_anox` 对齐，13 组分原有向量和 BSM1/BSM2 路径保持不变。
  - `Adm1Config` 增加 `AnaerobicCSTR` 变体开关（默认全部关闭，不改变现有 ADM1/BSM2 数值）：`fixed_headspace_pressure` + `headspace_pressure_bar`、`include_water_vapor` + Antoine 饱和水蒸气压 `water_vapor_pressure_bar()`、`retained_components` + `retained_fraction`、`ph_ctrl`、`algebraic_h2`（每步二分求 S_h2 生物+流项零点，积分器冻结 S_h2 生物导数）。
  - 新增统一 Rust 过程模型接口 `process_model::ProcessModel`（id/component_ids/rates），`Asm1Process`、`Asm2dProcess`、`Adm1Process` 均通过 trait 调用并与直接速率函数逐值一致；不引入 Python/Pyomo 运行时。
- **UI 修复**：基准页 3D 柱体从硬编码 5 根改为 6 根，补 `ElectroNP` 标签；`3D·VERIFY` 与底部统计改为动态 `4/6 通过`。
- **测试**：model 63→71（新增 8 个：S_N2 化学计量/状态14、水蒸气压、固定顶空、pH 控制/保留组分、algebraic_h2、trait 2 个）；`cargo test --workspace --locked` **362 passed**（cli 3 / engine 8 / model 71 / service 279 / worker 1）；桌面/移动端截图 0 console error。
## [0.2.47] — 2026-12-30

- **WaterTAP ElectroNP 零阶单元（BSM2P/electroNP 对标第一块）**：新增 `electro_np.rs`，实现 P/N 去除（0.98/0.30）、水回收 0.99、电耗 0.044 kWh/kg P、MgCl2 0.388 kg/kg P，以及 WaterTAP `cost_electroNP` 资本/电耗/MgCl2/产品收益/维护/年化成本（USD_2020）。
- **新基准报告**：`electro-np-polishing`，2 个门控行对齐 WaterTAP `test_BSM2_electroNP_no_bioP.py` 的 treated flow 与 PO4 输出；6 个 info 行展示回收量、MgCl2、电耗、资本/运营/年化成本。
- **边界**：ElectroNP 单元级完成；完整 BSM2P（mASM2d + ADM1p）全厂耦合仍在计划书 B1-E1/B1-T3，未虚报。
- **测试**：新增 3 个 electroNP 单测 + 1 个报告门控测试；`cargo test --workspace --locked` **354 passed**（cli 3 / engine 8 / model 63 / service 279 / worker 1）；桌面/移动端截图 0 console error。
## [0.2.46] — 2026-12-30

- **WaterTAP TEA 明细化**：`bsm2-full-plant` 新增 10 个 TEA 行：`tea.capex.reactors/primary_clarifier/secondary_clarifier/thickener/dewatering/anaerobic_digester`、`tea.opex.electricity/maintenance`、`tea.capital_recovery_factor`。
- **scaling/条件数诊断（WaterTAP `scale_system` 对标）**：新增 `scaling.rs`，实现 max-abs 行/列均衡 + nalgebra SVD 条件数/rank/改善倍数/缩放因子；标定报告新增 `fim_scaling` 字段，自动诊断 Fisher 信息矩阵条件数。
- **测试**：新增 4 个 scaling 单测；`cargo test --workspace --locked` **350 passed**（cli 3 / engine 8 / model 63 / service 275 / worker 1）；桌面/移动端截图 0 console error。
## [0.2.45] — 2026-12-30

- **官方 BSM2 动态进水文件导入与 55 周窗口评价（B1-W1 进水侧）**：新增 `bsm2_dynamic.rs`，解析官方 `dyninfluent_bsm2.txt` 22 列格式，支持 # 注释/空行并精确报错；`slice_window` 按 245–609 d 切片；`evaluate_window` 输出流量加权平均流、流量/COD/TN/SNH/TSS 的 95 分位、平均 IQI。
- **CLI**：`aquapilot-v2 bsm2-dynamic-influent <input> --start-day 245 --end-day 609 --out summary.json`；用官方 20 MB `dyninfluent_bsm2.txt` 实测 58465 样本、窗口 34945 样本、`mean_flow=20668.4 m3/d`、`flow_p95=35213.3`、`IQI=74782.5 kg pollution units/d`。
- **边界**：仅完成动态进水解析/窗口统计；609 d 全厂动态仿真耦合仍待引擎支持时变进水（记录在计划书 B1-E3/B1-P1）。
- **测试**：新增 3 个 `bsm2_dynamic` 单测（解析合法/非法、245–609 切片、窗口汇总）；`cargo test --workspace --locked` **346 passed**（cli 3 / engine 8 / model 63 / service 271 / worker 1）；桌面/移动端截图 0 console error。
## [0.2.44] — 2026-12-30

- **官方 BSM2 风险模块（wwtmodels/BSM `perf_risk_bsm2.m` 对标）**：
  - 新增 `fuzzy.rs`：通用确定性 Mamdani 模糊推理引擎（tri/trap MF、min AND、min implication、max aggregation、centroid 2001 点网格）与指数平滑 `exponential_smooth`（`alpha=1-dt/T`，3 d/0.0833 d）。
  - 新增 `bsm2_risk_fis.rs` + `bsm2_risk.rs`：按公开规则重建的六类 FIS（N 缺乏膨胀、低 DO 膨胀、低 F/M 膨胀、低 F/M 浮渣、高 RBOM 浮渣、起泥）；从模拟快照提取 `BOD5/N`、`F/M_COD`、`F/M_BOD5`、`SRT`、`SS/XS`、DO5/SNO5/末池 XBH 等指标；输出 bulking/foaming/overall=max 风险摘要（平均、严重占比、任何风险占比、最长严重段）。
  - BSM2 报告新增 `risk.nutrient_deficiency_mean`、`risk.low_do_bulking_mean`、`risk.low_fm_bulking_mean`、`risk.low_fm_foaming_mean`、`risk.high_rbom_foaming_mean`、`risk.rising_mean`、`risk.overall_mean`、`risk.overall_severe_percent`、`risk.overall_max_severe_days`。
- **边界**：起泥风险比值用末池 XBH 代替二沉池底部 XBH（公开 snapshot 不含底部 XBH 组分）；风险摘要来自 60 d 恒定进水闭环 series，不是 609 d 官方动态进水；官方 `.fis` 文件不入仓，仅用 Rust 数据表重建。
- **测试**：新增 4 个 fuzzy 引擎单测（含独立 Python 网格 oracle）与 4 个 risk 单测（阈值摘要、空序列、高低负荷风险、rising ratio）；`cargo test --workspace --locked` **343 passed**（cli 3 / engine 8 / model 63 / service 268 / worker 1）；桌面/移动端截图 0 console error。
## [0.2.43] — 2026-12-30

- **官方 BSM2 动态评价统计（wwtmodels/BSM `perf_plant_bsm2.m` 对标）**：新增 `bsm2_stats.rs`，实现 `percentile_linear/percentile95`（线性插值，与 numpy linear 一致）、`flow_weighted_average_stream`（流量加权浓度 + 时间平均流量）、`violation_stats`（严格超限样本数、连续违规段数 occasions、违规天数上限截断、百分比、最大超标量）与 `evaluate_bsm2_series`（SNH/TN/TSS/COD/BOD5 95 分位 + 五项限值违规统计）。
- **真实序列接入**：`bsm2_plant::simulate_bsm2_closed_loop_series` 在 60 d 默认 PI DO 闭环运行中每 0.25 d 采集出水；`bsm2-full-plant` 报告新增 `dynamic.*` 行（SNH/TN/TSS/COD/BOD5 的 p95、总氮违规天数/百分比/次数、流量加权平均流量）。
- **边界**：`dynamic.*` 是恒定进水 60 d 闭环序列的统计自检，不是官方 609 d 动态进水 55 周评价；后者与 LEQUIA fuzzy 风险模块继续排队，不虚报。
- **测试**：新增 5 个 `bsm2_stats` 单测（numpy 95 分位 oracle、违规 occasion/day/percent、流量加权、series 汇总、空序列）；`cargo test --workspace --locked` **335 passed**（cli 3 / engine 8 / model 63 / service 260 / worker 1）；桌面/移动端截图 0 console error。
## [0.2.42] — 2026-12-30

- **WaterTAP BSM2 TEA（Batch 1）**：新增 `bsm2_tea.rs`，按 WaterTAP `costing/unit_models` 的 6 条资本成本相关性实现 CSTR/曝气池、初沉池、圆形二沉池、重力浓缩池、离心脱水、厌氧消化池资本成本（CPI-U 统一折到 USD_2020）；按 WaterTAPCosting 默认约定实现 TIC、维护/人工/药剂 3%/yr、电耗 0.07 USD/kWh × 90% 利用率、WACC 9.307%/30 yr/CRF=0.1、年化成本、LCOW 与单位能耗。
- **基准报告**：`bsm2-full-plant` 新增 6 个 TEA 行（总资本、年运营成本、年化总成本、LCOW、单位能耗、泥饼干固体）；既有 18 个门控保持全通过。
- **测试**：新增 4 个 TEA 单测（资本公式独立 Python oracle、OPEX/CRF/LCOW/SEC oracle、零流量有界、全厂结果输入提取）；`cargo test --workspace --locked` **330 passed**（cli 3 / engine 8 / model 63 / service 255 / worker 1）；未新增/改 18 个 BSM2 门控。
- **文档**：新增 `docs/reference/watertap.md`、`docs/reference/wwtmodels-bsm.md`；更新 `PROGRESS.md`、`reference/README.md`、`docs/V2-v0.2.42.md`。
## [0.2.41] — 2026-12-30

- **BSM2 评价标准（EXPOsan / bsm2-python 0.0.19 对标，Batch 1）**：新增 `bsm2_eval` 模块，落地 `advanced_quantities`（TKN/TN/COD/BOD5/BOD5e/XTSS）、IQI/EQI（含 bypass 流量加权）、OCI、泵送/曝气/混合能耗、消化池热需求、甲烷质量换算和出水限值超标判定；默认权重与限值对齐 `plantperformanceinit_bsm2.py`。
- **修正**：`bsm2_plant::adm_to_asm_effluent` 的 S_ALK 从硬编码 4.0 改为 ADM2ASM 电荷平衡（pKa 温度修正 + VFA/IC/IN/NO3/NH4 酸碱分布）；`Bsm2Energy.methane_m3_d` 从 65%  biogas 估算改为 ADM1 snapshot 的真实 `methane_m3_per_d`；结果新增 `digester_methane_m3_d` / `digester_methane_fraction`。
- **基准**：`bsm2-full-plant` 报告新增 `evaluation.iqi`（门控，bsm2-python oracle 74746.12265816571）、`evaluation.eqi/oci/tss_production/heat_demand/methane_production`；门控数 18。
- **测试**：新增 6 个 BSM2 评价 oracle/边界测试；`cargo test --workspace --locked` **326 passed**（cli 3 / engine 8 / model 63 / service 251 / worker 1）；fmt/clippy/web sync 通过；桌面+移动端浏览器截图验收 0 console error，截图见 `docs/screenshots/v2-ui-v0.2.41-*.png`。
- **文档**：新增 `docs/reference/bsm2.md`，更新 `PROGRESS.md`、`reference/README.md` 能力覆盖矩阵与 `docs/V2-v0.2.41.md`。
## [0.2.40] — 2026-12-30

- **QSDsan P1 补齐（开源对标 Batch 1 收口）**：ADM1 分菌群衰减常数 `b_su/b_aa/b_fa/b_c4/b_pro/b_ac/b_h2`（默认 0.02）替代单一 `k_dec`；新增 `Adm1StoichParams`（31 个 QSDsan 同名字段 + 8 个元素含量字段）与 `matrix()` 守恒求解器，取代硬编码 22×24 化学计量表；默认矩阵与旧常数一致，非默认参数与 QSDsan 1.5.5 oracle 11 个 `?` 项一致（1e-9），COD/N 守恒闭合。
- **QA**：fixtures `adm1-tutorial.json` / `adm1-sludge-line.json` 同步新字段；新增 2 项 ADM1 测试；`cargo test --workspace --locked` **320 passed**（cli 3 / engine 8 / model 63 / service 245 / worker 1）；fmt/clippy `-D warnings`/web sync 通过；版本、Cargo、CITATION、metrics 同步 0.2.40。

## [0.2.39] — 2026-12-30

- **Open-source benchmark, Batch 1 — QSDsan 1.5.5 / EXPOsan BSM1（只学不照搬）**：新增 `docs/OPEN-SOURCE-BENCHMARK-PLAN.md`、`docs/reference/{README,PROGRESS,qsdsan}.md`；只读克隆 QSDsan (`fbf33d4`, NCSA) 与 EXPOsan (`df66d18`, NCSA) 到仓外。
- **ASM1**：`iwa_15c()` 加入异养好氧/缺氧氨氮营养限制、20/7、32/7 与精确电荷 S_ALK（mg CaCO3 换算 `×50 g/eq`）；`bsm1_15c()` 保留 BSM1/EXPOsan 报告约定（无氨限制、2.86/4.57、12 g C/14 g N）；新增 QSDsan oracle 测试；BSM1 Table 6 六项门控与五段剖面恢复通过。
- **ASM2d**：`i_n_xs=0.04`、`cod_den=2.8556690726580847`；修复底物竞争分母 `SF/(SF+SA)`；沉淀线性 `k_pre*S_PO4*X_MeOH`；反应计量全面参数化 N/P/S_I/lolysis/电荷守恒并补 QSDsan oracle 测试；plant 子步任一负分量即减半、氧账按 Y_H/Y_PAO/Y_PHA 参数化。
- **ADM1**：Hill pH 抑制、精确 pH 单位换算、Henry 常数与 Van't Hoff 温度修正（0.012479532/0.08959664/0.4203745；-4180/-14240/-19410）；GAS H2/CH4/IC 解析隐式液气传质+气相外排（pipe_resistance=5e4、P_ext=1.013）；新增 QSDsan oracle 与 10 天 CSTR 回归。BSM2 全厂参考夹具通过 `legacy_gas_transfer` 兼容路径复现 17/17 行（BSM2 `y_eff` S_NO 12.21 vs 9.19，rtol 0.3/atol 1.0）。
- **闭环与默认值**：默认曝气负荷上限 36000→48000（等于 3×2000 m³ 好氧池满 KLa 容量）；OpenAPI 与控制台默认值及内嵌 HTML 同步（3,665,192 B）；MPC 气量≥85% 上限时切节能权重，DO 步长 0.5→0.10 mg/L、出水裕量 10%→20%，24 周期测试确认生成全厂/情景验证候选（更便宜的本地 WAS 候选优先执行）；现场通信故障集成测试按首写失败 `failed_hold`+safe-hold 语义断言（多命令回滚由 field.rs 单测覆盖）。
- **验收**：`cargo fmt --check` PASS；`cargo clippy --workspace --all-targets --locked -- -D warnings` PASS；`cargo test --workspace --locked` **318 passed**（cli 3 / engine 8 / model 61 / service 245 / worker 1）；`web/build.py --check` PASS。版本/包/CITATION/metrics 同步 0.2.39。

# Changelog

## [0.2.38] — 2026-12-30

- **Device-adaptive MLP GPU acceleration (CUDA / Metal) with explicit CPU fallback.** MLP training is no longer hard-coded to CPU. `GET /api/v1/ml/device` probes CPU cores, GPU hardware (`nvidia-smi --query-gpu=name,memory.total`, `/dev/nvidia0` / `/proc/driver/nvidia/version`, macOS Metal), compiled accelerator features, auto backend, fallback reason and human-readable message; `params.device` accepts `auto` (default) / `cpu` / `cuda` / `metal` (invalid → 422). Linux/Windows builds opt into CUDA via Cargo feature `ml-cuda = ["candle-core/cuda", "candle-nn/cuda"]` (requires NVIDIA CUDA Toolkit / nvcc, driver at runtime); macOS builds automatically enable `candle-core/metal` + `candle-nn/metal` through target-specific dependencies. Selection policy: `auto` uses a usable compiled GPU else degrades to CPU with reason; `cuda`/`metal` uses the requested backend when available else degrades to CPU and explains what was unavailable/mismatched; `cpu` never marks degraded; Ridge / Random Forest remain CPU-only (`smartcore`) and explicitly report degraded when a GPU is requested. Every run records `metrics.device` (`requested`, `backend_used`, `backend_label`, `gpu_available`, `degraded`, `reason`, `message`, `hardware`, `compiled_features`, `cpu_cores`), exposes top-level `device` in run view, stores `trained_device` / `device_requested` in the artifact, writes a device line into the Markdown report, and workflow `model.train` nodes accept/emit `device`. Fallback uses the identical CPU MLP implementation: 120-epoch `[24,12]` MLP with requested `cuda` on this CPU-only host produced test R² 0.825759 / RMSE 0.593312 (same as v0.2.37 CPU).
- **Console (ML lab)**: overview gains `#ml-device-bar` device status; when no GPU is usable it shows an amber warning「GPU 不可用 · MLP 已自动降级为 CPU 训练」with the concrete reason, CPU core count and badge「GPU 不可用 · 降级 CPU」; train form gains「训练设备策略」select (auto / cpu / cuda / metal) with live hint (`请求 CUDA 不可用：…；训练将自动降级为 CPU…`), immediate warning toast on GPU-requested submit, `CPU 降级` / GPU badges in the run list, and a prominent detail warning box「GPU 不可用，已降级为 CPU 训练」plus requested → actual backend / CPU cores and device rows in 模型与超参数. MLP option renamed to「candle · 自动 GPU / CPU」; mobile 390×844 no horizontal overflow.
- **API**: OpenAPI **88 → 89 paths / 41 POST / 54 → 55 read** (`GET /api/v1/ml/device`); AUTH_READ_PATHS and `scripts/auth_probe_v2.py` extended to 55 read; OpenAPI raw **69,943 B** / gzip **11,996 B** (sha256 `4ba989e7a4cdefca01afad0021174b18b61fe0913d72433955e93879083cffee`).
- **Checks**: fmt / clippy `-D warnings` PASS; `cargo test --locked --workspace` **308 passed** (cli 3 / engine 8 / model 51 / service 245 / worker 1; +2 vs v0.2.37: `ml::tests::device_probe_and_adaptive_fallback_policy`, `api::tests::ml_device_probe_and_gpu_fallback_contract`, plus extended ML training test asserting `metrics.device`); `cargo audit` exit 0 (3 allowed unmaintained warnings); `web/build.py --check` PASS; `auth_probe_v2.py` PASS (`openapi_paths=89`, `post_operations=41`, `read_paths_checked=55`, `openapi_missing_read_paths=[]`); local Playwright 1600×1000 + 390×844 0 console/page errors / 0 bad HTTP (device bar fallback text, 4 device options, CUDA request fallback toast, completed run detail warning + `请求 cuda → 实际 CPU · 已降级 CPU`, run-list `CPU 降级` badge, mobile overflow 0) → `docs/cutover/ui-ml-gpu-v0.2.38.json`; public guest Playwright 0 errors (9 tabs, banner, device bar GPU-unavailable text, KPI `0 / 0/0 / 0 / 0`, 4 options) → `docs/cutover/public-v0.2.38-browser.json`.
- **GPU verification boundary**: this acceptance host is a 4-core Linux container without NVIDIA GPU, `nvidia-smi` or `nvcc` (device probe: `gpu_available=false`, `auto_backend=cpu`, `degraded=true`, `cpu_cores=4`, reason「未检测到可用的 GPU 加速设备（需要 NVIDIA CUDA GPU；当前为纯 CPU 构建）」). `cargo check --features ml-cuda` resolved optional CUDA/Metal deps into `Cargo.lock` (+212 lines) but stopped at `cudarc` build script because `nvcc --version` is absent; CUDA runtime and macOS Metal path were not executed on real GPU hardware in this environment — CPU detection/fallback/reporting is what was experimentally verified here.
- **Artifacts/version**: `0.2.38` synced `Cargo.toml`, `Cargo.lock` (5 aquapilot packages), `CITATION.cff` (2026-12-30), `metrics.rs` + tests; console `web/index.html` **3,665,192 B** (sha256 `915b8a28baf6114e38ee918f9539cd6f461b95182d76029ee44862f818ac87a7`, local gzip **1,640,260 B**, ETag `"915b8a28baf6114e38ee918f9539cd6f"`); release binary **38,184,656 B** (sha256 `03feafc1c62d469e3d518cde0200613eecdf050603f0ab459ecdd59ece91b008`).
- **Public deploy `sparrow-k5s`**: backup `data/pre-v0.2.38.sqlite` 876,544 B (600); remote binary sha matches local; unit `Description=AquaPilot v0.2.38 digital twin console` active; removed `.prev` and `pre-v0.2.37.sqlite`; `/api/health` `version=0.2.38` / ok / status ok / watchdog healthy; public gzip 1,640,260 B → decoded 3,665,192 B sha matches local, ETag `"915b8a28baf6114e38ee918f9539cd6f"`; public OpenAPI 89 paths / 41 POST / 55 read; public `GET /api/v1/ml/device` 200 (`gpu_available=false`, `cpu_cores=1`); public guest browser passed and screenshot `docs/screenshots/aquapilot-sparrow-v0.2.38-public.png`.
- **Boundary**: still no distributed/multi-GPU training, hyper-parameter search, K-fold CV, feature store/pipeline, drift monitoring/auto-retrain, ensembles, parallel DAG branch scheduling or workflow scheduler; production Cutover remains **NO-GO** (3 `PENDING_SITE_DATA` site-owner gates), real 24 h wall-clock soak still v0.3.0.

## [0.2.37] — 2026-12-29

- **ML lab + visual DAG workflow orchestration (new 9th console tab 「ML 实验室」).** Fills the previously missing model lifecycle: versioned datasets (`synthetic_plant` 120–5000 rows, `uci_public` 30-day set, `dataset`, `experiment`, `upload` CSV), SHA-256 content/split hashes, per-column quality stats (count/missing/mean/std/min/max/P95) and preview/download, train/val/test split preview (`chronological` or seeded `random`, default 0.70/0.15/0.15/42) with complete-case filtering; training runs (`POST /api/v1/ml/runs` 202) for **Ridge** and **Random Forest** via `smartcore 0.10.1` (serde artifacts) and **MLP neural network** via `candle-core/candle-nn 0.11.1` pure-Rust CPU (`Linear`+`Var`+`AdamW`, deterministic Kaiming init, configurable hidden layers/epochs/lr/L2), persisted metrics (train/val/test MAE, RMSE, R², MAPE%, max abs), MLP loss curve, permutation feature importance, test-row previews, Markdown report, prediction from stored artifacts, model registry grouped by `model_name` with idempotent champion promotion; workflow DAG store/validation/execution with 7 node types (`data.load`, `data.split`, `model.train`, `model.evaluate`, `control.gate`, `model.register`, `audit.log`), 3 built-in templates (`mlp_gated` 7 nodes, `ridge_baseline`, `forest_compare`), cycle/unknown-type/edge validation, topological background execution with per-node persisted output/error and fail-stop, default feature selection excluding target/`time_min`/sibling `effluent_*` leakage, and a Cytoscape.js visual editor (add/select/drag nodes, connect mode + Esc, node param forms, auto-layout, delete node/edge, save with version/409, validate, run, per-node results, run history). New `ml.rs` (2,404 lines) + `workflow.rs` (1,230 lines), 4 new SQLite tables (`ml_datasets`, `ml_runs`, `workflows`, `workflow_runs`).
- **API**: OpenAPI **73 → 88 paths / 34 → 41 POST / 43 → 54 read** (+15 paths: `/ml/datasets`, `/ml/datasets/{id}`, `/ml/datasets/{id}/csv`, `/ml/datasets/{id}/split`, `/ml/runs`, `/ml/runs/{id}`, `/ml/runs/{id}/report.md`, `/ml/runs/{id}/predict`, `/ml/runs/{id}/promote`, `/workflows/templates`, `/workflows`, `/workflows/{id}`, `/workflows/{id}/run`, `/workflow-runs`, `/workflow-runs/{id}`); error codes `ML_DATASET_NOT_FOUND`/`ML_RUN_NOT_FOUND`/`WORKFLOW_NOT_FOUND`/`WORKFLOW_RUN_NOT_FOUND` (404), `ML_RUN_NOT_READY` (409); read paths follow guest/viewer read-only, writes require operator+; `scripts/auth_probe_v2.py` extended to 54 read paths; OpenAPI raw **69,484 B** / gzip **11,864 B** (sha256 `54172f4c4c94411fbff80ca2eff2090a62b2ab65af0679bbfe014ea3e75fc926`).
- **Synthetic demo metrics (900 rows, seed 42, 13 non-effluent features, chronological 630/135/135; not real plant data)**: Ridge alpha 1.0 test MAE 0.5550 / RMSE 0.6453 / R² 0.7939; MLP [24,12] 200 epochs lr 0.01 L2 1e-4 test MAE 0.5207 / RMSE 0.5933 / R² 0.8258 (best, champion); Random Forest 48 trees depth 10 leaf 3 test MAE 0.6352 / RMSE 0.7725 / R² 0.7047. Workflow `mlp_gated` 7/7 nodes succeeded; `data.load` 900 rows / target `effluent_nh4` / 13 features, gate `rmse <= 3`, register champion `effluent_nh4-mlp`.
- **Checks**: fmt / clippy `-D warnings` PASS; `cargo test --locked --workspace` **306 passed** (cli 3 / engine 8 / model 51 / service 243 / worker 1; +7 vs v0.2.36: 4 ml unit, 2 workflow unit, 1 API end-to-end integration); `cargo audit` exit 0 (3 allowed unmaintained warnings); `web/build.py --check` PASS; `auth_probe_v2.py` PASS (`openapi_paths=88`, `post_operations=41`, `read_paths_checked=54`, `openapi_missing_read_paths=[]`, unauth read 401, viewer write 403, admin audit 403/200, legacy 404); local Playwright 1600×1000 + 390×844 acceptance 0 console/page errors, 0 bad HTTP (9 tabs visible, UCI UI create 30×6, split preview 630/135/135, UI MLP 80 epochs completes, predict OK, workflow edit/save v2/add/delete/validate/connect/Esc/run 7 nodes, mobile overflow 0) → `docs/cutover/ui-ml-lab-v0.2.37.json`.
- **Artifacts/version**: `0.2.37` synced `Cargo.toml`, `Cargo.lock` (5 aquapilot packages), `CITATION.cff`, `metrics.rs` + tests; console `web/index.html` **3,657,157 B** (sha256 `76c9b3baf01fee51cb01ea7a76e3d862dd48daf590f2258bf3fc3575e3fbc69c`, local gzip **1,637,422 B**, ETag `"76c9b3baf01fee51cb01ea7a76e3d862"`); release binary **38,038,736 B** (sha256 `be03dfc804e84b93575bf7ed5187b4a4746d26c4dc8385cbaaf0b4a8704a3abb`).
- **Public deploy `sparrow-k5s`**: pre-upgrade SQLite backup `data/pre-v0.2.37.sqlite` 819,200 B (600); remote binary sha matches local; unit `Description=AquaPilot v0.2.37 digital twin console` active; removed `.prev` and `pre-v0.2.36.sqlite`; `/api/health` `version=0.2.37` / ok / status ok / bearer+rbac / sqlite / watchdog fresh+healthy; public gzip console decodes to 3,657,157 B with matching sha256 and ETag `"76c9b3baf01fee51cb01ea7a76e3d862"`, `If-None-Match` → 304; public OpenAPI 88 paths / 41 POST / 11,864 B gzip; guest GET ML/workflow endpoints 200, guest POST 401; public guest browser 0 errors, 9 tabs visible, guest banner, ML KPIs 0, templates 3 / palette 7, create guarded by operator toast; screenshot `docs/screenshots/aquapilot-sparrow-v0.2.37-public.png`.
- **Boundary**: ML training is single-node CPU (Rust) + SQLite; no distributed/GPU training, hyper-parameter search, K-fold CV, feature store/engineering pipeline, drift monitor/auto-retrain, ensembles, parallel DAG branch scheduling, or workflow scheduler; synthetic dataset is demo-only; production Cutover remains **NO-GO** (3 site_owner gates `PENDING_SITE_DATA`), real 24 h wall-clock soak still v0.3.0.

## [0.2.36] — 2026-12-29

- **Fix: CSP-safe sample CSV parsing for the results trend chart.** The console CSP (`script-src 'self' 'unsafe-inline'`, no `unsafe-eval`) blocked `d3.csvParse(text, row => ...)` because d3-dsv builds its object row converter with `new Function()`; completed experiments showed a `采样加载失败：Evaluating a string as JavaScript violates ... 'unsafe-eval'` toast and an empty trend chart. `parseCsv()` now uses `d3.csvParseRows()` plus an explicit header-to-object loop (same BOM/blank/null/`minute` semantics, still offline d3-dsv 3.0.1); CSP is unchanged and not relaxed. Console `web/index.html` 3,537,922 B (sha256 `403ef89aa34e9c709206c0c9b84e217da9fda1390435ed56edf0c7cc2592696b`, gzip 1,609,288 B on the public edge, ETag `"403ef89aa34e9c709206c0c9b84e217d"`); release binary 32,571,576 B (sha256 `153f543c430dc017421c3fd392ca1d81ce144ca1ff93e561c0d49acf75a7b7f7`, mtime 2026-12-29 16:42:24 +0800); HTTP/OpenAPI unchanged **73 paths / 34 POST / 43 read**; version synced Cargo.toml, Cargo.lock (5 packages), CITATION.cff, metrics.rs + tests.
- **Checks**: fmt / clippy `-D warnings` PASS; `cargo test --locked --workspace` **299 passed** (cli 3 / engine 8 / model 51 / service 236 / worker 1); `cargo audit` exit 0 (2 allowed warnings); `web/build.py --check` PASS. New regression `scripts/ui_csv_csp_v2.js`: local `ui-csv-csp-v0.2.36.json` PASS 5/5 (chart SVG 856×230 / 2 paths, no unsafe-eval or load-failure toast, 0 console errors / bad HTTP) and public `public-v0.2.36-csv-csp.json` PASS 5/5 with demo account `live_98460294` on experiment `dff4e5b4-bbe7-44cb-a40f-fb83321d6be6`.
- **Public deploy `sparrow-k5s`**: backup `data/pre-v0.2.36.sqlite` 819,200 B (600); binary sha matches local; unit `Description=AquaPilot v0.2.36 digital twin console` active; removed `.prev` and `pre-v0.2.35.sqlite`; `/api/health` `version=0.2.36` / ok / status ok / bearer+rbac / sqlite / watchdog fresh+healthy; gzip response 1,609,288 B decoded 3,537,922 B sha matches local; ETag `"403ef89aa34e9c709206c0c9b84e217d"`; 304 / 0 B / 1.12 s.
- **Promo film (workflow-first recut)**: `aquapilot-promo-v0.2.36-workflow-1080p.mp4` — **163.0 s**, 1920×1080 @30fps, H.264 High + AAC 48 kHz stereo, 64,005,584 B (3.14 Mbps), sha256 `4e1a97218e1f9a1f8a5df2c36e66c202e54069ef52e075b95f3f0499311d11b6`, integrated loudness −15.9 LUFS (LRA 5.4 LU, TP −1.5 dBFS). Replaces the earlier 89 s 3D-led cut: the main line is the real industrial-simulation + AI-loop workflow, scrolling each page top-to-bottom (run experiment → results → process topology → batch studies → AI loop → state estimation → BSM benchmarks / industrial gateway → assets/ESD), with 3D only as a ~13.5 s auxiliary segment (ultra → impulse splash → reset to auto/low); Chinese narration, subtitles, chapter lower-third and progress bar.

## [0.2.35] — 2026-12-29

- **Real rigid-body physics (cannon-es 0.20.0, MIT, bundled offline) + tiered cinematic FX.** v0.2.34 and earlier had only procedural water/flocs/bubbles/parallax (`PHYS` was stats-only); v0.2.35 adds the first true physics engine.
- **Physics engine**: `vendor-cannon.js` **124,242 B** (gzip 36,138 B; `var CANNON`, MIT, `CANNON-LICENSE.txt`); per plant scene (`hero`/`topo`) world with gravity `(0,-9.82,0)`, `SAPBroadphase`, `GSSolver` 10 iterations, fixed step 1/60 s (max 2 substeps/frame); static colliders built from real pool geometry (rect: 4 walls + floor; cylinder/clarifier: 16-segment ring + floor; 5 reactors + clarifier = 6 pools); dynamic tracer buoy spheres r=0.105, mass 1, linearDamping 0.14, angularDamping 0.45, wall contact friction 0.03/restitution 0.32, buoy-buoy friction 0.02/restitution 0.46; buoyancy `1.72×g` × submersion + water drag (3.1 horizontal / 3.6 vertical × sub × mass) + angular damping; body target `clamp(round(12 × particleMul), 6, 36)` → low **12** / medium 15 / high **18** / ultra **24** / custom 6–30; out-of-bounds auto-respawn; only active visible scene steps. 12 seeded buoys settle to `|Δy| ≤ 0.057 m` after 2.5 s (154 steps, 12 splashes, 2 collisions).
- **Physics interactions**: double-click any reactor/clarifier drops one buoy into that pool; dialog buttons `投放浮球 +3` / `脉冲扰动` / `重置浮球`; impulse applies tangential + upward impulse (strength 0.3–2.5), camera kick, `physSurge` boosting water `uFlow`/mixer/bubble speed, and splash rings; water entry spawns expanding additive ring (0.85–1.2 s, max 28) + gravity droplets (0.62 s, max 18). Command palette adds 「投放示踪浮球」「物理脉冲扰动」. `window.AquaPhysics` API: `getState / drop / impulse / reset / simulate`, plus `window.__aquapilot3d.{fx, cannon}`; `PHYS` now reports engine/version/bodies/pools/collisions/drops/impulses/splashes/lastStepMs.
- **Advanced FX (auto by tier, manual checkbox override persisted as `fxOverride`; high/ultra on, custom when detail≥1.4 or AO≠off or AA=SMAA or bloomStrength≥0.22, low/medium off)**: custom `CINE_SHADER` `ShaderPass` after `OutputPass` and before FXAA/SMAA (radial chroma 0.0014, contrast 1.045, saturation 1.07, cool-shadow/warm-highlight split tone, vignette 0.34, grain 0.026; strength 0.86 high / 1.0 ultra); upgraded water shader `uFx` (fine vertex ripples, Fresnel 0.46, specular glints 5.5, caustics 0.10; 6 materials in hero); animated volumetric light beams `uFx`/`uTime` (rays, drift, motes; 3 beams in hero); colored PBR tracers + additive ring + glow halo; physics splash/camera/surge feedback. Pass order: Render → Bloom → SSAO/GTAO → Output → Cinematic → FXAA/SMAA.
- **UI**: `#render-fx` panel inside `#render-dialog` between live stats and advanced `<details>`: engine card (`cannon-es 0.20.0`, live `hero · 刚体 N/目标 · 池 6 · 碰撞 · 涟漪`), FX card (基础模式 / 已开启 + 效果清单), buttons + `电影化特效` checkbox + double-click hint; syncs on `aquapilot:render`/`aquapilot:renderstats`/`aquapilot:physics`; mobile 390×844 dialog 353 px wide / 19 px margins / internal scroll / physics panel reachable; low tier render ceiling unchanged from v0.2.34 (pixel 1–1.6, 1024 shadow, 8× aniso, detail/particles 1.0, no AO/AA, no 36 MP/adaptive guard) with 12 lightweight tracers — no longer claimed pixel-identical to v0.2.33.
- **Version/volume**: `0.2.35` synced Cargo.toml, Cargo.lock (5 packages), CITATION.cff, metrics.rs + tests, `scripts/cutover_gate_v3.py`, `scripts/rollback_drill.py`; HTTP/OpenAPI unchanged **73 paths / 34 POST / 43 read**. Console `3,378,684 → 3,537,472 B` (+158,788 B / +4.70%, sha256 `c144968e44f5cd67c3d29610f26aec4cf578c717d62b87373eff03d54fe1762e`, gzip 1,609,146 B / -54.51%, ETag `"c144968e44f5cd67c3d29610f26aec4c"`); release binary `32,252,344 → 32,567,864 B` (+315,520 B / +0.98%, sha256 `abde6523ef0f7fef3817c82a2d9d89c22fa00787ccc75008401e3647a30e35cd`, mtime 2026-12-29 14:05:47 +0800); OpenAPI raw 62,256 / gzip 10,835 B.
- **Checks**: fmt / clippy `-D warnings` PASS; `cargo test --locked --workspace` **299 passed** (cli 3 / engine 8 / model 51 / service 236 / worker 1); `cargo audit` exit 0 (2 allowed unmaintained warnings); `web/build.py --check` PASS; llvm-cov lines **84.54%** (45,047/53,284), functions **78.23%** (2,472/3,160), regions **84.67%** (38,703/45,713); doctor local ok=true/warn, doctor gateway ok=true/warn (gateway pass schema_valid modbus); auth/accounts/compression/local-model/rollback PASS (local exp `cb57ebe3-e932-4415-b788-32e2995a4375` succeeded; rollback exp `ca204ec4-f94f-44f3-bdeb-8ff691d646d5`, backup 299,008 B, restore succeeded); coverage 11/11 (12.646 s); journeys 5/5 (2.061 s); soak smoke 60.02 s 30/30 succeeded (p50 1.963 / p95 2.317 ms, RSS 16,380 KiB / FD 14); accelerated-equivalent soak `docs/soak-accelerated-v0.2.35.json` 58.797 s, 24/24 batches, 369/360 cycles (p50 1,813.38 / p95 2,266.31 ms), 24/24 estimation, 281 mock LLM, 30 experiments (12 accepted / 18 queue_full; 10 cancelled / 2 succeeded), 4 faults ×3/3, 3 restarts, RSS 31,928 KiB / FD 14, `equivalent_24h=true`, `completed_24h=false`; auto-gate developer **5/5 PASS**, site_owner **0/3 PENDING_SITE_DATA**, **NO-GO**, standards 7 aligned / 6 partial / 5 gap; SQLite bench normal p50 0.428 ms / 1781.0 RPS, full 1.479 ms (3.46×) / 1672.6 RPS, extra 1.294 ms (3.02×) / 1812.7 RPS, 0 errors.
- **Browser acceptance**: `ui-physics-fx-v0.2.35.json` **PASS 11/11** (0 error/bad HTTP): low 12 bodies / 6 pools / maxDy 0.0573 m / 2 collisions; dialog engine/stats/buttons ok; drop +3 → 15; impulse impulses 1 / splashes 27 / ripples 15 / camKick 0.55; double-click 15→16; high 18 bodies + SSAO+FXAA+cinematic pass + 6/6 water uFx + 3/3 beams; checkbox override off/on clean; ultra 24 bodies + GTAO+SMAA+shadow 4096+detail 1.8; topology scene 24 bodies / 6 pools; reset auto low 12 bodies cinematic off; mobile dialog 353 px + impulse 24 splashes / 12 ripples. `ui-render-quality-v0.2.35.json` **PASS 8/8** (verts low 58,834 / custom 1.25× 80,286 / high 1.5× 106,259 / ultra 2.0× 2444×956 145,734; 8 tabs rebuild; persist medium; reset auto; mobile 353 px). `ui-acceptance-v0.2.35.json` PASS (desktop+mobile 8 tabs, 0 errors, features all true); `ui-accounts-audit-v0.2.35.json` PASS (`e2e_24765556`).
- **Public deploy `sparrow-k5s`**: backup `data/pre-v0.2.35.sqlite` 786,432 B (600); binary sha matches local; unit `Description=AquaPilot v0.2.35 digital twin console` active; removed `.prev` and `pre-v0.2.34.sqlite`; public health 0.2.35 ok/status ok/bearer+rbac/sqlite/watchdog fresh+healthy; gzip 1,609,146 B → decoded 3,537,472 sha matches local; ETag `"c144968e44f5cd67c3d29610f26aec4c"`; 304 / 0 B / 0.80 s; OpenAPI gzip 10,835 / 62,256 B / 73 paths; first full download ~57 s. `public-v0.2.35-browser-acceptance.json` PASS (0 errors/bad HTTP): guest read-only + v0.2.35 + light; physics cannon-es 0.20.0 / hero 12 bodies / 6 pools / simulate(2.0) maxDy 0.039 m; dialog physics `hero · 刚体 12/12 · 池 6` + 自动→低 1262×478×1.00 + impulse 24 splashes / 12 ripples; graph 32 nodes / 35 edges / 7 knowledge-strategies; demo `live_98460294` login → 10 min ASM2d「物理引擎版公网验收」`dff4e5b4-bbe7-44cb-a40f-fb83321d6be6` 已完成 → logout guest restored; screenshot `aquapilot-sparrow-v0.2.35-public.png`.
- **Boundary**: production Cutover still **NO-GO** (3 site_owner gates PENDING_SITE_DATA); real 24 h wall-clock soak still v0.3.0 (`completed_24h=false`); acceptance browsers use SwiftShader software WebGL so auto lands low, high/ultra manually exercised; real discrete-GPU FPS not measured; cannon-es is the 3D visualization/interaction physics layer, not CFD/structural physics and does not alter Rust process-model numerics.

## [0.2.34] — 2026-12-29

- **GPU adaptive render quality ladder (low → ultra) + official Three.js r160 post passes.**
- **Presets**: `auto` / `low` / `medium` / `high` / `ultra` / `custom`; **low is byte-for-byte the v0.2.33 ceiling** (`clamp(dpr,1,1.6)`, 1024 shadow / 24-frame refresh, 8× anisotropy, 1.0× geometry/particles, no AO/AA, bloom 0.16/0.36/0.92, no 36 MP cap, no adaptive guard). `medium`: up to 2× DPR, 2048 shadow/12 frames, 1.25× geometry/particles, FXAA, 0.18/0.40/0.92 bloom. `high`: 1.5× DPR (1.25–3× cap), 2048 shadow/6 frames, 12× anisotropy, 1.5× geometry/particles, 16-sample SSAO, FXAA, 0.26/0.50/0.90 bloom, 1.2× env / 1.10 exposure. `ultra`: 2× DPR (1.5–3.5× cap), 4096 shadow/2 frames, 16× anisotropy, 1.8× geometry / 2× particles, GTAO + SMAA, 0.32/0.58/0.88 bloom, 1.35× env / 1.12 exposure. `custom`: 14 controls (pixel scale 0.5–3.0, PR floor/ceiling, adaptive guard, detail 1–2×, particles 0.5–2.5×, anisotropy 1–16×, shadow map 1024/2048/4096 + refresh 24/12/6/2, AO off/SSAO/GTAO, AA off/FXAA/SMAA, bloom strength/radius/threshold, env 0.4–1.8, exposure 0.7–1.5).
- **GPU auto-detect**: `WEBGL_debug_renderer_info` + WebGL caps: SwiftShader/llvmpipe/software/mobile/WebGL1 → low; hardware integrated → medium; discrete → high; high-end discrete (RTX / RX 6xxx–7xxx / Apple M2+ / Quadro, or deviceMemory ≥ 8 GB & maxTexture ≥ 8192) → ultra. Hard caps: PR ≤ 4.0, non-low internal buffer ≤ 36 MP, shadow clamped to `MAX_TEXTURE_SIZE`, anisotropy clamped to hardware max; SSAO/GTAO/FXAA/SMAA require WebGL2.
- **Frame-rate guard**: medium/high/ultra/custom (not low) sample real FPS every 0.7 s; <24 FPS for ~1.4 s → internal resolution factor −0.10 (floor 0.55); >50 FPS for ~5 s → +0.05 recovery; shown live in the dialog.
- **Offline vendor**: replaced Three.js r160 bundle (681,976 B) with a full Three.js r160 + official `SSAOPass / GTAOPass / SMAAPass / ShaderPass / FXAAShader / EffectComposer / RenderPass / UnrealBloomPass / OutputPass` bundle (**793,044 B**, gzip 223,957 B; +111,068 B), MIT (`THREE-LICENSE.txt` updated). Pass order Render → Bloom → AO → Output → AA; AO pass excludes transparent/additive/colorWrite=false/Sprite/Points/Line geometry (`hideTransparencyForAo`) so glass/water/light shafts don't pollute SSAO/GTAO.
- **Geometry, particles, textures, materials**: `qseg/qpart` scale every cylinder/sphere/torus/tube/circle/cone/icosahedron and static tank/floor/water meshes + dust counts; hero vertices 53,890 (low) → 73,194 (1.25×) → 92,327 (1.5×) → 120,534 (1.8×). Geometry/particle changes dispose old scene geometry, preserve orbit, rebuild active scene and lazily rebuild the other 7 tabs; anisotropy applied to all loaded textures; envMapIntensity scaled from stored base; exposure; dynamic shadows disposed/resized on change.
- **UI**: right-side `◈ 画质` FAB (`#render-open`, above back-to-top) + `#render-dialog`: GPU diagnostics card, software-renderer warning, 5 preset cards, live preset/resolution/FPS/Draw+triangle stats, `<details>` 14-control advanced panel, Reset to auto; quick command palette entry 「渲染与画质设置」; persisted in `localStorage["aquapilot-render-quality-v1"]`. Mobile 390×844 dialog 353 px wide, no document overflow, internal scroll.
- **Version/contract**: `0.2.34` in `rust-v2/Cargo.toml`, `Cargo.lock` (5 packages), `CITATION.cff`, `metrics.rs` + test, `scripts/cutover_gate_v3.py`, `scripts/rollback_drill.py`, API UI static assertions; HTTP/OpenAPI unchanged (**73 paths / 34 POST / 43 read**). Console `3,216,537 → 3,378,684 B` (+162,147 B / +5.04%, sha256 `e88ca0e57600fe65fd9d56fe504edf08cdd829d524b6f0372e23f0d3794da979`, gzip 1,561,286 B / -53.79%, ETag `"e88ca0e57600fe65fd9d56fe504edf08"`); release binary `31,928,248 → 32,252,344 B` (+324,096 B / +1.02%, sha256 `bb2b581efb6ed13d6e427d28a68873cd837b69f3eef967bf79b38f0e2e75c3e2`, mtime 2026-12-29 12:12:31 +0800).
- **Checks**: `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **299 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 236 / worker 1); `cargo audit` exit 0 (2 allowed unmaintained warnings chrono/rustls-pemfile; MQTT rustls-webpki exceptions unchanged); `web/build.py --check` PASS (3,378,684 B); llvm-cov lines 84.53% (45,018/53,256), functions 78.23% (2,472/3,160), regions 84.66% (38,688/45,699).
- **Evidence**: `docs/cutover/doctor-v0.2.34.json` / `doctor-v0.2.34-gateway.json` (gateway pass, schema_valid=true, modbus adapter); auth/accounts/compression/local-model/rollback PASS (local model exp `af8c8ddf-b639-45c2-ae5c-41046294aff1` succeeded; rollback exp `d265f9a1-5d24-4199-9923-f1c8ce26a36b`, backup 299,008 B, restored succeeded); `http-compression-probe` PASS (3,378,684 → 1,561,286 B, -53.79%, 304/0 B, OpenAPI 62,256 → 10,835 B); coverage 11/11 (15.971 s); journeys 5/5 (4.828 s); soak smoke 60.091 s 30/30 succeeded (RSS 14,716 KiB, FD 14); accelerated-equivalent soak `docs/soak-accelerated-v0.2.34.json` 64.633 s, 33/33 cycles (p50 2,101.00 / p95 2,269.26 ms), 24/24 estimation, 281 mock LLM requests, 30 experiments (12 accepted / 18 queue_full; 11 cancelled / 1 succeeded), 4 fault classes × 3/3 verified, 3 restarts, RSS 28,188 KiB, FD 14, `equivalent_24h=true`, `completed_24h=false`; auto-gate developer **5/5 PASS**, site_owner **0/3 PENDING_SITE_DATA**, verdict **NO-GO**, standards aligned 7 / partial 6 / gap 5; SQLite bench normal p50 0.755 ms / p95 1.282 ms / 1167.3 RPS, full 2.419 ms (3.20×) / 3.216 / 1232.8 RPS, extra 2.163 ms (2.86×) / 2.444 / 1145.6 RPS, 0 errors.
- **Browser acceptance**: extended `ui-acceptance-v0.2.34.json` PASS (desktop 1600×950 + mobile 390×844, 8/8 tabs, 0 errors; new `renderQuality` true); `ui-render-quality-v0.2.34.json` PASS 8/8 checks, 0 errors / 0 bad HTTP (low auto→low PR 1.00 / shadow 1024 / detail 1.0 / 53,890 verts; custom detail 1.25→73,194 verts; high SSAO+FXAA shadow 2048 PR 1.50 1833×717 92,327 verts; ultra GTAO+SMAA shadow 4096 aniso 16 PR 2.00 2444×956 120,534 verts FAB 「极致」; all 8 tabs rebuild; persistence medium across reload; reset auto; mobile dialog 353 px / 19 px margins / no overflow); `ui-accounts-audit-v0.2.34.json` PASS (username `e2e_18507933`, 0 errors / 0 bad HTTP).
- **Public deploy on PC Place `sparrow-k5s`**: backup `pre-v0.2.34.sqlite` (761,856 B, 600); removed `.prev` and `pre-v0.2.33.sqlite`; unit `Description=AquaPilot v0.2.34 digital twin console` active; public health `0.2.34` ok/status ok/bearer+rbac/sqlite/watchdog fresh+healthy; gzip 1,561,286 B decoded sha256 matches local; ETag `"e88ca0e57600fe65fd9d56fe504edf08"`; `If-None-Match` 304/0 B/1.82 s; OpenAPI gzip 10,835 / 62,256 B / 73 paths; `public-v0.2.34-browser-acceptance.json` PASS (0 errors/bad HTTP): guest read-only + render dialog (SwiftShader auto→low, 5 presets, live 1262×478×1.00, warning visible), command palette「画质」hit, graph 32 nodes / 35 edges / 16 knowledge; `live_98460294` login → 10 min ASM2d「GPU画质版公网验收」`004a18ee-4279-4d84-8d2c-3e8269148e98` `已完成`, copy buttons enabled → backfill scanned 16 experiments/1 cycle, inserted 1, skipped 16 (audit #34) → graph 32 nodes / 35 edges / 16 knowledge → logout guest restored.
- **Boundary**: production Cutover remains **NO-GO** (3 site_owner gates `PENDING_SITE_DATA`); real 24 h wall-clock soak still v0.3.0 (`completed_24h=false`); acceptance environments are SwiftShader software WebGL, so `auto` lands on low by design — high/ultra pass chains were exercised manually there, real discrete-GPU frame rates remain for the user's GPU browser.

## [0.2.33] — 2026-12-29

### Daylight industrial console, Cytoscape.js knowledge graph, tiered navigation and quick tools

- **Daylight industrial theme + 3D scenes**: default UI moves from the dark ABYSS override to a light steel-gray canvas, white cards, dark-slate text and low-saturation teal/blue/amber accents; all legacy dark components (topbar, buttons, inputs, status pills, metrics, alarms, AI task plan, topology/reactor/clarifier, estimation, benchmarks, calibration, industrial safety/assets/gateway, dialogs, toasts) are overridden. `scene3d.js` switches WebGL clear/background/fog to light blue-gray, studio lighting to daylight white/soft fill, PBR materials brighter, bloom/glow/light-shafts softened, and stops overriding scenes with the night panorama (`#abyss-bg` hidden and `initBackground()` returns early).
- **Offline Cytoscape.js 3.33.1 knowledge graph**: vendored minified 434,037 B (MIT, `CYTOSCAPE-LICENSE.txt`) and registered in `web/build.py` + template. Graph nodes come from current plant/topology config, real experiment effluent KPIs, `/api/v1/knowledge?limit=40`, `/api/v1/strategies?limit=8` and latest AI cycle detail — no fabricated values. Nodes cover influent → reactors → clarifier/tertiary → effluent, aeration/PAC controls, COD/NH4-N/TN/TP/SS KPIs, eight AI stages, knowledge hub with up to 7 entries and accepted strategy candidates; keyword edges link knowledge to related process/control/KPI nodes. Node detail panel shows role, principle, live values, notes and action buttons (locate in topology, open results, AI replay/lab, refresh graph). Toolbar: filter chips, search highlight, quick-locate node select, fit, cose auto-layout, 2× PNG export and refresh; mobile defaults to whole-graph overview and zooms to 0.82 when a node is selected.
- **Tiered sub-navigation + folded advanced AI fields**: AI tab split into 知识图谱 / 任务与启动 / 优化与自动实验 / 闭环回放 (with counts); industrial into 现场安全 / 资产运维 / 网关与连接 (with live policy/asset/adapter badges); benchmark into 基准对照 / 数据体检 / 自动标定 (with pass/dataset/job badges). AI launch form keeps 5 common fields and folds aeration cap, fault injection, scenario, MPC and field policy/fault into `<details class="advanced-box">` with all original input IDs preserved.
- **Quick tools**: `⌘K` topbar button / `Ctrl/⌘+K` command palette (8 tabs, 10 subviews, refresh, compact mode, back-to-top, copy summary/ID, API docs, shortcuts), `1`–`8` tab shortcuts outside inputs, experiment `复制 ID` / `复制摘要`, compact mode persisted in localStorage, floating back-to-top, mobile graph quick-locate and touch-friendly 2×2 graph action buttons.
- **Version/size**: bumped `0.2.33` in workspace `Cargo.toml`, `Cargo.lock` (5 packages), `CITATION.cff`, `metrics.rs` tests, `scripts/cutover_gate_v3.py` and `scripts/rollback_drill.py` defaults; HTTP/OpenAPI unchanged (**73 paths / 34 POST / 43 read**). Console `2,673,530 → 3,216,537 B` (+543,007 B / +20.31%), gzip `1,332,655 → 1,499,139 B` (-53.39% vs raw), ETag `"0e92cd2755104f026337a6cbb50037c4"`; release binary `30,838,328 → 31,928,248 B` (+1,089,920 B / +3.53%).

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **299 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 236 / worker 1); `web/build.py --check` PASS (3,216,537 B); `cargo audit` exit 0 (2 allowed unmaintained warnings; MQTT `rustls-webpki` exceptions unchanged).
- llvm-cov: lines **84.65%** (38,669/45,680), functions **78.23%** (2,472/3,160), regions **84.52%** (44,980/53,218).
- Release binary: `31,928,248` bytes, mtime `2026-12-29 10:58:20 +0800`, sha256 `26d77bf4105edfab5795e1ca4a0772e98f6515e7df84e3c4cdcfdca7e14de727`, health `0.2.33`.
- Doctor (fresh initialized DB, 23 tables): database/sqlite_durability/ai/gateway pass, local auth disabled warn; gateway config schema valid.
- Probes: auth PASS (73 paths / 34 POST / 43 read, metrics contains 0.2.33); accounts PASS (guest read-only/write 401, register 201 operator, duplicate 409, wrong password 401, logout current session only, registration disabled 403); compression PASS (3,216,537 → 1,499,139 B, -53.39%, 304/0 B, OpenAPI 62,256 → 10,837 B); local-model E2E PASS (experiment `b367ad08-397b-4c9c-aac2-0d84f4ecfe14` succeeded, local `qwen2.5:7b`, degraded=false); rollback drill PASS (experiment `a015c878-fc87-44b4-b1d4-24d94bbbb069`, backup 299,008 B, restored succeeded).
- Coverage matrix 11/11 (11.377 s); journeys 5/5 (3.137 s); soak smoke 60.032 s, 30/30 submitted accepted & succeeded, 0 failures, max RSS 14,336 KiB / max FD 14 (release binary).
- Accelerated-equivalent soak 50.208 s: 33/33 decision runs (15 cycles each, p50 1,561.91 ms / p95 2,265.24 ms), 0 request/health failures, 281 mock LLM requests, 30 experiment submissions (12 accepted / 18 queue_full 429), 4 faults × 3/3 verified, 3 restarts, max RSS 28,192 KiB / max FD 14, `completed_24h=false`; cutover gate developer **5/5 PASS**, site_owner 0/3 `PENDING_SITE_DATA`, verdict **NO-GO**, standards ledger aligned 7 / partial 6 / gap 5.
- SQLite durability benchmark: normal p50 0.349 ms / p95 0.520 ms / read 1956.1 RPS; full p50 2.765 ms (7.92×) / p95 3.588 / read 1898.3 RPS; extra p50 2.880 ms (8.25×) / p95 3.734 / read 2080.4 RPS; 0 write/read errors.
- Extended UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors, 0 overflow; lightTheme, graphLoaded, graphInteractions, 10 subviews, commandPalette, advancedFold, quickTools all true); accounts browser audit PASS (username `e2e_13385177`: guest read-only, register auto-login, 10 min ASM2d `已完成`, logout, wrong-password inline error, email login, mobile dialog 353/390; 0 console/bad HTTP errors, 1 expected 401).
- Public deploy on PC Place `sparrow-k5s` verified: health `0.2.33` `ok=true`; gzip 1,499,139 B decompressed sha256 `0e92cd2755104f026337a6cbb50037c435f803f34b57b30ab6948121f2c0e337` matches local `web/index.html`; ETag `"0e92cd2755104f026337a6cbb50037c4"`; `If-None-Match` → 304 / 0 B / 0.95 s; public browser acceptance PASS (`public-v0.2.33-browser-acceptance.json`): guest read-only + 32-node/7-knowledge graph + command palette, demo account `live_98460294` login → run 10 min ASM2d `亮色图谱版公网验收` (`22856b58-3082-4ca6-acc8-560c59621aaa`) `已完成` → knowledge backfill (scanned 14 experiments/1 cycle, inserted 1) → graph 32 nodes/35 edges/7 knowledge entries → logout guest, 0 console/HTTP errors; also fixed guest AI-tab 401 by guarding operator-only plan preview; `pre-v0.2.33.sqlite` (688,128 B, 600) retained, old `.prev` / `pre-v0.2.32.sqlite` cleaned.

## [0.2.32] — 2026-12-29

### Ecosystem & robustness IV: ChaCha12 normal noise, streaming LLM JSON, `mime` Content-Type and offline `d3-dsv`

- **Sensor-noise simulation (`estimation.rs`)**: removed the custom 64-bit LCG + Box-Muller implementation; added `NoiseSource` backed by `rand 0.10` `StdRng` (ChaCha12) seeded via `SeedableRng::seed_from_u64` and `rand_distr 0.6` `Normal<f64>` (Ziggurat). Same request seed remains reproducible; the noise stream is now statistically sound. New test `seeded_noise_is_reproducible_and_standard_normal` checks bit-identical repeats, different seeds and 20k-sample mean/variance; existing six estimation tests pass.
- **LLM choice extraction (`automation.rs`)**: `parse_llm_choice` now scans each `{` with `serde_json::Deserializer::from_str(...).into_iter::<Value>()` and takes the first complete JSON value instead of slicing first-`{`..last-`}`. Handles code fences, prose braces, earlier invalid snippets and trailing braces; test extended accordingly.
- **Content-Type validation (`api.rs`)**: replaced manual `split(';')`/lowercase with `mime::Mime` parsing (direct `mime = "0.3"`, already in axum's tree); charset parameters accepted, `application/jsonx` rejected.
- **Console CSV parser (`web/src/app.js`, `vendor-d3-dsv.js`, `build.py`, `index.template.html`)**: vendored offline `d3-dsv 3.0.1` minified (3,401 B, ISC, `D3-DSV-LICENSE.txt`) and replaced naive comma/newline splitting with `d3.csvParse`, stripping BOM and converting numeric columns. Console `2,670,127 → 2,673,530 B` (+3,403 B); gzip `1,330,606 → 1,332,655 B`; ETag `"2785fab1421d2167498c08306df35b86"`.
- **Kept after review**: calibration LM/EKF core, hand-drawn single-series SVG chart, MQTT matcher, Markdown escaping, Prometheus text output.
- **Version**: bumped `0.2.32` in workspace `Cargo.toml`, `Cargo.lock`, `CITATION.cff`, `metrics.rs`, `scripts/cutover_gate_v3.py`, `scripts/rollback_drill.py`; HTTP/OpenAPI unchanged (**73 paths / 34 POST / 43 read**). Release binary `30,823,992 → 30,838,328 B` (+14,336 B, +0.0465%).

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **299 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 236 / worker 1); `web/build.py --check` PASS (2,673,530 B); `cargo audit` exit 0 (2 allowed unmaintained warnings; MQTT `rustls-webpki` exceptions unchanged).
- llvm-cov: lines **84.65%** (38,650/45,661), functions **78.23%** (2,472/3,160), regions **84.51%** (44,931/53,169).
- Release binary: `30,838,328` bytes, mtime `2026-12-29 09:14:28.469124000 +0800`, sha256 `40dba9f51fe9b9542d29a4df82016b19663933df461820c7e8e395bc788edf3d`, health `0.2.32`.
- Doctor (fresh DB, 23 tables): database/sqlite_durability/ai/gateway pass, local auth disabled warn; gateway config schema valid.
- Probes: auth PASS (73 paths / 34 POST / 43 read, metrics contains 0.2.32); accounts PASS (guest read-only, register 201 operator, duplicate 409, wrong password 401, logout current session only, registration disabled 403); compression PASS (2,673,530 → 1,332,655 B, -50.15%, 304/0 B, OpenAPI 62,256 → 10,835 B); local-model E2E PASS (experiment `4b03c6fe-897f-4caf-9fd4-36292042229b` succeeded, local `qwen2.5:7b`, degraded=false); rollback drill PASS (experiment `2342bb11-9ef6-4159-b1c3-5a80b6433568`, backup 299,008 B, restored succeeded).
- Coverage matrix 11/11 (11.371 s); journeys 5/5 (1.859 s); soak smoke 60.032 s, 30/30 submitted accepted & succeeded, 0 failures, max RSS 14,208 KiB / max FD 14.
- Accelerated-equivalent soak 47.391 s: 24/24 batches, 369/360 cycles, 33/33 runs, 24/24 estimation, 30 submissions (12 accepted / 18 queue_full 429, 0 failures), 4 faults × 3/3 verified, 3 restarts, max RSS 24,900 KiB / max FD 14, `completed_24h=false`; cutover gate developer **5/5 PASS**, site_owner 0/3 `PENDING_SITE_DATA`, verdict **NO-GO**, standards ledger aligned 7 / partial 6 / gap 5.
- SQLite durability benchmark: normal p50 0.415 ms / p95 0.568 ms / read 1893.9 RPS; full p50 2.676 ms (6.45×) / p95 3.529 / read 2163.7 RPS; extra p50 2.226 ms (5.36×) / p95 3.531 / read 1947.1 RPS; 0 write/read errors.
- UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors, 0 overflow; `v2-ui-v0.2.32-{desktop,mobile}-default-rules.png`); accounts browser audit PASS (username `e2e_07301261`: guest read-only, register auto-login, 10 min ASM2d `已完成`, logout, wrong-password inline error, email login, mobile dialog 353/390; 0 console/bad HTTP errors, 1 expected 401).
- Public deploy on PC Place `sparrow-k5s` verified: health `0.2.32` `ok=true`; gzip 1,332,655 B decompressed sha256 `2785fab1421d2167498c08306df35b86688193c4444bd087e00f655be338003d` matches local `web/index.html`; ETag `"2785fab1421d2167498c08306df35b86"`; `If-None-Match` → 304 / 0 B / 0.93 s; public browser login → run 10 min ASM2d `生态稳健版公网验收` → `已完成` → logout passed with 0 console/HTTP errors (`public-v0.2.32-browser-acceptance.json`); `pre-v0.2.32.sqlite` (364,544 B, 600) retained, old `.prev` / `pre-v0.2.31.sqlite` cleaned.

## [0.2.31] — 2026-12-29 — 2026-12-29

### Ecosystem replacements III: `json-patch` merge, `rand_core` OsRng salts/tokens, `uuid` MCP IDs and Clarabel `CscMatrix::from`

- **Study config merge (`study.rs`)**: removed handwritten recursive `merge_patch` (~20 lines); `config_patch` now calls `json_patch::merge` from `json-patch 6.0.0` (`default-features = false`, RFC 7396). Extended existing test with non-object replacement. Adds `json-patch` + `jsonptr` lock entries.
- **Password salt + session token (`accounts.rs`)**: Argon2 salt now `SaltString::generate(&mut OsRng)` (direct `rand_core 0.6` + `getrandom`) instead of `SaltString::encode_b64(Uuid::new_v4().as_bytes())`; session tokens now take 32 bytes from `OsRng.fill_bytes` → hex (`aqs_...`, 256 bits entropy) instead of concatenating two UUIDv4 values. Test asserts two hashes of the same password differ and both verify.
- **CLI MCP request IDs (`aquapilot-cli/src/mcp.rs`)**: replaced `uuid_like()` (UNIX nanosecond hex) with `uuid::Uuid::new_v4()`; added direct `uuid = { version = "1", features = ["v4"] }` to the CLI crate (crate already in lock via service).
- **MPC CSC assembly (`mpc.rs`)**: replaced hand-built `colptr/rowval/nzval` loops in `dense_rows_to_csc` / `dense_matrix_to_csc` with Clarabel's `CscMatrix::from(rows)`; all 4 MPC tests pass.
- **Kept after review**: MQTT matcher (spec edge cases + `rumqttc::matches` `$SYS`/non-ASCII issues), Markdown escaping, Prometheus text export, local endpoint classification; calibration LM stays on nalgebra-wrapped domain code to preserve numeric parity.
- **Version**: bumped `0.2.31` in workspace `Cargo.toml`, `Cargo.lock`, `CITATION.cff`, `metrics.rs`, `scripts/cutover_gate_v3.py`, `scripts/rollback_drill.py`; front end unchanged (2,670,127 B); HTTP/OpenAPI still **73 paths / 34 POST / 43 read**. Release binary `30,749,104 → 30,823,992 B` (+74,888 B, +0.244%).

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **298 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 235 / worker 1); `web/build.py --check` PASS; `cargo audit` exit 0 (2 allowed unmaintained warnings; MQTT `rustls-webpki` exceptions unchanged).
- llvm-cov: lines **84.63%** (38,630/45,645), functions **78.19%** (2,473/3,163), regions **84.49%** (44,904/53,147).
- Release binary: `30,823,992` bytes, mtime `2026-12-29 08:44:19.388879000 +0800`, sha256 `0d2c3b2f0310ae86950c40cf41f6ad3c018f2e06680cae7f7170c7334d51e983`, health `0.2.31`.
- Doctor (fresh DB, 23 tables): database/sqlite_durability/ai/gateway pass, local auth disabled warn; gateway config schema valid.
- Probes: auth PASS (73 paths / 34 POST / 43 read, metrics contains 0.2.31); accounts PASS (guest read-only, register 201 operator, duplicate 409, wrong password 401, logout current session only, registration disabled 403); compression PASS (2,670,127 → 1,330,606 B, -50.17%, 304/0 B, OpenAPI 62,256 → 10,835 B); local-model E2E PASS (experiment `8e1da78c-e464-4bee-9ca9-ac338e43bf41` succeeded, local `qwen2.5:7b`, degraded=false); rollback drill PASS (experiment `a464fc43-713b-4d28-9a55-fd9e80514df7`, backup 299,008 B, restored succeeded).
- Coverage matrix 11/11 (11.358 s); journeys 5/5 (1.658 s); soak smoke 60.032 s, 30/30 submitted accepted & succeeded, 0 failures, max RSS 14,592 KiB / max FD 14.
- Accelerated-equivalent soak 44.492 s: 24/24 batches, 369/360 cycles, 33/33 runs, 24/24 estimation, 30 submissions (12 accepted / 18 queue_full 429, 0 failures), 4 faults × 3/3 verified, 3 restarts, max RSS 28,696 KiB / max FD 14, `completed_24h=false`; cutover gate developer **5/5 PASS**, site_owner 0/3 `PENDING_SITE_DATA`, verdict **NO-GO**, standards ledger aligned 7 / partial 6 / gap 5.
- SQLite durability benchmark: normal p50 0.323 ms / p95 0.481 ms / read 2314.6 RPS; full p50 2.370 ms (7.34×) / p95 3.085 / read 1965.3 RPS; extra p50 2.406 ms (7.45×) / p95 2.857 / read 1945.2 RPS; 0 write/read errors.
- UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors, 0 overflow; `v2-ui-v0.2.31-{desktop,mobile}-default-rules.png`); accounts browser audit PASS (username `e2e_05502141`: guest read-only, register auto-login, 10 min ASM2d `已完成`, logout, wrong-password inline error, email login, mobile dialog 353/390; 0 console/bad HTTP errors, 1 expected 401).
- Public deploy on PC Place `sparrow-k5s` verified: health `0.2.31` `ok=true`; gzip 1,330,606 B decompressed sha256 matches local `web/index.html`; ETag `"659b005139f5bf696d62e60aa65cc914"`; `If-None-Match` → 304 / 0 B / 1.04 s; public browser login → run 10 min ASM2d `生态替换版公网验收` → `已完成` → logout passed with 0 console/HTTP errors (`public-v0.2.31-browser-acceptance.json`); `pre-v0.2.31.sqlite` (352,256 B, 600) retained, old `.prev` / `pre-v0.2.30.sqlite` cleaned.

## [0.2.30] — 2026-12-29 — 2026-12-29

### Deep audit & safety hardening: RFC 4180 CSV, MQTT wildcards, worker heartbeat, live rollback values, spare-part cap and safe `rustix` file APIs

- **CSV multiline import (`data.rs`)**: replaced line pre-splitting (`lines()` + blank/comment filter + `join`) with `csv::ReaderBuilder::comment(Some(b'#'))` plus post-parse blank-line skipping. RFC 4180 quoted fields containing embedded newlines now survive unchanged; multi-column all-empty rows remain visible to schema/QC. New test `csv_crate_keeps_embedded_newlines_in_quoted_fields`.
- **MQTT topic matching (`industrial.rs`)**: kept the byte-safe handwritten matcher (avoiding `rumqttc::matches` rejecting every `$SYS` topic and its non-ASCII slicing) and fixed MQTT 3.1.1/5 semantics: `a/#` matches parent `a` (zero or more levels), `+` matches one level including an empty level, `#` must be last, and filters starting with `#`/`+` never match `$` system topics. New regression test covers all cases.
- **Long-model worker heartbeat (`worker.rs`, `store.rs`, `watchdog.rs`)**: added `Store::touch_running(id)` and called it at most every 5 s from the worker's cancel-check callback. ADM1, sludge-line and coupled-loop runs now keep `experiments.updated_at` fresh during long single-step simulations, so `/api/health` no longer reports a false stale-watchdog degradation. New watchdog test proves stale → healthy after `touch_running`.
- **Manual-confirm rollback safety (`field.rs`)**: confirmation revalidation now records the live `point.value` at confirmation time as the rollback target instead of the proposal-time `previous_point_value`; duplicate `point_id` commands in one pending confirmation are rejected fail-closed. New test verifies a stale proposal previous value (99.0) is ignored in favor of the live value and duplicate targets are rejected.
- **Maintenance order spare-part cap (`assets.rs`)**: after merging duplicate part lines, the merged quantity is re-validated finite and `<= 1_000_000`; over-cap batches return 422 and leave the order open and stock untouched. Regression assertion added to spare-part tests.
- **Backup temp files (`store.rs`)**: backup temp names now use a UUIDv4 suffix instead of `pid + unix second`, eliminating same-second concurrent backup collisions; removed the unsafe pre-delete of an existing temp path.
- **Safe OS file APIs (`server.rs`, `store.rs`, `Cargo.toml`)**: replaced the last two `unsafe libc` blocks — instance-lock `flock(LOCK_EX|LOCK_NB)/LOCK_UN` and Linux `renameat2(RENAME_NOREPLACE)` with its fallback — with `rustix 0.38` safe APIs (`FlockOperation`, `renameat_with(CWD, …, RenameFlags::NOREPLACE)`). Added direct `rustix = { version = "0.38", features = ["fs"] }`, removed direct `libc = "0.2"`; no Rust `unsafe` blocks remain in the service crates.
- **Version**: bumped `0.2.30` in workspace `Cargo.toml`, `Cargo.lock`, `CITATION.cff`, `metrics.rs`, `scripts/cutover_gate_v3.py`, `scripts/rollback_drill.py`; front end unchanged (2,670,127 B); HTTP/OpenAPI still **73 paths / 34 POST / 43 read**. Release binary `30,715,824 → 30,749,104 B` (+33,280 B, +0.108%).

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **298 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 235 / worker 1); `web/build.py --check` PASS; `cargo audit` exit 0 (same 5 MQTT `rustls-webpki` exceptions + 2 allowed unmaintained warnings).
- llvm-cov: lines **84.62%** (38,656/45,681), functions **78.10%** (2,472/3,165), regions **84.48%** (44,927/53,181).
- Release binary: `30,749,104` bytes, mtime `2026-12-29 08:12:56.064407000 +0800`, sha256 `ff8cb6cf78ce524add4e4626bb70bcaad1c4f9fec2000fc2f7ca503823dcac66`, health `0.2.30`.
- Doctor 4 pass / 1 warn (DB 23 tables, integrity ok); gateway doctor pass; auth/accounts/http-compression probes PASS; local-model E2E PASS (`qwen2.5:7b`, experiment `20e16848-6cb9-44ca-83a2-0f28e87b01ab`, `degraded=false`); rollback drill PASS (experiment `3bb47a0e-17ee-4e3b-81b7-6bb5dec0e6eb`, backup 299,008 B); coverage 11/11 (11.357 s); journeys 5/5 (2.062 s); smoke 60.118 s 12/12 succeeded (0 failures, RSS 26,516 KiB, FD 14).
- Accelerated-equivalent soak PASS: 44.639 s, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 0 failures, 24/24 estimations, 30 experiments (12 accepted / 18 queue_full 429), four fault domains 3/3 each, 3 restarts, RSS 24,780 KiB, FD 14, `completed_24h=false`; auto-gate developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors, 0 overflow; `v2-ui-v0.2.30-{desktop,mobile}-default-rules.png`); accounts browser audit PASS (`e2e_03526426`: guest read-only, register auto-login, run 10 min ASM2d `已完成`, logout, wrong-password inline error, email login, mobile dialog 353/390; 0 console/bad HTTP errors, 1 expected 401).
- Public deploy on PC Place `sparrow-k5s` verified: health `0.2.30` `ok=true`; gzip/ETag headers; gzip body 1,330,606 B, decompressed sha256 matches local `web/index.html`; `If-None-Match` → 304 / 0 B / 1.06 s; public browser login → run 10 min ASM2d `深层审计版公网验收` → `已完成` → logout passed with 0 console/HTTP errors (`public-v0.2.30-browser-acceptance.json`); `pre-v0.2.30.sqlite` (339,968 B, 600) retained, old `.prev` / `pre-v0.2.29.sqlite` cleaned.
- Durability bench: normal p50 0.385 ms / p95 0.519 ms / read 1869.6 RPS; full p50 2.755 ms (7.16×) / read 2290.8 RPS; extra p50 2.954 ms (7.67×) / read 2272.9 RPS; 0 errors.

## [0.2.29] — 2026-12-29

### Ecosystem hardening: mature crates replace handwritten numerics, time, URL, email, rate limiting and PEM parsing

- **Linear algebra (`calibration.rs`, `estimation.rs`)**: removed handwritten Gaussian elimination, per-column inverse and Jacobi eigensolver; calibration now uses `nalgebra` LU (`lu().solve`), `try_inverse()` and `SymmetricEigen` (eigenvalues only, sorted descending); EKF `Vec12`/`Mat12` switched from raw arrays to `SVector<f64, 12>` / `SMatrix<f64, 12, 12>` with matrix multiply, `dot`, transpose and Joseph-form update expressed through nalgebra. FIM rank/condition number/covariance outputs and EKF behavior unchanged. New unit test `nalgebra_linear_algebra_helpers_are_consistent`.
- **UTC time (`study.rs`)**: `iso8601()` now uses `time::OffsetDateTime::from_unix_timestamp` + `Rfc3339`; removed handwritten `civil_from_days`; fallback `1970-01-01T00:00:00Z` for invalid timestamps; new calendar-correctness test (epoch, 2000-02-29, 2024-02-29, 2038, negative).
- **URL / local-endpoint classification (`ai.rs`)** — includes a real security fix: replaced handwritten string splitting with `url::Url` and `Host` parsing. IPv4 loopback/private/unspecified/link-local, IPv6 loopback/unspecified/ULA/link-local/IPv4-mapped, and `localhost` / `*.localhost` / `host.docker.internal` / `*.local` are recognized; lookalikes such as `127.0.0.1.evil.example`, `10.0.0.5.evil.example`, `localhost@evil.example` no longer pass as local. `public_endpoint` strips credentials/query/fragment via `Url` setters; `normalize_base_url` sets `/v1` via `Url::set_path`. Tests cover spoofing and IPv6/ULA/localhost positives.
- **Email validation (`accounts.rs`)**: replaced handwritten `split('@')` checks with `email_address` 0.3.1 (`Options::default().with_required_tld().without_domain_literal().without_display_text()` plus length/whitespace/control guards); new strict-mailbox test table.
- **Per-subject rate limiting (`security.rs`)**: replaced the handwritten fixed-window `HashMap` limiter (stale keys never pruned) with `governor` 0.10.4 keyed GCRA limiter (`Quota::per_minute`, `retain_recent()` every 512 successful checks); same `AQUAPILOT_RATE_LIMIT_PER_MIN` / `RATE_LIMITED` / `Retry-After` contract; tests assert retry-after range and limiter-disabled mode.
- **MQTT PEM / pin hex (`gateway.rs`)**: replaced direct `rustls-pemfile` with `rustls-pki-types` `PemObject` (`CertificateDer::pem_file_iter`, `PrivateKeyDer::from_pem_file`, `CertificateDer::pem_slice_iter`); pin parsing now uses `hex::decode` + fixed 32-byte copy; new test parses temp PEM cert/key and checks empty-cert error. `rumqttc` still pulls `rustls-pemfile` transitively (allowed RustSec warning remains).
- **Dependencies/version**: added direct deps `url = "2.5"`, `time = { version = "0.3", features = ["formatting"] }`, `email_address = { version = "0.3", default-features = false, features = ["std"] }`, `governor = { version = "0.10", default-features = false, features = ["std", "dashmap"] }`, `rustls-pki-types = { version = "1", features = ["std"] }`; removed direct `rustls-pemfile`. Cargo.lock bumped to 0.2.29; metrics/version defaults and docs updated. Front end unchanged (2,670,127 bytes); OpenAPI **73 paths / 34 POST / 43 read** unchanged. Release binary 30,645,680 → **30,715,824 B (+70,144 B, +0.23%)**.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **294 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 231 / worker 1); `web/build.py --check` PASS; `cargo audit` exit 0 (same 5 documented MQTT `rustls-webpki` exceptions + 2 allowed unmaintained warnings `chrono` / `rustls-pemfile`).
- llvm-cov: lines **84.54%** (38,509/45,553), functions **77.93%** (2,464/3,162), regions **84.39%** (44,736/53,010).
- Release binary: `30,715,824` bytes, mtime `2026-12-29 00:52:59.824319000 +0800`, sha256 `cc9c1592ff9e50537946b413b2d476e41e2712f631600bd54d81479685517a4f`, health `0.2.29`.
- Doctor 4 pass / 1 warn (DB 23 tables, integrity ok); gateway doctor pass (schema valid); auth probe, accounts probe and local-model E2E (`qwen2.5:7b`, experiment `fcf646ae-d297-4b16-92b5-d869f7c218b3`, `degraded=false`) all PASS; HTTP compression probe PASS (console 2,670,127 → 1,330,606 B / -50.17%, 304 / 0 B, OpenAPI 62,256 → 10,835 B).
- Rollback drill PASS (experiment `262b5fef-78e1-4ccb-87b9-071b4e2b1c4f`, backup 299,008 B, restored succeeded); coverage 11/11 (13.449 s); journeys 5/5 (2.134 s); smoke 60.082 s 30/30 succeeded (0 request/health failures, RSS 14,336 KiB, FD 14).
- Accelerated-equivalent soak PASS: 62.349 s, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 0 failures, 24/24 estimations, 30 experiments (12 accepted / 18 queue_full 429), four fault domains 3/3 each, 3 restarts, RSS 24,800 KiB, FD 14, `completed_24h=false`; auto-gate developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors, 0 overflow; `v2-ui-v0.2.29-{desktop,mobile}-default-rules.png`); accounts browser audit PASS (`e2e_76112070`: guest read-only, register auto-login, run 10 min ASM2d `已完成`, logout, wrong-password inline error, email login, mobile dialog 353/390; 0 console/bad HTTP errors, 1 expected 401).
- Public deploy on PC Place `sparrow-k5s` verified: health `0.2.29`; gzip/ETag headers; full `curl --compressed` download 1,330,606 B in 25.53 s (52,124 B/s this run; previously 110.67 s on same link) with decoded sha256 matching local `web/index.html`; `If-None-Match` → 304 / 0 B / 2.20 s; public browser login → run 10 min ASM2d `生态替换版公网验收` → `已完成` → logout passed with 0 console/HTTP errors (`public-v0.2.29-browser-acceptance.json`); `pre-v0.2.29.sqlite` (327,680 B, 600) retained, old `.prev` / `pre-v0.2.28.sqlite` cleaned.
- Durability bench (final binary, host-dependent): normal p50 0.765 ms / p95 1.597 ms / read 1130.9 RPS; full p50 7.375 ms (9.64×) / read 1403.8 RPS; extra p50 7.106 ms (9.29×) / read 1405.3 RPS; 0 errors.

## [0.2.28] — 2026-12-28

### HTTP gzip compression and console ETag/304 revalidation

- **gzip via standard middleware**: added `tower-http = "0.6"` with only the `compression-gzip` feature and mounted `CompressionLayer::new().gzip(true)` outermost in `build_router_with` (after `security_headers`). HTML console, JSON API and OpenAPI responses are gzip-compressed when the client sends `Accept-Encoding: gzip`; `tower-http`'s default predicate skips SSE (`text/event-stream`), images, gRPC and bodies under 32 bytes, and adds `Vary: accept-encoding`. SSE keeps streaming identity-encoded. Brotli was evaluated and dropped (1,319,238 B vs gzip 1,330,606 B, ~0.5% saving for ~4 MB more release binary).
- **Console ETag / 304**: `index` now reads request headers, computes a strong ETag from the embedded HTML (`SHA-256` first 16 bytes hex, `"659b005139f5bf696d62e60aa65cc914"`) cached in a `OnceLock`, and serves `Cache-Control: public, max-age=0, must-revalidate` + `ETag`. A matching `If-None-Match` returns `304 Not Modified` with an empty body; mismatches still get `200`.
- **Tests/deps**: new API test `web_console_compression_etag_and_revalidation` (gzip header, `Vary`, compressed smaller than raw, gzip round-trip equals HTML, ETag present, 304 empty body, wrong ETag 200); existing SSE test now sends `Accept-Encoding: gzip` and asserts no `Content-Encoding`. Added dev-dependency `flate2 = "1"` for test decompression.
- **Version/docs**: `0.2.28` in `Cargo.toml`, `Cargo.lock`, `CITATION.cff`, `metrics.rs`, `scripts/cutover_gate_v3.py`, `scripts/rollback_drill.py`; new `scripts/http_compression_probe_v2.py`; READMEs, `docs/V2-API.md`, `docs/V2-UI.md`, `docs/DEPLOYMENT.md`, `SECURITY.md`, `docs/V2-AI-AUTOMATION-PLAN.md`, `AGENTS.md`, `scripts/README.md`, CI workflows updated. Front-end `web/src/*` and `web/index.html` unchanged (2,670,127 bytes); HTTP/OpenAPI contract unchanged (**73 paths / 34 POST / 43 read**).

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **290 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 227 / worker 1); `web/build.py --check` PASS; `cargo audit` exit 0 (5 documented MQTT `rustls-webpki` exceptions + 2 allowed unmaintained warnings).
- llvm-cov: lines **84.35%** (44,752/53,053), functions **77.73%** (2,450/3,152), regions **84.49%** (38,507/45,578).
- Release binary: `30,645,680` bytes, mtime `2026-12-28 21:53:43.989420000 +0800`, sha256 `53b4bbbcb95a3ec5fe39721c3f36ae54f31a36f7629b956644693136eaf1979b`, health `0.2.28`.
- Compression probe PASS: console raw 2,670,127 → gzip 1,330,606 B (**-50.17%**, decoded bytes identical, `vary: accept-encoding`), ETag present, `If-None-Match` → 304 / 0 B / `public, max-age=0, must-revalidate`; OpenAPI 62,256 → 10,835 B gzip.
- Doctor 4 pass / 1 warn (DB 23 tables, integrity ok); gateway doctor pass; auth probe, accounts probe and local-model E2E (`qwen2.5:7b`, experiment `fd7613b2-2858-4080-871f-a27e50f34ac3`) all PASS.
- Rollback drill PASS (experiment `252115ce-9228-4828-8040-5a49a577c140`, backup 299,008 B, restored succeeded); coverage 11/11 (14.958 s); journeys 5/5 (2.090 s); smoke 60.025 s 30/30 succeeded (0 request/health failures, RSS 16,384 KiB, FD 14).
- Accelerated-equivalent soak PASS: 63.744 s, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 0 failures, 24/24 estimations, four fault domains 3/3 each, 3 restarts, RSS 30,992 KiB, FD 14, `completed_24h=false`; auto-gate developer 5/5 PASS (bsm2_full_plant / bod5_model_evidence / thirty_day_cod_ss_tp / soak_24h / rollback_drill), site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors, 0 overflow; `v2-ui-v0.2.28-{desktop,mobile}-default-rules.png`); accounts browser audit PASS (register auto-login, run 10 min ASM2d `已完成`, logout, wrong-password error, email login, mobile dialog 390 px; 0 console/bad HTTP errors).
- Public deploy on PC Place `sparrow-k5s` verified: health `0.2.28`; gzip headers + ETag; full `curl --compressed` download 1,330,606 B in 110.67 s (≈12.0 KB/s) with decoded sha256 matching local `web/index.html`; `If-None-Match` → 304 / 0 B / 1.23 s; public browser login → run 10 min ASM2d `gzip版本公网验收` → `已完成` → logout passed with 0 console/HTTP errors (`public-v0.2.28-browser-acceptance.json`); old `.prev` and `pre-v0.2.27.sqlite` cleaned, `pre-v0.2.28.sqlite` (315,392 B, 600) retained.
- Durability bench (final binary): normal p50 0.524 ms / p95 0.735 ms / read 1272.9 RPS; full p50 2.390 ms (4.56×) / read 1442.8 RPS; extra p50 2.187 ms (4.17×) / read 1234.1 RPS; 0 errors (host-dependent).

## [0.2.27] — 2026-12-28

### Local accounts (register/login/logout) and guest read-only browsing

- **Local account system**: new SQLite tables `users` / `user_sessions` and `accounts.rs`:
  - `POST /api/v1/auth/register` (`{username,email,password}`): username 3–32 chars (Chinese/letters/digits/`_`/`-`/`.`, case-insensitive unique), email validated + lowercased (case-insensitive unique), password 8–128 chars; Argon2id PHC hash (new `argon2 = "0.5"` dependency); no email verification code is sent (`email_verified=false`); returns `201 {token,expires_at,user}`; conflicts `409 USERNAME_TAKEN`/`EMAIL_TAKEN`; field errors `422 errors[]`; audit `auth.register`.
  - `POST /api/v1/auth/login` (`{identifier,password}`): username or email, case-insensitive; success `200 {token,expires_at,user}`; wrong credentials uniformly `401 INVALID_CREDENTIALS`; per-identifier rate limit; audit `auth.login`.
  - `GET /api/v1/auth/me` and `POST /api/v1/auth/logout` (revokes only the presented session, returns `{ok,revoked}`; audit `auth.logout`); `POST /api/v1/auth/register` and `/login` are public (`security: []`).
  - Session tokens `aqs_<uuid><uuid>` (≈244-bit), 30-day TTL, only SHA-256 hex stored in `user_sessions`; registered accounts get role `operator`; static `AQUAPILOT_TOKENS` continue to work and take precedence.
- **Opt-in configuration / backward compatibility**: `AQUAPILOT_ACCOUNTS=1` enables accounts, `AQUAPILOT_GUEST_READ=1` enables anonymous read-only guest, `AQUAPILOT_REGISTRATION_ENABLED=false` closes registration. With none of these env vars set, behavior stays token-only as in v0.2.26.
- **Guest read-only boundary**: `/api/auth-required` now returns `{required, role, accounts_enabled, registration_enabled, guest_read, user}`. Anonymous guests can call every authorized GET read (admin audit still 403), but all writes and the three read-only POST compute endpoints (`/api/v1/ai/explain`, AI plan preview, topology validate) return 401; they now use `authorize_authenticated(Viewer)`.
- **Console**: topbar `登录 / 注册` button (or `账号 · username`) replaces the Token button when accounts are enabled; guest banner explains read-only mode; account dialog has login/register tabs with Chinese inline errors, auto-login + reload after register, signed-in view with logout, and `使用访问令牌（管理员 / 运维）` fallback opening the existing token dialog. Session token is kept in `localStorage["aquapilot-session-token"]` (cleared on logout / static token save), `ROLE_RANK` adds `guest` (launch disabled with `登录后可用`), and guest writes are gated in existing role-aware UI.
- **API / OpenAPI**: `73 paths / 34 POST / 43 read` (`AUTH_READ_PATHS` 43, adds `/api/v1/auth/me`; new register/login/me/logout); `/api/metrics` reports `0.2.27`. Docs/env/CI updated: `.env.example`, `docs/DEPLOYMENT.md`, `docs/V2-API.md`, `docs/V2-UI.md`, `SECURITY.md`, READMEs, `scripts/README.md`, `scripts/accounts_probe_v2.py`, `scripts/ui_accounts_audit_v2.js`; GitHub/GitCode CI runs the accounts probe.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **289 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 226 / worker 1; +3 accounts unit tests, +1 API boundary test, +console static assertions).
- `web/build.py --check` PASS (2,670,127 bytes synchronized); `node --check app.js` PASS; `cargo audit` exit 0 (5 documented MQTT `rustls-webpki` exceptions in `.cargo/audit.toml` + 2 allowed unmaintained warnings `chrono`, `rustls-pemfile`).
- llvm-cov: lines **84.32%** (44,648/52,949), functions **77.65%** (2,439/3,141), regions **84.45%** (38,392/45,463).
- Release binary: `27,855,664` bytes, mtime `2026-12-28 20:01:54.328402000 +0800`, sha256 `234f461ede49f6a3a95c5c4c22cb4de66a1440ec2f9e7c88a70a9f398940534b`, health `0.2.27`.
- Doctor 4 pass / 1 warn (local auth disabled), DB integrity ok **23 tables**; gateway doctor pass (Modbus schema); auth probe passed (`73/34/43`, viewer 403, anon 401); **accounts probe passed** (guest GET 200, guest POST/AI explain 401, invalid register 422 ×3, register 201 operator, duplicate username/email 409, login wrong 401/valid 200, logout revokes only one session, register-disabled 403, OpenAPI public security); local-model E2E passed.
- Rollback drill PASS (experiment `eb22db72-75a1-46b3-86a1-4ad3d789a896`, backup 299,008 B, restored succeeded); coverage 11/11 (11.361 s); journeys 5/5 (1.860 s); smoke 10.018 s 5/5 succeeded (0 request/health failures, RSS 13,056 KiB, FD 14).
- Accelerated-equivalent soak PASS: 46.241 s, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 24/24 estimations, 0 failures, four fault domains 3/3 each, 3 restarts, RSS 25,152 KiB, FD 14, `completed_24h=false`; auto-gate developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors, 0 overflow; screenshots `v2-ui-v0.2.27-{desktop,mobile}-default-rules.png`); accounts browser audit PASS (guest banner + launch disabled, register validation + auto-login + session persisted after reload, run 10 min ASM2d experiment `已完成`, signed-in dialog + logout back to guest, wrong-password inline error, login by email, mobile dialog 390/390 no overflow, 0 console errors / 0 unexpected HTTP errors; `ui-accounts-audit-v0.2.27.json` + `v2-ui-v0.2.27-{desktop-guest,desktop-register,mobile-account-dialog}.png`).
- Durability bench (final binary): normal write p50 0.318 ms / 1997.5 RPS; full 2.717 ms (8.54×) / 1935.2 RPS; extra 2.780 ms (8.74×) / 1920.1 RPS; 0 errors (host-dependent).

## [0.2.26] — 2026-12-28

### Deep all-tab audit: JSON config guards, empty-config recursion fixes and EKF scenario validation

- **JSON editor/import/export**: added model-specific `configShapeIssue(model, config)` validation (ASM2d plant object with `reactors`, parallel `trains`, ADM1-loop `plant.reactors`, ASM1 `units`) so `{plant:...}` wrappers are rejected for ASM2d with a clear Chinese message instead of a `Cannot read properties of undefined` crash. `importJson` now validates before mutating state, resets preset/train/history, selects reactor/unit/influent for the active model and refreshes presets/run/scenarios/flow/inspector; `#import-file` resets its value so the same file can be re-imported; `exportJson` appends the anchor to DOM and delays `revokeObjectURL`.
- **Empty-config recursion fix**: `renderTopologyInspector()` and `renderInspector()` no longer recurse forever when `topology.units` or `plant.reactors` is empty; they render explicit empty states instead of overflowing the call stack.
- **Custom scenario polish**: `#cs-clear` now refreshes `#cs-preview`; all four custom inputs get real `label for` associations (`labels.length === 1` each).
- **All-tab accessibility**: added labels for results `#chart-metric`, topology `#topo-name`, industrial `#gw-point` / `#gw-value` / `#gw-reason`; chart SVG aria-label now uses the selected metric’s display name plus Chinese (e.g. `NH4-N 出水趋势`). Expanded-details scan across all 8 tabs: 175 visible controls, 0 unnamed, 0 unlabeled fields, 0 <24 px targets.
- **State estimation scenario minimums**: UI now mirrors backend fault windows (`nh4_drift ≥ 480`, `cod_offline ≥ 360`, `compound ≥ 600`; default 300 min) with dynamic `min`, inline hint and pre-submit Chinese validation instead of sending a request that returns 422 `faults[...].end_min out_of_range`; run 600-min compound EKF confirms degradation/no auto execution, data quality 32.0/100, confidence 81%, 3 severe sensors.
- **Verification regressions**: results page chart/HLM/AI explain and 1-cycle AI conductor completed; ADM1 1-day and ASM2d-parallel 2-train 10-min runs completed; industrial ESD/gateway/audit/work-order/spare-parts audit passed; responsive 320–1280 px all 8 tabs no page overflow; UI acceptance desktop/mobile 8/8 tabs.
- Front-end only; HTTP/OpenAPI 69 paths / 31 POST / 42 read and `/api/metrics` version `0.2.26` unchanged.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **285 passed, 0 failed**.
- `web/build.py --check` PASS (2,655,372 bytes synchronized); `node --check` PASS; `cargo audit` exit 0 (same 5 documented MQTT `rustls-webpki` exceptions + 2 informational warnings).
- llvm-cov: lines **84.19%** (37,509/44,554), functions **77.19%** (2,379/3,082), regions **84.11%** (43,607/51,847).
- Release binary: `27,681,584` bytes, mtime `2026-12-28 16:26:32 +0800`, sha256 `de1bdc4c45e96bb6ea6ab2e8b6bc4636e5ad37f247fc4debe2cf684dc5cc2c17`, health `0.2.26`.
- Doctor 4 pass / 1 warn (local auth disabled), DB integrity ok 21 tables; gateway doctor pass; auth probe passed (69/31/42, viewer 403, anon 401); local-model E2E passed (`qwen2.5:7b`, no Authorization, explain degraded=false).
- Rollback drill PASS (experiment `71df6afe-afb4-4f1c-b34e-35c633a9b65b`, backup 262,144 B); coverage 11/11 (12.628 s); journeys 5/5 (2.058 s); smoke 10/10 10.019 s; accelerated-equivalent soak PASS 60.555 s / 24 batches / 369 cycles / 33/33 runs / four faults 3/3 each / 3 restarts / RSS 25,324 KiB / FD 14 / `completed_24h=false`; auto-gate developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- UI acceptance PASS 1600×950 + 390×844 (8/8 tabs, 0 errors; `docs/screenshots/v2-ui-v0.2.26-{desktop,mobile}-default-rules.png`); deep/estimation/results-ai/models/industrial/a11y/responsive evidence all passed with 0 console errors.
- Durability bench: normal p50 0.534 ms / 1754.0 RPS; full 1.259 ms (2.36×) / 1913.9 RPS; extra 1.237 ms (2.32×) / 1793.1 RPS; 0 errors.

## [0.2.25] — 2026-12-28

### Batch-study race fix, topology library polish and real form labels

- **Stale study detail race**: `loadStudy()` had no request sequencing and `refreshStudies()` fired `loadStudy(state.studyId, true)` without awaiting; after cancelling one study and creating another, the old detail response could overwrite the new study, so "下载研究报告" downloaded the previous cancelled study's report. Added `state.studySeq` guard (`if (seq !== state.studySeq) return;`), awaited `loadStudy` in `refreshStudies()` and bumped the sequence on "收起". Verified: cancelling a 365-day A2O+ADM1-loop study then running a 1-day ASM1 study downloads `study-<new-id>-report.md` (679 B) starting `# Study: 报告下载巡检` (`hasName=true`).
- **Topology library polish**: blank-name save now defaults to a readable preset label (`ASM1 单池 · 自定义`) instead of internal `single-aerobic`; load/delete buttons get descriptive `aria-label`s; `loadSavedTopology()` calls `renderTelemetry()` so the previous experiment monitor no longer lingers after loading a saved topology (`— / 未开始 / 尚未提交实验`); `loadPreset()` and `loadSavedTopology()` increment `state.detailSeq` so in-flight old experiment detail responses are discarded. Verified save → load restores 40000 m³ → delete clears localStorage; 4-node/3-connection save validated by server.
- **Real label association for inspector fields**: new `bindControlId(bind)` generates stable ids (`field-unit-name`, `field-unit-volume_m3`, …) and `field()` / `selectField()` emit `<label for=…>` + control `id`; verified all 8 aerobic-pool controls report `element.labels.length > 0`. Full a11y audit remains 26 visible controls / 0 unnamed / 0 <24 px targets; JSON dialog Tab 8/8 trapped + Esc focus restore.
- **Regression coverage**: v0.2.24 flow fixes re-verified (zero-duration rejection, ASM1 30 min result 5 Chinese alarms, reload + adopt config, topology name→volume 52000 focus retention, add 4/undo 3/redo 4, EKF detail 1,852 chars, 5-row unusable dataset block, 390 px results no overflow); token dialog real auth save `viewer` → clear; UCI dataset import + auto calibration completed; experiment CSV/report downloads (407 B / 5,102 B); responsive 320–1280 px no page overflow, topbar height 142/112/70 px at 768/1024/1280.
- Front-end only; HTTP/OpenAPI 69 paths / 31 POST / 42 read and `/api/metrics` version `0.2.25` unchanged.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **285 passed, 0 failed** (added console assertions for `studySeq` and `bindControlId`).
- `web/build.py --check` PASS (2,650,439 bytes synchronized); `node --check` PASS; `cargo audit` exit 0 (same 5 documented MQTT `rustls-webpki` exceptions + 2 informational warnings).
- llvm-cov: lines **84.19%** (37,509/44,554), functions **77.19%** (2,379/3,082), regions **84.11%** (43,607/51,847).
- Release binary: `27,674,928` bytes, mtime `2026-12-28 15:19:05 +0800`, sha256 `cc431fbaa240eea91d39aed72e8ef8555ccf50c5ca489a8fd47488b60552ef55`, health `0.2.25`.
- Doctor `doctor-v0.2.25.json` (ok=true, status=warn; 4 pass / 1 warn local auth; DB integrity ok, 21 tables) and `doctor-v0.2.25-gateway.json` (gateway pass schema_valid=true); auth probe passed (69 paths / 31 POST / 42 read; viewer 403, anonymous 401); local-model E2E passed (`qwen2.5:7b`, 0 Authorization headers, stream=false, max_tokens=512).
- Rollback drill PASS (experiment `c3f71b19-48a8-4c2b-b93d-b8cd5bcc5839`, backup 262,144 B, restored succeeded); coverage 11/11 (13.664 s); journeys 5/5 (2.080 s); smoke 5/5 10.030 s (0 request failures, RSS 12,672 KiB).
- Accelerated-equivalent soak PASS: 59.049 s, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 0 failures, four fault domains 3/3 each, 3 restarts, max RSS 28,408 KiB, max FD 15, `completed_24h=false`; auto-gate developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- UI acceptance PASS desktop 1600×950 + mobile 390×844 (8/8 tabs no overflow, 0 errors; `docs/screenshots/v2-ui-v0.2.25-{desktop,mobile}-default-rules.png`); `ui-polish`, `ui-regression`, `ui-topology-polish`, `ui-auth-dialog`, `ui-responsive` all passed with 0 console errors / 0 4xx/5xx; `ui-a11y` and `ui-roles` passed.
- Durability bench (final binary): normal write p50 0.547 ms / read 1317.8 RPS; full 2.974 ms (5.44×) / 1392.7 RPS; extra 2.950 ms (5.39×) / 1374.5 RPS; 0 errors (host-dependent).

## [0.2.24] — 2026-12-28

### Flow polish: edits keep focus, validation talks back, dataset usability explained

- **Topology editing no longer swallows clicks or loses edits**: inspector `change` (blur) used to rebuild all of `#flow` and `#inspector`; entering name then clicking volume, or volume then clicking "+ 好氧池" destroyed the target mid-click. Added `refreshFlowAfterEdit(bind)` to update only the affected reactor/topology node, edge label or terminal readout; full rebuild remains only for structural changes (`unit.type`, `edge.recycle`, `reactor.kind`, `clarifier.layers`, `recycle.*`). Verified ASM1 aerobic rename → volume 52000 retained + focus stays → add 4 nodes → undo 3 → redo 4 → save local topology, 0 dialogs, server validate "4 节点 · 3 连接 · 服务端已编译".
- **EKF result detail renders immediately**: `runEstimation()` now calls `renderEstimationDetail()` right after storing the created run (previously `loadEstimationRuns()` skipped rendering because `state.estDetail.id === state.estRunId`, leaving the detail pane blank until the row was clicked again). Verified list badge plus detail (`状态估计可信`, data quality 100.0/100, confidence 高 88%, hidden-state max error 11.68%).
- **Run form client validation**: new `runFormIssue()` rejects blank/zero/negative/non-integer duration, invalid sampling interval, non-positive or >1 min step, bad sludge-line days and >5,000,000 integration steps with Chinese toasts and focus on the offending input; `renderRun()` sets dynamic min/max (525600 min / 365 days). Sampling interval larger than a short duration remains allowed (30 min ASM1 run with default 60 min sampling still works). Verified `duration=0` stays on Run tab with "模拟时长需为大于 0 的整数分钟。" and does not enqueue.
- **Dataset usability & calibration feedback**: `datasetUnusableReason()` / `renderCalDatasetNote()` show why a dataset is unusable (valid rows < 8, score < 50) in list, detail amber banner, dropdown suffix "暂不可用于标定" and inline note; `submitCalibration()` blocks locally with a Chinese toast instead of sending a doomed 422; `calRecommendationZh()` localizes all three calibration recommendation templates. Verified 5-row dataset blocked with 0 bad HTTP responses, then 12-row dataset calibrated end-to-end and showed Chinese advice "0/4 个所选参数可辨识…候选参数不会自动应用。".
- **Load experiment config from results**: new `#adopt-exp-config` "载入该实验配置" button (enabled when detail `spec.config`/`spec.model` exists) restores model, plant/topology config, duration, dt, sampling, sludge parameters and a "· 复跑" name, switches to Run tab. Verified after reload: monitor recovers experiment, button loads ASM1 duration 30 and preserves edited volume (including 43210 m³ probe); 390 px results page no overflow (button right 342.8 px).
- **Small UX polish**: cancel toast localized to "已请求取消（取消中）"; `.field-hint.is-warn`; static console assertions for the four new functions. All changes are front-end only; HTTP/OpenAPI 69 paths / 31 POST / 42 read and `/api/metrics` version `0.2.24` unchanged.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **285 passed, 0 failed**.
- `web/build.py --check` PASS (2,649,584 bytes synchronized); `node --check` PASS; `cargo audit` exit 0 (same 5 documented MQTT `rustls-webpki` exceptions + 2 informational warnings).
- llvm-cov: lines **84.19%** (37,503/44,548), functions **77.19%** (2,379/3,082), regions **84.11%** (43,601/51,841).
- Release binary: `27,674,672` bytes, mtime `2026-12-28 14:21:49 +0800`, sha256 `ab287b58e74579049657dc30eb0286fde67f092467dc4005d757acbc63308d83`, health `0.2.24`.
- Doctor `doctor-v0.2.24.json` (ok=true, status=warn; 4 pass / 1 warn local auth; DB integrity ok, 21 tables) and `doctor-v0.2.24-gateway.json` (valid Modbus config, gateway pass schema_valid=true); auth probe passed (69 paths / 31 POST / 42 read; viewer 403, anonymous 401); local-model E2E passed (`qwen2.5:7b`, 0 Authorization headers, stream=false, max_tokens=512).
- Rollback drill PASS (experiment `d1d0945f-dd51-4153-b769-f60c3c420d04`, backup 262,144 B, restored same ID succeeded); coverage 11/11 (12.898 s); journeys 5/5 (2.081 s); smoke 5/5 10.041 s (0 request failures, RSS 12,544 KiB).
- Accelerated-equivalent soak PASS: 63.372 s, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 0 failures, four fault domains 3/3 each, 3 restarts, max RSS 28,292 KiB, max FD 14, `completed_24h=false`; auto-gate developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- UI acceptance PASS desktop 1600×950 + mobile 390×844 (8/8 tabs no overflow, 0 errors; `docs/screenshots/v2-ui-v0.2.24-{desktop,mobile}-default-rules.png`); `ui-interactions-v0.2.24.json` passed (8 groups, 0 console errors, 0 4xx/5xx); `ui-a11y-v0.2.24.json` passed (26 visible controls, 0 unnamed, 0 <24 px; modal Tab 8/8 + Esc focus restore); `ui-roles-v0.2.24.json` passed (none/invalid/viewer/operator/admin, 0 errors/4xx).
- Durability bench (final binary): normal write p50 0.635 ms / read 1356.2 RPS; full 3.948 ms (6.22×) / 1237.6 RPS; extra 3.967 ms (6.25×) / 1329.4 RPS; 0 errors (host-dependent).

## [0.2.23] — 2026-12-28

### Detail polish, UX hardening and multi-role bug fixes

- **ASM1/BOD correctness**: fixed `analysis.rs::effluent_advice` missing `"bod"` branch (BOD alarms were answered with phosphorus/model-boundary text) and made ASM1 non-modelled TP/PO4 boundary advice an explicit early return instead of unreachable arm; +1 test `bod_advice_tests::bod_alarm_gets_bod_specific_advice_not_phosphorus_advice`. ASM1 result UI/3D reads COD/NH4-N/TN/SS (TP shows `— 未建模`, no fake `TP 0.00 达标`), TP/PO4 chart options disabled for ASM1, 4-metric grid uses 4 columns on desktop / 2 on mobile.
- **Localized alarms & full scorecard**: Chinese `ALARM_LABELS` / `alarmLabel()` / `alarmMessage()` for effluent alarms and LOW_DO/MASS_BALANCE/NO_SAMPLES/SPARSE/NONFINITE; raw code/message preserved in `title`; scorecard now renders all alarms (previously truncated to 4 with “另有 N 条”); toast role alert/status and `aria-live`; experiment monitor shows readable name (`#exp-display-name`; fixed duplicate `exp-name` id).
- **Truthful 3D digital twin**: freeform topology snapshot returns real reactors and `clarifier: null` (no fake clarifier/zero pumps), zero-reactor topologies no longer fall back to 5 fake tanks, topology unit ids map to 3D selection keys (`已选 进水/好氧池…` instead of `未选择`); hero eyebrow/chips/HUD are model-aware; ADM1 preview shows 1 × 850 m³ digester and sludge-line shows thickener/digester(2400 m³)/dewatering with real temperature/volume labels; output pipe/label exists even without a clarifier.
- **Lazy per-tab WebGL scenes**: replaced 8-scene synchronous startup build with `ensureScene()` per active tab (hero → result → topo → studies → ai → est → bench → gw, built on first visit); shell/presets/service status paint without waiting for WebGL scene graphs (headless SwiftShader: DOM 0.42 s, presets 0.50 s, status 0.50 s; scenes remain lazy/device dependent).
- **Responsive backend cache**: first `/api/v1/benchmarks` and `/api/v1/industrial/standards` `OnceLock` builds now run in `tokio::task::spawn_blocking`, preventing cold benchmark simulations from stalling unrelated async requests (HTTP/OpenAPI contract unchanged). Benchmarks collapse by default (`benchOpen: null`; 5×60 px cards, 335 px list).
- **Desktop/mobile layout**: ≥1121 px topbar stays single-row (1280–1920 verified) with ellipsized model crumb; phones ≤540 px use a compact 2-column preset grid (390 px card ~105–113 px; 320/390 no horizontal overflow); flow scroller gets thin scrollbar + `#flow-scroll-hint` via immediate measure + `ResizeObserver`; long toast/AI/alarm/bench text wraps safely.
- **Auth/empty-state UX**: public presets load before initial tab switch; unauthenticated/invalid-token sessions no longer half-boot on “连接中” or spam 401 console errors — protected requests fail locally with a 401 problem shape, queue/studies show “需要 Bearer Token”, banner explains the lock; reader loops guard `hasRole("viewer")`; role audit passes viewer/operator/admin/no-token/invalid-token with 0 console/4xx errors.
- **Accessibility**: skip link to `#main-workspace`; ARIA tabs ↔ panels `aria-controls`/`aria-labelledby` with ←/→/Home/End keyboard navigation and roving tabindex; JSON modal Escape/backdrop close, focus restore and Tab/Shift+Tab focus trap (`role=dialog aria-modal=true`); 8 WebGL canvases `aria-hidden="true"`; summary/button targets sized up; unified `:focus-visible` outline; `prefers-reduced-motion` CSS fallback; dark `--faint` bumped `#5e878e → #6b959d` (contrast 4.47→5.38 on panel). Audit: 0 unnamed controls/buttons, 0 visible <24 px targets, modal Tab 8/8 trapped.
- **Tests/docs**: total **285** tests (cli 3 / engine 8 / model 51 / service 222 / worker 1); added console assertions for localized alarms/ASM1/four-column grid/dialog semantics/flow hint/bench collapse; added `docs/V2-v0.2.23.md`, UI evidence (`ui-polish`, `ui-roles`, `ui-a11y`, `ui-acceptance`), doctor/auth/local-model/rollback/coverage/journeys/smoke/soak/auto-gate/durability evidence.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **285 passed, 0 failed**.
- `web/build.py --check` PASS (2,637,276 bytes synchronized); source + inline JS `node --check` PASS.
- `cargo audit` exit 0 (same 5 documented MQTT `rustls-webpki` exceptions + 2 informational unmaintained warnings; no new actionable).
- llvm-cov: lines **84.19%** (37,503/44,548), functions **77.19%** (2,379/3,082), regions **84.11%** (43,601/51,841).
- Release binary: `27,662,128` bytes, mtime `2026-12-28 02:31:43 +0800`, sha256 `b5233e303b768c42498b4b76530c8e49c4a1ce012d00d78341a8f3be88317470`, health `0.2.23`.
- Doctor: `docs/cutover/doctor-v0.2.23.json` (ok=true, status=warn; DB integrity ok, 21 tables); `doctor-v0.2.23-gateway.json` (valid Modbus config, gateway pass `schema_valid=true`, exit 0).
- Auth probe passed (69 paths / 31 POST / 42 read; viewer POST 403, anonymous POST 401, metrics 0.2.23); local-model E2E passed (embedding-first mock auto-selects `qwen2.5:7b`, 0 Authorization headers, stream=false, max_tokens=512, degraded=false).
- Rollback drill PASS: experiment `0fefff06-554c-468e-be6e-5ee96538891e`, backup 262,144 B, two SIGTERM exit 0, restored same ID succeeded.
- Accelerated-equivalent soak PASS: 58.566 s, 24/24 batches, 369/360 decision cycles, 33/33 runs succeeded, 0 failures, four fault domains 3/3 each, 3 restarts, max RSS 31,612 KiB, max FD 14, `completed_24h=false`; auto-gate: developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards aligned 7 / partial 6 / gap 5.
- Coverage matrix 11/11 (12.904 s), journeys 5/5 (2.067 s), smoke 5/5 in 10.016 s (0 request failures, RSS 14,976 KiB).
- UI acceptance final release: desktop 1600×950 + mobile 390×844 8/8 tabs no overflow, 0 errors, screenshots `docs/screenshots/v2-ui-v0.2.23-{desktop,mobile}-default-rules.png`; polish evidence: ASM1 30 min succeeded, 5 Chinese alarms all shown, BOD advice correct, JSON Esc/backdrop/focus restore PASS, bench 5 collapsed cards (60 px / 335 px list), topbar 1 row at 1280–1920, mobile presets 2 cols at 390/320, 0 errors/4xx.
- Durability bench (final binary): normal write p50 0.381 ms / 95th 0.470 ms / read 2098.9 RPS; full 1.409 ms (3.70×) / 2072.4 RPS; extra 1.138 ms (2.99×) / 1468.2 RPS; 0 errors (host-dependent).
- Boundaries unchanged: production Cutover NO-GO pending site gates; real 24 h wall-clock soak pending v0.3.0; no Docker daemon / no real local model weights in VM; historical screenshots kept in local promotion archive, only curated v0.2.23 acceptance + 11 promo images tracked.

## [0.2.22] — 2026-12-28

### Offline gateway / OPC UA config validation in doctor

- **`gateway::validate_config`**: offline schema check for `AQUAPILOT_GATEWAY_CONFIG` requiring at least one of `modbus` / `mqtt` / `opcua`; validates Modbus endpoint/unit/timeout/read specs (reusing runtime `parse_modbus_reads`), MQTT settings via runtime `mqtt_settings` plus configured CA/mTLS file existence, and OPC UA via new `opcua::validate_config` (endpoint, security policy/mode, auth rules, read/subscribe/write mappings, subscription limits). No DNS/network calls; returned adapters summary contains no secrets.
- **`aquapilot-v2 doctor` gateway check** now runs full schema validation, reports `schema_valid` + `adapters` (e.g. `[{"kind":"modbus","valid":true}]`), and fails/exits 1 on malformed adapter config, missing certificate files, or bad OPC UA mappings.
- Tests: +3 tests (gateway validate_config 2, opcua validate_config 1; doctor schema branch assertion updated), total 284.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **284 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 221 / worker 1).
- `cargo audit` exit 0 (5 documented MQTT `rustls-webpki` exceptions; 2 informational unmaintained warnings).
- Coverage (llvm-cov): lines **84.17%** (37,449/44,491), functions **77.17%** (2,370/3,071), regions **84.10%** (43,532/51,765).
- Release binary: `27,614,000` bytes, mtime `2026-12-28 00:49:19 +0800`, sha256 `416ba44ff6323203a81e9cfb7790d4fc0981a96cd46d928b10b3fefce9f85bf0`, health `0.2.22`.
- Doctor reports: `docs/cutover/doctor-v0.2.22.json` (`ok=true, status=warn` only auth-disabled local warning; DB integrity ok, 21 tables); `docs/cutover/doctor-v0.2.22-gateway.json` (valid Modbus config -> gateway pass, `schema_valid=true`, adapters `[{"kind":"modbus","valid":true}]`, exit 0).
- Rollback drill PASS (`docs/cutover/rollback-drill-v0.2.22.json`): experiment `36034d53-9d42-4728-a992-2acebf0cf9d9`, backup 262,144 bytes, two SIGTERM exit 0, restored same ID succeeded.
- Accelerated-equivalent soak PASS (`docs/soak-accelerated-v0.2.22.json`): 63.627 s, 24/24 batches, 369/360 cycles, 33/33 runs, 0 failures, four fault domains 3/3, 3 restarts, max RSS 28,240 KiB, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.22.json`: developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards 7/6/5.
- Coverage matrix 11/11 (14.950 s), journeys 5/5 (2.098 s), smoke 10/10 (10.032 s); auth probe passed (`docs/cutover/auth-probe-v0.2.22.json`); local model E2E passed (`docs/cutover/local-model-e2e-v0.2.22.json`); UI acceptance passed desktop+mobile 8/8 tabs no overflow/0 errors, screenshots `docs/screenshots/v2-ui-v0.2.22-{desktop,mobile}-default-rules.png`.
- Durability benchmark (`docs/sqlite-durability-bench-v0.2.22.json`): normal write p50 0.805ms / read 1045.1 RPS; full 2.548ms (3.17x) / 1436.4 RPS; extra 2.534ms (3.15x) / 1242.1 RPS; 0 errors (host-dependent).
- Boundaries unchanged: production Cutover NO-GO pending site gates; real 24h wall-clock soak pending v0.3.0; no Docker daemon / no real local model weights in VM.

## [0.2.21] — 2026-12-27

### Operational diagnostics & SQLite robustness

- **New CLI `aquapilot-v2 doctor`**: offline, read-only JSON report checking database integrity (`PRAGMA integrity_check`, tables/size), `AQUAPILOT_SQLITE_SYNCHRONOUS` validity, auth/RBAC/rate-limit configuration (never prints token values), AI provider configuration (local/remote/rules, key-configured boolean, max-tokens validity, no network probe), and gateway config presence/JSON-object validity. `--out` writes the report; blocking (`fail`) checks exit non-zero. Environment snapshot (`DoctorEnv`) is injectable for deterministic tests.
- **Backup integrity gate**: `Store::backup_to` now runs `verify_sqlite_integrity` on the temporary `VACUUM INTO` snapshot before the atomic rename; corrupt snapshots are discarded and previous backup is preserved (`BACKUP_INTEGRITY_FAILED`). Removed duplicate `BackupExists` check.
- **SQLite busy timeout**: both read-write (`from_connection`) and read-only (`open_read_only`) connections set `busy_timeout = 5s`; avoids transient `SQLITE_BUSY` during CLI backup/doctor or multi-process access. Unit test asserts `PRAGMA busy_timeout = 5000`; corrupt-file rejection tested.
- **Health exposes durability mode**: `GET /api/health` adds `sqlite_synchronous: normal|full|extra`.
- **Durability benchmark script**: new `scripts/sqlite_durability_bench.py` measures write p50/p95 and 8-thread read throughput across `normal`/`full`/`extra` on the release binary; evidence in `docs/sqlite-durability-bench-v0.2.21.json` (write p50 0.402 / 1.693 / 1.229 ms; full 4.21×, extra 3.06× normal; read 1361 / 1524 / 1487 RPS; 0 errors).

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **281 passed, 0 failed** (cli 3 / engine 8 / model 51 / service 218 / worker 1; +6 vs v0.2.20: 4 doctor tests, 1 CLI doctor test, 1 store busy-timeout/corrupt test).
- `cargo audit` exit 0 (unchanged 5 documented MQTT `rustls-webpki` exceptions; 2 informational unmaintained warnings).
- Coverage (llvm-cov): lines **84.15%** (37,232/44,247), functions **77.21%** (2,358/3,054), regions **84.03%** (43,183/51,391); improved from v0.2.20 84.01% / 76.91% / 83.87%.
- Release binary: `27,509,168` bytes, mtime `2026-12-27 23:31:52 +0800`, sha256 `34c7b852dd20c1451658b536c0147bcb4f8d3cdc5bd7bf3187e89cf541450887`, health `0.2.21`.
- Rollback drill PASS (`docs/cutover/rollback-drill-v0.2.21.json`): experiment `8f81bdbb-925d-4ac9-ad53-7cfb02e525a6`, backup 262,144 bytes, two SIGTERM exit 0, restored same ID succeeded.
- Accelerated-equivalent soak PASS (`docs/soak-accelerated-v0.2.21.json`): 62.328 s, 24/24 batches, 369/360 cycles, 33/33 runs, 0 failures, four fault domains 3/3, 3 restarts, max RSS 27,932 KiB, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.21.json`: developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards 7/6/5.
- Coverage matrix 11/11 (13.418 s), journeys 5/5 (2.065 s), smoke 10/10 (10.019 s); auth probe passed (`docs/cutover/auth-probe-v0.2.21.json`); local model E2E passed (`docs/cutover/local-model-e2e-v0.2.21.json`); UI acceptance passed desktop+mobile 8/8 tabs no overflow/0 errors, screenshots `docs/screenshots/v2-ui-v0.2.21-{desktop,mobile}-default-rules.png`.
- Doctor report on initialized DB (`docs/cutover/doctor-v0.2.21.json`): ok=true, status=warn (local auth disabled warning only), database integrity ok with 21 tables.
- Boundaries unchanged: AI-full-automation differentiator; production Cutover NO-GO pending site gates; real 24h wall-clock soak pending v0.3.0; no Docker daemon / no real local model weights in VM; 5 MQTT webpki exceptions documented.

## [0.2.20] — 2026-12-27

### Structure & behavior improvements after v0.2.19 audit

- **Console sources split**: extracted the 2,616,162-byte single-file console into `web/src/{index.template.html,app.css,app.js,vendor-three.js,scene3d.js}` and added `web/build.py` (deterministic inlining back to `web/index.html`, byte-identical to v0.2.19 output); CI GitHub/GitCode enforce `web/build.py --check`; `CONTRIBUTING.md`/`AGENTS.md` updated.
- **OpenAPI module extracted**: moved the 1,085-line `openapi_document()` out of `api.rs` into `src/openapi.rs` (`AUTH_READ_PATHS` now `pub(crate)`); contract unchanged (69 paths / 31 POST / 42 read paths); `api.rs` 8,961 → 7,878 lines.
- **Configurable SQLite durability**: new `AQUAPILOT_SQLITE_SYNCHRONOUS=normal|full|extra` (default `normal`, invalid falls back to `normal`); WAL + `full`/`extra` available for power-loss-sensitive audit/field-write deployments; documented in `.env.example`/`SECURITY.md`; pure helper unit-tested.
- **Smarter local-model auto discovery**: `is_probably_non_chat_model()` + `choose_auto_model()` skip embedding/rerank/speech/image models and prefer chat families (`qwen/llama/mistral/deepseek/gemma/phi/chat/instruct`) instead of blindly taking the first `/models` entry; `/api/v1/ai/models.recommended_model` uses the same logic; `local_model_e2e_v2.py` mock now lists `nomic-embed-text:latest` first and still selects `qwen2.5:7b`.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --locked --workspace --all-targets -- -D warnings` PASS; `cargo test --locked --workspace` **275 passed, 0 failed** (cli 2 / engine 8 / model 51 / service 213 / worker 1; +3 tests: 2 auto-model selection + 1 SQLite synchronous config).
- `cargo audit` exit 0 (unchanged 5 documented MQTT `rustls-webpki` upstream exceptions; 2 informational unmaintained warnings).
- Release binary: `27,450,800` bytes, mtime `2026-12-27 23:00:35 +0800`, sha256 `47aecdbbee2cc12ee355636c92e5b811c5fa859b56efac13c669a0c8b98c2da8`, health `0.2.20`.
- `web/build.py --check` PASS (2,616,162 bytes byte-identical HTML); source JS + inline JS `node --check` PASS.
- Rollback drill PASS (`docs/cutover/rollback-drill-v0.2.20.json`): experiment `47d0006a-8657-41f7-ac1f-3f9071364328`, backup 262,144 bytes, two SIGTERM exit 0, restored same ID succeeded.
- Accelerated-equivalent soak PASS (`docs/soak-accelerated-v0.2.20.json`): 62.394 s, 24/24 batches, 369/360 cycles, 33/33 runs, 0 failures, four fault domains 3/3, 3 restarts, max RSS 27,088 KiB, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.20.json`: developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, NO-GO, standards 7/6/5.
- Coverage matrix 11/11 (13.414 s), journeys 5/5 (1.869 s), smoke 10/10 (10.019 s); llvm-cov: lines 84.01% (36,724/43,716), functions 76.91% (2,315/3,010), regions 83.87% (42,526/50,703).
- Auth probe (`docs/cutover/auth-probe-v0.2.20.json`) passed: 69 paths / 31 POST / 42 reads; all contract checks true. Local-model E2E (`docs/cutover/local-model-e2e-v0.2.20.json`) passed with embedding-first model list -> auto-selected `qwen2.5:7b`, `degraded=false`. UI acceptance (`docs/cutover/ui-acceptance-v0.2.20.json`) passed desktop+mobile 8/8 tabs no overflow/0 errors; screenshots `docs/screenshots/v2-ui-v0.2.20-{desktop,mobile}-default-rules.png`.
- Boundaries unchanged: AI-full-automation differentiator; 5 MQTT webpki exceptions documented; real 24 h wall-clock soak pending v0.3.0; site gates `PENDING_SITE_DATA`; production Cutover NO-GO; no Docker daemon / no real local model weights in this VM.

## [0.2.19] — 2026-12-27

### Dependency supply-chain remediation

- `cargo update`: `serde_json 1.0.154 → 1.0.157` (fixes RUSTSEC-2026-0649/-0650/-0659), `serde 1.0.229 → 1.0.230` and other compatible updates; yanked-package warnings gone.
- `rusqlite 0.32.1 → 0.44.0` / `libsqlite3-sys 0.30.1 → 0.41.0` (fixes SQLite CVE-2026-119375 / RUSTSEC-2026-0459); `async-opcua 0.19.0 → 0.20.1` / `rsa 0.9.10 → 0.10.0` (fixes RUSTSEC-2023-0071); all API-compatible with existing code/tests.
- `rustls 0.23.49` explicit ring provider in `gateway.rs` (`builder_with_provider` + `with_safe_default_protocol_versions`) to clear deprecation warnings.
- Remaining 5 `rustls-webpki 0.102.8` advisories come solely from `rumqttc 0.25.1` (latest release; upstream main still pins 0.102.8). Documented as accepted upstream exceptions in `rust-v2/.cargo/audit.toml` and `SECURITY.md` (MQTT TLS only; require `ca_cert_path`/`server_cert_pins`, re-audit on rumqttc upgrade). `cargo audit` now exits 0 with 0 unhandled vulnerabilities and 2 informational unmaintained warnings (`chrono`, `rustls-pemfile`).
- `[profile.release] strip = true`: release binary shrinks `34,490,840 → 27,410,224` bytes (-20.5%); Dockerfile/CI cargo commands use `--locked`; `/api/openapi.json` is cached via `OnceLock` instead of rebuilding the 1,094-line JSON per request.

### CI and reproducible acceptance

- `.github/workflows/ci.yml`: `--locked` on cargo gates, new dependency-audit step (`cargo-audit 0.22.2`), new auth/local-model protocol probe steps, new `coverage` job (`cargo-llvm-cov 0.9.4`, `--fail-under-lines 80`).
- `.gitcode/pipeline.yml`: fixed `soak_v2.py` to pass `--bin rust-v2/target/release/aquapilot-v2` (was looking for an unbuilt debug binary), added `--locked`, inline JS/Python syntax and auth/local-model probes.
- Removed stale `.workflow/aquapilot-ci.yml` (called deleted `npm run ci/e2e` from V1).
- New committed scripts: `scripts/_harness.py` (shared stdlib service/HTTP helpers), `scripts/auth_probe_v2.py`, `scripts/local_model_e2e_v2.py`, `scripts/ui_acceptance_v2.js`; `scripts/README.md` updated; `scripts/history_replay_e2e.py` no longer hardcodes health version `0.2.3`.

### Documentation consistency and cleanup

- Rewrote `SECURITY.md` for Rust V2 (RBAC, 64 KiB body limit, CSP/security headers, SSE bearer fetch, five field policies + fail-closed interlocks/audit/rollback/E-stop/watchdog, AI trust boundary, SQLite durability limits, MQTT TLS mitigation, dependency audit exceptions, known limitations).
- Rewrote `docs/DEPLOYMENT.md` for the current Rust V2 binary (build, run, Docker, systemd example, Caddy TLS proxy, backup/restore, upgrade/rollback, verification commands, monitoring, Cutover boundary); added `docs/README.md` index distinguishing current contract vs historical docs.
- Archived `WORKLOG.md` old 2026-11 log to `docs/archive/WORKLOG-2026-11.md` (root file is now a pointer to CHANGELOG/current docs); archived `.aqg/code-construction/` 17 V1-era notes to `docs/archive/aqg-code-construction/`; removed unreferenced `docs/media/demo.gif` + `demo.mp4` (2.3MB).
- `.env.example`: fixed local timeout clamp comment `5..300 → 2..300`; documented CLI-only `AQUAPILOT_TOKEN` fallback. Removed dead `_simulate_once` + unused import in `aquapilot-cli/src/main.rs` and unused `study_summary` in `study.rs`.

### Tests and verification

- Added `aquapilot-cli/tests/cli.rs`: real CLI `validate`/`simulate --json` integration test and MCP stdio handshake/tools-list/tools-call/Bearer-forwarding/unknown-tool test; added 2 `watchdog.rs` unit tests. Total **272 passed, 0 failed** (cli 2 / engine 8 / model 51 / service 210 / worker 1).
- `cargo llvm-cov`: lines **83.98%** (36,647/43,638), functions **76.80%** (2,301/2,996), regions **83.85%**; production region-entry estimate **79.3%**. CLI `main.rs` 0→8.9%, `mcp.rs` 0→42.9%, `watchdog.rs` 35.6→85.1%.
- Release binary: `27,410,224` bytes, mtime `2026-12-27 18:28:32 +0800`, sha256 `e2ac6f6aee6464410ba1d618fc8b1c10804efcafafe62b93061a31ec578e1467`, health `0.2.19`.
- Rollback drill PASS (`docs/cutover/rollback-drill-v0.2.19.json`): experiment `e1c60be8-7b51-46fd-b977-436d0a843dad`, backup `262,144` bytes, two SIGTERM exit 0, restored experiment succeeded.
- Accelerated-equivalent soak PASS (`docs/soak-accelerated-v0.2.19.json`): `62.514 s`, 24/24 batches, 369/360 cycles, 33/33 runs, 0 failures, four fault domains 3/3, 3 restarts, max RSS `28,544` KiB, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.19.json`: developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, verdict NO-GO, standards 7/6/5.
- Coverage matrix 11/11 (`13.404 s` on release binary), journeys 5/5 (`2.079 s`), soak smoke 10/10 (`10.036 s`).
- Auth probe (`docs/cutover/auth-probe-v0.2.19.json`): OpenAPI 69 paths / 31 POST / 42 read paths; all contract checks passed. Local-model E2E (`docs/cutover/local-model-e2e-v0.2.19.json`): passed with mock, `degraded=false`. UI acceptance (`docs/cutover/ui-acceptance-v0.2.19.json`): desktop+mobile 8/8 tabs no overflow/0 console errors, default-rules probe verified; screenshots `docs/screenshots/v2-ui-v0.2.19-{desktop,mobile}-default-rules.png`.
- Boundary unchanged: AI-full-automation differentiator; real 24 h wall-clock soak pending v0.3.0; BOD5 lab validation/physical PLC-DCS commissioning/formal certification remain customer/third-party gates; production Cutover NO-GO; VM has no Docker daemon (image build not executed) and no real local model weights (protocol mock only).

## [0.2.18] — 2026-12-27

### Local model first-class support (CPU backend, no cloud key)

- **Local endpoint resolution**: `AQUAPILOT_LOCAL_MODEL_URL` is preferred over `AQUAPILOT_AI_BASE_URL`; a bare URL (e.g. `http://127.0.0.1:11434`) is normalized to `/v1`. `AQUAPILOT_AI_BASE_URL` pointing at loopback/private-LAN/host.docker.internal/`.local` hosts is auto-classified as a local model (`provider_kind=local_model`, `mode=local-model`, `local=true`); otherwise remote (`remote-openai-compatible`, `remote_model`) or rules (`local-evidence`, `rules`).
- **No key required, auto model discovery**: local endpoints do not require an API key and do not send `Authorization`; `AQUAPILOT_LOCAL_MODEL_API_KEY` is optional (falls back to `AQUAPILOT_AI_API_KEY`). `AQUAPILOT_LOCAL_MODEL_NAME` empty → `auto`, first call `GET {base}/models` picks the first model and caches it in `discovered_model`. Timeouts: `AQUAPILOT_LOCAL_MODEL_TIMEOUT_SECONDS` default 60 (clamp 2..300), remote `AQUAPILOT_AI_TIMEOUT_SECONDS` default 20 (2..120); `AQUAPILOT_AI_MAX_TOKENS` default 512 (32..4096); chat body sends `stream:false` and `max_tokens`.
- **Status/probe API**: `GET /api/v1/ai/status` adds `provider_kind/display_name/configured_model/model_auto/local_model_configured/endpoint_source/endpoint (sanitized)/api_key_configured/api_key_required/max_tokens/local_runtimes/local_setup/note`. New `GET /api/v1/ai/models` (Viewer; 5 s capped probe of `GET {base}/models`) returns `configured/local/provider/provider_kind/model/configured_model/model_auto/endpoint/reachable/models/recommended_model/error/note`. `AUTH_READ_PATHS` 41→42, OpenAPI paths 68→69 (POST operations remain 31).
- **Fallback**: unreachable/timeout/invalid-JSON/missing-content local or remote models fall back to deterministic local evidence with `degraded=true` and `provider_error`; automation loop accepts numeric-string `candidate_index` and uses `display_model()` in resolved configurations.
- **Console**: AI status labels append `· 本地模型 / · 本地规则 / · 远端模型`; results tab AI panel gains `#ai-probe-model`「探测模型」 and `#ai-models-status` (reachable model list/recommended, unconfigured “未配置模型端点（当前本地规则）”, or unreachable error with fallback toast); AI loop page header shows the same model/endpoint hint. HTML `2,616,162` bytes, 274 unique static IDs, 3 inline JS blocks `node --check` PASS.
- **Docs/config**: `.env.example` documents local model variables and four presets (Ollama `127.0.0.1:11434/v1`, LM Studio `127.0.0.1:1234/v1`, llama.cpp `127.0.0.1:8080/v1`, vLLM/SGLang/Xinference `127.0.0.1:8000/v1`).

### GPU boundary (answer, not code)

- Rust backend (deterministic models, EKF, Clarabel MPC, SQLite, SSE, soak, gate) is **CPU-only** — no CUDA/dGPU requirement; all v0.2.18 tests/coverage/accelerated soak ran on a GPU-less Linux VM.
- Browser 3D console needs **WebGL2** (integrated GPU sufficient; falls back to DOM if unavailable). Headless acceptance uses Chromium + SwiftShader software rendering (~2–3 fps; not a real-GPU frame-rate claim).
- A local LLM runtime is optional and may use CPU or GPU; with no endpoint configured AquaPilot runs deterministic local rules.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS; `cargo test --workspace` **268 passed, 0 failed** (engine 8 / model 51 / service 208 / worker 1; +5: 4 AI local-model tests incl. unreachable→local-evidence fallback + 1 `/api/v1/ai/models` API test).
- Release binary: `34,490,840` bytes, mtime `2026-12-27 14:28:55 +0800`, sha256 `8c167e7ecfff67ca9e31974f7aad7b2311e93b2fe16ded429d0b8ef8ee763aed`, health `0.2.18`.
- Local-model E2E (`docs/cutover/local-model-e2e-v0.2.18.json`): localhost mock OpenAI-compatible server (no `/v1` suffix in env), auto-discovered `qwen2.5:7b` from 2 models, ASM2d 60 min experiment succeeded, `/api/v1/ai/explain` answered by local mock with `degraded=false`, 5 mock requests (4 `GET /v1/models` + 1 `POST /v1/chat/completions`), 0 `Authorization` headers, chat `model=qwen2.5:7b`, `stream=false`, `max_tokens=512`. **Real Ollama/LM Studio/llama.cpp runtimes and weights are not installed in the VM; no real-model inference was claimed.**
- Rollback drill PASS (`docs/cutover/rollback-drill-v0.2.18.json`): experiment `261aa5a1-df99-4819-a823-b34e323983bd`, backup `262,144` bytes, two SIGTERM exit 0, restored experiment succeeded.
- Accelerated-equivalent soak PASS (`docs/soak-accelerated-v0.2.18.json`): `59.035 s`, 24/24 batches, 369/360 cycles, 33/33 runs, 0 failures, four fault domains 3/3 (llm_timeout/sensor_fault/queue_full/service_restart), max RSS `30,880` KiB, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.18.json`: developer 5/5 PASS, site_owner 0/3 `PENDING_SITE_DATA`, verdict NO-GO, standards aligned 7 / partial 6 / gap 5.
- Coverage 11/11 (100.155 s), journeys 5/5 (3.912 s), soak smoke 10/10 (10.015 s).
- Auth/contract probe (`docs/cutover/auth-probe-v0.2.18.json`): OpenAPI 69 paths, POST operations 31 (28 write + 3 read-only POST), `AUTH_READ_PATHS` 42; all 42 reads 401 anonymous; Viewer reads 41 and gets 403 on admin-only `/api/v1/industrial/audit` (Admin 200); Viewer write POST 403, anonymous POST 401, `/api/v1/ai/models` Viewer 200; metrics version 0.2.18; old routes 404.
- UI acceptance (`docs/cutover/ui-acceptance-v0.2.18.json`): desktop/mobile 8/8 tabs no horizontal overflow, 0 console/pageerror/5xx; local-model probe label verified both viewports; 4 screenshots `docs/screenshots/v2-ui-v0.2.18-*.png`.
- Boundary unchanged: AI-full-automation differentiation (humans set goals/boundaries/exceptions; deterministic kernel computes numbers; LLM selects/explains); production Cutover NO-GO; real 24 h wall-clock soak pending v0.3.0; same-plant BOD5 lab validation, physical PLC/DCS commissioning and formal certification remain site/third-party gates.
- Evidence: `docs/V2-v0.2.18.md`, `docs/cutover/local-model-e2e-v0.2.18.json`, `docs/cutover/rollback-drill-v0.2.18.json`, `docs/soak-accelerated-v0.2.18.json`, `docs/cutover/auto-gate-v0.2.18.json`, `docs/cutover/auth-probe-v0.2.18.json`, `docs/cutover/ui-acceptance-v0.2.18.json`, 4 v0.2.18 screenshots.

## [0.2.17] — 2026-12-27

### Asset operations deep dive II (ESD restore semantics, health wear/calendar PM, work-order lifecycle)

- **Plant-wide ESD + exact restore**: added `assets.pre_esd_status` / `pre_esd_failover_active`. `trip_esd` records the prior state (running/standby/maintenance/fault) and auto-failover flag; `reset_esd` restores that state precisely instead of forcing running, restoring `failover_active` only when returning to running with a previously active backup. New `POST /api/v1/assets/esd` (`{action:"trip"|"reset", reason?}`, Operator + write rate limit) trips every non-ESD asset, writes per-asset events/audits plus a summary audit (`asset.plant_esd_tripped` / `asset.plant_esd_reset`), and on reset restores all assets before releasing failover backups whose primary is running again. Field interlock stays fail-closed during ESD.
- **Health wear & dual preventive maintenance**: `assets` adds `design_life_hours` (default 40,000, range 100..=1,000,000), `calendar_due_days` (default 90, range 0..=3650; 0 disables), `last_service_at`. Running runtime increments (manual `POST /api/v1/assets/{id}/runtime` and quiet field-point accounting) wear health by `hours / design_life_hours * 100` (clamped 0..100); health now exposes `health_state` (good/watch/poor/critical). `asset_view` adds `maintenance_due_reason` (`runtime` / `calendar` / `both`), `runtime_due`, `calendar_due`, `runtime_remaining_hours`, `calendar_due_at`, `calendar_due_in_days`, `last_service_at`, `design_life_hours`, `pre_esd_status`. `maybe_create_due_order` triggers on runtime hours, calendar days, or both with matching titles/trigger kinds (`runtime` / `calendar` / `both`); completing maintenance (transition or last order) resets health 100, `last_service_runtime_hours`, and `last_service_at`.
- **Work-order lifecycle**: `maintenance_orders` adds `priority` (`low/normal/high/urgent`), `assignee` (≤60 chars), `planned_hours` (1..=8760, default 24), `started_at`, `completed_at`, `cancelled_at`, `cancel_reason`. `POST /api/v1/assets/{id}/orders` accepts priority/assignee/planned_hours; `order_view` returns priority/priority_label, assignee, planned_hours, due_at, overdue, started_at/completed_at/cancelled_at/cancel_reason; list/detail add `asset_status` and `cancel_allowed`. New `POST /api/v1/maintenance/orders/{id}/start` (open→in_progress, sets assignee optionally, moves asset to maintenance and activates standby backup when needed; ESD assets rejected) and `POST /api/v1/maintenance/orders/{id}/cancel` (open only; blocked with 409 ORDER_KEEPING_ASSET_IN_MAINTENANCE while asset is in maintenance). Completing orders records `completed_at`; summaries add `in_progress_orders` / `overdue_orders`.
- **Migration**: `migrate_asset_columns` now also migrates `maintenance_orders` columns; migration test constructs v0.2.15 `assets` + `maintenance_orders` tables and verifies legacy rows plus defaults (design_life 40000, calendar 90, priority normal, planned_hours 24). Seed backfills `last_service_at = created_at`.
- **API / OpenAPI**: 3 new paths (`/api/v1/assets/esd`, `/api/v1/maintenance/orders/{id}/start`, `/api/v1/maintenance/orders/{id}/cancel`) → OpenAPI paths 65→68; 31 POST operations (28 write ops Operator + rate limit, 3 Viewer-allowed read-only POSTs); `AUTH_READ_PATHS` stays 41.

### 3D normal maps, night mist and physics refinement

- Derived two seamless 1024² tangent-space normal maps from the embedded steel/concrete albedo textures with wrap-around Sobel gradients (NumPy + Pillow) and embedded them as `steel_n` (129,276 bytes) and `concrete_n` (256,248 bytes) WebP; TEX_DATA now holds 6 textures (JSON 1,282,966 chars), HTML `2,082,976 → 2,613,300` bytes (+530,324).
- All 9 PBR materials (`dark`, `dark2`, `steel`, `steelDark`, `chrome`, `copper`, `concrete`, `floor`, `floorTile`, plus `rubber`) now carry both `map` and `normalMap`; steel family normal scales 0.28–0.50, concrete 0.90, floor 0.55 (18× tiling), floorTile 0.80, rubber 0.50; concrete/floorTile retain bumpMap.
- Background `#abyss-bg` gains 9 drifting cool mist plumes (screen-blended radial gradients) plus pointer-spring transform parallax `scale(1.035)`; water vertex amplitude is now flow-driven `0.012 + 0.022*clamp(uFlow,0,2)`; pipeline flow dots breathe with `0.82 + 0.26*sin(...)`; existing 824 bubbles / 220 flocs / 13 water surfaces preserved.

### Console, mobile and full-interface audit

- Asset card adds `#asset-esd-bar` with `#asset-esd-trip` / `#asset-esd-reset` 4 s two-click controls, `#asset-stats` (average availability, backups + active failover, low stock, maintenance due, overdue when >0), health/design-life/ESD-restore-target metadata, dual maintenance countdowns, and due-reason badges.
- Order panel adds `#asset-order-form` (asset select, title, priority, planned hours, assignee, create) with mobile full-width select/title/assignee; order cards show priority badge, assignee, planned hours, due/overdue and start/cancel/complete 4 s two-click buttons (`cancel` shown only when `cancel_allowed`).
- Mobile navigation ≤820px becomes a 4×2 grid showing all 8 tabs without horizontal scrolling; mobile asset/order card verified no overflow at 390×844 DPR2.
- 22 screenshots archived (`docs/screenshots/v2-ui-v0.2.17-*.png`): desktop 8 tabs + 4 asset/order process shots; mobile 8 tabs + 2 asset/order shots. 8/8 tabs desktop + mobile no overflow, 0 console/pageerror/5xx; Viewer gates verified 20 asset buttons + 8 spare buttons + 2 ESD buttons + 6 order form controls + 3 order action buttons all disabled, 0 errors.
- Interaction acceptance: plant ESD trip toast `全厂 ESD 已触发：5 台设备进入安全位（审计 #6）` → summary `运行 0 · 锁定 5` → reset `全厂 ESD 已复归：5 台设备恢复触发前状态（审计 #12）`; create urgent order `UI 验收工单 v0.2.17` (张工, 2h, audit #13) → start (audit #14, asset 检修, failover none) → complete (audit #15, asset running); create low order `UI 待取消工单 v0.2.17` → cancel (audit #17); spare bearing 6205 6.0→7.0 (+1, audit #18)→6.0 (-1, audit #19).

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS; `cargo test --workspace` **263 passed, 0 failed** (engine 8 / model 51 / service 203 / worker 1; +4: 3 asset tests [ESD restore+plant ESD, runtime wear+dual PM, order lifecycle priority/assignee/start/cancel/release] + 1 API workflow; store migration test extended).
- Release binary: `34,393,264` bytes, mtime `2026-12-27 13:49:09 +0800`, sha256 `0b0cf27e6401f5f3319594bb6f7bf141e0047674f59789694af6259d646cda3e`, health `0.2.17`.
- Rollback drill PASS: experiment `ee2598bf-1508-4ed8-8b06-c1a84de10a6a`, backup `262,144` bytes, two SIGTERM exit 0, restore same ID succeeded.
- Accelerated-equivalent soak PASS: `60.785 s`, 24/24 batches, 369/360 cycles, 33/33 runs, 0 failures, four fault domains 3/3, 3/3 restarts, max RSS 27,268 KiB, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.17.json`: developer 5/5 PASS, site_owner 0/3 PENDING_SITE_DATA, verdict NO-GO, standards 7/6/5.
- Coverage 11/11 (12.887 s), journeys 5/5 (2.261 s), soak smoke 10/10 (10.016 s); inline JS 3 blocks `node --check` PASS; 272 unique static DOM IDs; Python `py_compile` PASS.
- 3D acceptance: `texturesLoaded=6` (backdrop/steel/concrete/steel_n/concrete_n/water), 9/9 materials map+normalMap true, concrete/floorTile bumpMap true, hero backdrop intensity 0.55, `frameDiff=true`, `backgroundCssSet=true`, `backgroundTransform` scale 1.035, flocCount 220 / bubbleCount 824 / waterSurfaces 13.
- Auth/contract probe: OpenAPI 68 paths; 41 read paths 401 without token (Viewer reads 40, audit Viewer 403 / admin 200); 28 write POSTs anon 401 / Viewer 403 / Operator past auth, 3 read-only POSTs Viewer-allowed; ESD anon 401 / Viewer 403 / Operator trip+reset 200; metrics version 0.2.17, old routes 404, root CSP + security headers present.
- Evidence: `docs/V2-v0.2.17.md`, `docs/cutover/rollback-drill-v0.2.17.json`, `docs/soak-accelerated-v0.2.17.json`, `docs/cutover/auto-gate-v0.2.17.json`, `docs/cutover/ui-acceptance-v0.2.17.json`, 22 screenshots.
- Boundary: single standby per primary, plant-wide ESD only (no unit scope), no procurement/CMMS/ISA-95 OEE; 3D normal maps derived from generated textures (not photogrammetry); HTML 2.61 MB; real 24 h soak pending v0.3.0; production Cutover remains NO-GO.

## [0.2.16] — 2026-12-27

### Asset operations completion (N+1 failover, spare parts, reliability, migration)

- **N+1 standby backup + automatic failover**: `assets` adds `backup_for` / `failover_active` (with `idx_assets_backup_for`); `POST /api/v1/assets` accepts `backup_for` for a same-kind, same-point/control standby backup (one per primary, 409 `ASSET_BACKUP_EXISTS`). Primary `fault`/`maintenance` auto-activates a healthy standby (`health >= 50`, not fault-latched) to `running` with events `failover_activated` + audit `asset.failover_activated`; primary returning to `running` releases auto-started backups to `standby` with `failover_released` + `asset.failover_released`. ESD never auto-fails over and always blocks.
- **Field interlock coverage**: `blocking_assets_for_points` now suppresses fault/maintenance blocks when another healthy `running` asset covers the same point, while `esd_tripped` always remains blocking. `transition_asset` returns `failover: {activated, released}`; asset detail returns `backup_assets`; asset view exposes `backup_for` / `backup_name` / `failover_active`; runtime hours accrue only on the actually running backup.
- **Spare-parts inventory**: new tables `spare_parts`, `spare_movements`, `order_part_usage`; 4 seeded parts (1 initial low-stock example). New API: `GET/POST /api/v1/spare-parts` (201 + Location, 409 `SPARE_PART_EXISTS`), `GET /api/v1/spare-parts/{id}` (recent movements), `POST /api/v1/spare-parts/{id}/adjust` (receive/issue; 409 `SPARE_PART_INSUFFICIENT`). Completing a maintenance order accepts optional `parts: [{part_id, quantity}]` and consumes stock atomically in one SQLite transaction (`complete_maintenance_order_with_parts`); any insufficient/missing part rolls back the whole batch and leaves the order open; dedicated parts reject cross-asset use (422); response includes `parts_consumed` + `spare_audit_seqs`, each consumption writes `spare.consumed` audit.
- **Reliability metrics**: `assets::reliability_metrics` derives `availability_pct`, `blocked_seconds`, `current_downtime_seconds`, `fault_count`, `maintenance_count`, `completed_repairs`, `mttr_hours`, `mtbf_hours`, `last_fault_at` from immutable `asset_events`; asset view embeds `reliability`; list summary adds `availability_avg_pct`, `standby_backups`, `failover_active`, `spare_parts_total`, `spare_low_stock`.
- **Forward migration**: `migrate_asset_columns` runs before seed SQL, inspects `PRAGMA table_info(assets)` and adds missing `backup_for` / `failover_active` columns without deleting existing rows; seed moved to a separate `execute_batch` after migration. Test constructs a v0.2.15 assets table and verifies `legacy-pump` (123.5h / 97%) survives with 6 assets + 4 spare parts.
- **OpenAPI / auth**: 3 new spare-parts paths (4 operations) → OpenAPI 3.1 paths 62→65; `AUTH_READ_PATHS` 39→41; 28 POST operations (25 write ops Operator + 3 Viewer-allowed read-only POSTs).

### 3D realism: generated high-res textures, industrial backdrop, physical motion

- **Four generated WebP textures embedded offline** into the single-file console: `steel` 1024² (116 KB), `concrete` 1024² (170 KB), `water` 1024² (218 KB), `backdrop` industrial WWTP night panorama 1600×900 (63 KB); HTML `1,295,469` → `2,082,976` bytes. `tex()` sets RepeatWrapping / repeat / equirect mapping / color space / anisotropy up to 8 and records `GL.textures` metadata.
- **PBR materials**: steel/dark/steelDark/chrome/copper use steel map; concrete/floor/floorTile/rubber use concrete map + bumpMap; floor keeps 18× wet concrete + noise roughness map. Studio PMREM environment and PBR glass/water materials retained.
- **Background**: `#abyss-bg` canvas gets the 1600×900 panorama as cover (brightness .66 / saturation .88) with pointer parallax; all 8 3D scenes use the equirectangular panorama as `scene.background` (intensity 0.55 hero/topo, 0.32 others) while keeping existing skyline/pipe-rack geometry; shadow map auto-update disabled and refreshed on scene switch / every 24 frames.
- **Physical effects**: water shader samples the 1024² ripple detail texture with two scrolling UV layers, adds vertex wave displacement (rect tanks 24×18 plane) and `uFlow` tied to KLa / RAS-WAS scraper speed; 824 bubbles use buoyancy lift modulation + drag turbulence; 220 clarifier sludge flocs swirl with the scraper bridge and settle/reset; result tank water animates; pointer spring damping drives hero/topo camera parallax; `window.__aquapilot3d.physics` exposes live stats.
- **Console optimization**: industrial asset card adds `#asset-stats` (average availability / backups + active failover / low stock / maintenance due), backup + auto-failover badges, per-asset reliability line, collapsible spare-parts inventory `#spare-parts-wrap` with 4 s two-click `入库 +1` / `领用 -1`, and `完成工单` buttons in `#asset-orders` with toast carrying failover details; mobile summary wraps (fixes 390px overflow); 261 unique static DOM IDs.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS; `cargo test --workspace` **259 passed, 0 failed** (engine 8 / model 51 / service 199 / worker 1; +6 tests: assets +3, field +1, API +1, store migration +1).
- Release binary rebuilt: `33,683,040` bytes, mtime `2026-12-27 11:13:19 +0800`, sha256 `fe3d272594bdacf8bf25f5b5d1d4f581351f8bb6e9824d1aed674019c188ebf5`; `/api/health` reports `0.2.16`.
- Rollback drill PASS: schema v2, experiment `1d3ebaca-7120-4bd2-916d-19e1c7734f27` succeeded, both SIGTERM exit codes `0`, backup `262,144` bytes, restore readback succeeded.
- Accelerated-equivalent soak with `--gate-out` PASS: `57.391 s`, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 0 failures, four fault domains 3/3 each, 3/3 restarts, max RSS `24,320 KiB`, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.16.json`: developer **5/5 PASS**, site_owner 0/3 `PENDING_SITE_DATA`, production **NO-GO**, standards 7 aligned / 6 partial / 5 gap.
- Coverage 11/11 (`12.878 s`), journeys 5/5 (`1.859 s`), soak smoke 10/10 (`10.024 s`); inline JS 3 blocks `node --check` PASS; 261 static IDs unique; Python `py_compile` PASS.
- Playwright desktop 1600×950 and mobile 390×844 DPR2: 8/8 tabs no horizontal overflow, 0 console errors; Viewer gates 20/20 asset buttons + 8/8 spare buttons disabled; asset workflow verified 4 s two-click spare +1 (6→7, audit #1), backup registration 201 (`standby`), primary fault auto-failover toast + stats `备机 1 台 · 自动切换 1` + backup `运行中 / 自动切换中`, reset releases backup, work-order completion removes button (audit #8); 3D checks verified 4 textures loaded (1024²×3 + 1600×900), `frameDiff=true`, `timeAdvanced=true`, `pointerSpringActive=true`, `waterFlow=0.805`, `waterHasDetail=true`, `flocCount=220`, `bubbleCount=824`, `waterSurfaces=13`, material maps true, hero backdrop true, 0 errors; OpenAPI 65 paths; 41/41 read paths 401 without token; 25 write POSTs anon 401 / Viewer 403 / Operator past auth; 3 read-only POSTs Viewer-allowed; `/api/metrics` version 0.2.16.
- Evidence: `docs/V2-v0.2.16.md`, `docs/cutover/rollback-drill-v0.2.16.json`, `docs/soak-accelerated-v0.2.16.json`, `docs/cutover/auto-gate-v0.2.16.json`, `docs/cutover/ui-acceptance-v0.2.16.json`, `docs/screenshots/v2-ui-audit-v0.2.16-*.png`.
- Boundary: single registered standby per primary (same kind/point/control), no multi-level N+1 groups, no procurement workflow, event-derived availability/MTBF/MTTR is not ISA-95 OEE; textures are generated offline material/panorama art (not plant photography); HTML grew to 2,082,976 bytes; real 24 h wall-clock soak still belongs to v0.3.0; production Cutover remains NO-GO.

## [0.2.15] — 2026-12-27

### Asset & maintenance operations (V2 native)

- **Assets / maintenance / events tables + module**: added `rust-v2/crates/aquapilot-service/src/assets.rs` and `assets`, `maintenance_orders`, `asset_events` tables with indexes. Five control-loop assets are seeded on startup: `blower-aerobic` (`aerobic.do` / `do_setpoint`), `pump-internal-recirc` (`anoxic.recirc` / `internal_recirc`), `pump-ras` (`clarifier.ras` / `ras_ratio`), `pump-was` (`clarifier.was` / `was_ratio`), `dosing-pac` (`pac.dose` / `pac_dose`). Custom assets can be registered through the API only when their point belongs to the current industrial gateway.
- **Asset state machine with latches**: `running / standby / fault / maintenance / esd_tripped`; actions `report_fault`, `reset_fault`, `start_maintenance`, `complete_maintenance`, `trip_esd`, `reset_esd`, `set_standby`, `start_running`. Whitelisted fault codes with health deductions (`BEARING_OVERHEAT(8)`, `SEAL_LEAK(15)`, `MOTOR_OVERLOAD(12)`, `VIBRATION_HIGH(20)`, `CONTROL_FAULT(10)`, `OPERATOR_REPORTED(10)`). Fault/ESD are latched; `reset_fault` returns 409 `ASSET_MAINTENANCE_OPEN` while an unfinished order exists; completing the last order of a `maintenance` asset restores health to 100%, clears the latch and releases it back to `running`.
- **Maintenance orders & runtime hours**: manual orders, maintenance-transition orders, and automatic preventive orders when `runtime_hours >= maintenance_due_hours` and no unfinished order exists (`trigger=runtime`, title “运行小时到期预防性维护”, audit `asset.maintenance_due`). Applied field writes accrue `cycle_min / 60` hours for mapped `running` assets only (`record_runtime_for_points`); manual `POST runtime` also supported. Every transition/order event is stored and audited (`asset.fault`, `asset.maintenance`, `asset.esd`, `asset.status`).
- **Hard field-write interlock**: `FieldExecutionInput.runtime_hours` is supplied by `automation.rs`; `field.rs::execute_async` calls `store.blocking_assets_for_points` after building commands and adds check `asset_operational_interlock`. Assets in `fault/maintenance/esd_tripped` block auto writes (`blocked_guardrail`, `field.write.blocked` audit, fail-closed on ledger query error). Manual confirmation returns 409 `FIELD_ASSET_INTERLOCK`, writes `field.confirm.blocked` and keeps the confirmation `pending`.
- **API / OpenAPI**: 7 paths / 8 operations — `GET/POST /api/v1/assets`, `GET /api/v1/assets/{id}`, `POST /api/v1/assets/{id}/transition`, `POST /api/v1/assets/{id}/runtime`, `POST /api/v1/assets/{id}/orders`, `GET /api/v1/maintenance/orders`, `POST /api/v1/maintenance/orders/{id}/complete`. Viewer reads, Operator writes with write rate limiting; `201 + Location` on creation; duplicate 409 `ASSET_EXISTS`; invalid limit 400 `INVALID_LIMIT`. `AUTH_READ_PATHS` 36→39; OpenAPI 3.1 paths 55→62; `AUTH_READ_PATHS` unit traversal and OpenAPI auth contract updated.
- **UI**: Industrial tab adds `#asset-card` “资产与运维” after the field auto-execution/ESD card (`#asset-summary`, `#asset-list`, `#asset-orders-wrap`, `#asset-order-count`, `#asset-orders`, `.asset-list/.asset-item/.asset-badge/.asset-actions/.asset-order`). `loadIndustrial()` fetches assets and recent orders in parallel; `renderAssets()` renders status/health/runtime/fault/actions/orders; `assetAction()` uses a 4 s two-click arm (“再点确认”) with toast carrying audit number and refresh; Viewer buttons disabled with title; role changes redraw.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS; `cargo test --workspace` **253 passed, 0 failed** (engine 8 / model 51 / service 193 / worker 1; 9 new tests: 6 in `assets.rs`, 2 field interlock/runtime tests, 1 API asset workflow test).
- Release binary rebuilt: `32,631,344` bytes, `2026-12-27 10:28:08 +0800`, sha256 `0a2392b35211bd0625b0fa7c03dd73a9ffed92d18d286deecd4d0337a2784a87`; `/api/health` reports `0.2.15`.
- Rollback drill (`docs/cutover/rollback-drill-v0.2.15.json`) PASS: schema v2, experiment `c3e017b0-4f32-4431-bc19-8f0963252fde` succeeded, both SIGTERM exit codes `0`, backup `229,376` bytes, restore readback succeeded.
- Accelerated-equivalent soak with `--gate-out` PASS: `57.451 s`, 24/24 batches, 369/360 cycles, 33/33 runs succeeded, 0 failures, four fault domains 3/3 each, 3/3 restarts, max RSS 25,112 KiB, max FD 14, `completed_24h=false`; gate `docs/cutover/auto-gate-v0.2.15.json`: developer **5/5 PASS**, site_owner 0/3 `PENDING_SITE_DATA`, production **NO-GO**, standards 7 aligned / 6 partial / 5 gap.
- Coverage 11/11 (`12.878 s`), journeys 5/5 (`1.86 s`), soak smoke 10/10 (`10.028 s`); inline JS 3 blocks `node --check` PASS; 255 static IDs unique; Python `py_compile` PASS.
- Playwright desktop 1600×950 and mobile 390×844 DPR2: 8/8 tabs no horizontal overflow, 0 console errors; asset card showed 5 seeded rows, first click armed “再点确认”, second click reported fault, summary changed `运行 5 · 拦截 0` → `运行 4 · 拦截 1`, first badge “故障锁存”, toast `设备已更新：好氧曝气风机（DO 回路） → 故障锁存（审计 #1）`; OpenAPI 62 paths; `/api/metrics` reports `aquapilot_info{version="0.2.15"}`.
- Evidence: `docs/V2-v0.2.15.md`, `docs/cutover/rollback-drill-v0.2.15.json`, `docs/soak-accelerated-v0.2.15.json`, `docs/cutover/auto-gate-v0.2.15.json`, `docs/cutover/ui-acceptance-v0.2.15.json`, `docs/screenshots/v2-ui-audit-v0.2.15-*.png`.
- Boundary: N+1 standby auto-switch, spare-parts inventory and the full V1 availability engine remain unimplemented; real 24 h wall-clock soak still belongs to v0.3.0; production Cutover remains NO-GO.

## [0.2.14] — 2026-12-27

### Security / Reliability / Audit fixes

- **Graceful SIGTERM/SIGINT shutdown**: `server.rs` now listens for both Ctrl-C and SIGTERM, stops accepting connections, drains in-flight HTTP work for up to 10 seconds, and then exits cleanly with code `0` (long-lived SSE streams cannot pin container shutdown forever; any still-running work is recovered on next start). Previously only Ctrl-C was handled, so container/systemd SIGTERM killed the process with `-15`.
- **Rollback drill now proves graceful stop**: `scripts/rollback_drill.py` requires both stop phases to have `exit_code == 0` and `port_closed_after_stop == true`; default evidence is `docs/cutover/rollback-drill-v0.2.14.json`. Release drill verified exit code `0` twice, consistent backup/restore and experiment readback (`b78043a2-c6ad-4bc0-882a-3c5ff2b6a960`).
- **HTTP security headers + single-file CSP**: all responses now carry `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer` and `Permissions-Policy: camera=(), microphone=(), geolocation=()` (including synthesized 404/405/413 problem responses). The HTML console adds a restrictive CSP that still allows its inline app/vendor scripts and live WebGL/data URLs (`default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; worker-src 'self' blob:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'`).
- **OpenAPI bearer security contract**: added document-level `security: [{"bearerAuth": []}]` and explicit `security: []` on the five public paths (`/`, `/api/health`, `/api/auth-required`, `/api/openapi.json`, `/api/v1/presets`). Previously `bearerAuth` was declared but never applied to operations.
- **Truthful degraded health**: when SQLite queue counters cannot be read, `/api/health` now returns `queue.active: null` plus `queue.error` (previously `0`, which looked like an empty queue). The console queue chip shows `—` for unknown counts.
- **Fixed stale rollback path after v0.2.13 cleanup**: `scripts/cutover_gate_v3.py` now exports `DEFAULT_ROLLBACK_DRILL` / `DEFAULT_GATE_OUT` (v0.2.14) and `scripts/soak_v3.py --gate-out` reuses `DEFAULT_ROLLBACK_DRILL`; previously `soak_v3` still read the deleted `rollback-drill-v0.3.0.json`, silently failing the rollback gate.
- **Docker healthcheck truthfulness**: checks `"ok":true` in `/api/health` JSON instead of only HTTP 200, so a degraded service no longer reports healthy at the container level.
- **Env documentation corrected against code**: `.env.example` now documents the real `token:role` comma-separated format for `AQUAPILOT_TOKENS` (no JSON) and the actual code defaults: rate limit 30/min, watchdog stale 300 s, AI timeout 20 s, gateway poll 15 s, OPC UA poll 10 s, dead-man 600 s, dead-man poll 5 s.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS; `cargo test --workspace` **244 passed, 0 failed** (engine 8 / model 51 / service 184 / worker 1; two new service tests: security headers/CSP/OpenAPI security contract and unreadable-queue health null semantics).
- Release binary rebuilt: `32,111,888` bytes, `2026-12-27 10:04:07 +0800`, sha256 `e314efc7359468be3b80a486ee2058746b9cc16894f15387d5c021df220c8529`; `/api/health` reports `0.2.14`.
- Rollback drill PASS: schema v2, `v2_stop_verified=true`, `backup_restore_verified=true`, `data_preserved=true`, both graceful exit codes `0`, backup 184,320 bytes.
- Accelerated-equivalent soak with `--gate-out` PASS: 57.279 s, 24/24 batches, 369 cycles, 33/33 runs succeeded, 0 failures, four fault domains 3/3 each, 3/3 restarts, `completed_24h=false`; re-evaluated gate `docs/cutover/auto-gate-v0.2.14.json`: developer **5/5 PASS**, site_owner 0/3 `PENDING_SITE_DATA`, production **NO-GO**, standards 7 aligned / 6 partial / 5 gap.
- Coverage 11/11, journeys 5/5, service soak smoke 10/10; inline JS 3 blocks syntax PASS; 248 static IDs unique; Python compile PASS.
- Playwright desktop 1600×950 and mobile 390×844 DPR2: 8/8 tabs no horizontal overflow, 0 console errors under the new CSP; 8 3D scenes/WebGL active; security headers, OpenAPI security and queue chip verified; auth probe: 36/36 declared read paths enforced (35 viewer-readable + audit admin-only), all 15 POST routes returned 401 anon / 403 viewer (operator allowed for writes; topology validate remains viewer-allowed read-only compile).
- Evidence: `docs/V2-v0.2.14.md`, `docs/cutover/rollback-drill-v0.2.14.json`, `docs/cutover/auto-gate-v0.2.14.json`, `docs/cutover/ui-acceptance-v0.2.14.json`, `docs/soak-accelerated-v0.2.14.json`.

## [0.2.13] — 2026-12-27

### Removed / Changed

- **Removed the frozen TypeScript V1 prototype** from the repository (`src/`, `tests/`, `public/`, `package.json`/lockfile, Vite/Vitest/Stryker/ESLint/Prettier/TypeScript configs, root `index.html`, and all old TS/MJS/SH scripts). Rust V2 is now the only implementation and the only build/CI/runtime path.
- **Removed the Rust V2 legacy compatibility layer**: deleted `aquapilot-service/src/legacy.rs` and the read-only migration projections. Routes `/api/snapshot`, `/api/topology`, `/api/history/snapshots`, `/api/standards`, `/api/limits` now return 404. `/api/health` dropped legacy fields `authRequired`, `uptimeSeconds`, `paused`, `tickErrors`, `lastTickMs`, `simulationMinutes`; it keeps `ok`, `version`, `status`, `queue`, `watchdog` (and other V2 fields). `AUTH_READ_PATHS` is now 36 entries.
- **First-class V2 Prometheus metrics**: new `aquapilot-service/src/metrics.rs`; `GET /api/metrics` remains Viewer-protected and serves `text/plain; version=0.0.4` with `aquapilot_info{version="0.2.13"}`, `aquapilot_queue_active` / `aquapilot_queue_capacity`, `aquapilot_studies`, `aquapilot_uptime_seconds` and `aquapilot_store_healthy` — unreadable store counts emit `NaN` with `aquapilot_store_healthy 0`, and no legacy projection labels or fields.
- **V2-only rollback drill**: rewrote `scripts/rollback_drill.py` to run a real ASM1 experiment on the V2 release server, stop with SIGTERM and prove the port closed, take a consistent SQLite `backup` via the V2 CLI, remove the working database, restore the backup, restart and verify the same experiment is readable as `succeeded`. Output schema `aquapilot.cutover.rollback_drill.v2` at `docs/cutover/rollback-drill-v0.2.13.json`.
- **Cutover gate updated**: `scripts/cutover_gate_v3.py` validates the v2 rollback drill schema and `v2_stop_verified` / `backup_restore_verified` / `data_preserved`; defaults now point to `rollback-drill-v0.2.13.json` and `auto-gate-v0.2.13.json`.
- **Repository metadata/CI/docs modernized to Rust V2 only**: rewrote root `README.md`, `README.zh-CN.md`, `rust-v2/README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `CITATION.cff`, `Dockerfile`, `.env.example`, `.gitignore`, `scripts/README.md`; replaced GitHub CI/release workflows with Rust fmt/clippy/test + service acceptance + binary release; mirrored CI in `.gitcode/pipeline.yml`; removed old JS CodeQL and duplicate V2 workflow; switched Dependabot to Cargo + GitHub Actions; updated CODEOWNERS and issue/PR templates; updated `docs/V2-API.md` current contract and `docs/V2-v0.2.13.md` release evidence.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS; `cargo test --workspace` 242 passed, 0 failed (engine 8 / model 51 / service 182 / worker 1, including the new `removed_legacy_monitoring_routes_are_not_served` and metrics format test).
- V2 backup/restore rollback drill PASS (`v2_stop_verified=true`, `backup_restore_verified=true`, `data_preserved=true`).
- Cutover gate re-evaluated against v0.2.13 evidence: developer capability gates remain 5/5 PASS, site-owned gates 0/3 `PENDING_SITE_DATA`; production Cutover remains **NO-GO**; real 24 h wall-clock soak remains pending v0.3.0.
- Release binary rebuilt from v0.2.13; `/api/health` reports version `0.2.13`; metrics, removed legacy routes (404), public paths, and desktop/mobile 8-tab browser smoke verified. Exact binary hash/evidence in `docs/V2-v0.2.13.md`.

## [0.2.12] — 2026-12-27

### Added / Changed

- **Deterministic six-milestone AI task plan (`aquapilot.task-plan/1`)**: new `planning.rs` decomposes each AI goal into measurable milestones with explicit dependencies, acceptance criteria, owners and objective checklist: M1 observe baseline → M2 EKF guard trust → M3 candidate generation (MPC / accepted strategy / local controls) → M4 hard guardrail verification → M5 safe execution & field boundary → M6 audit, review & next-cycle handoff. Includes safety envelope (5 control hard ranges / candidate steps / per-cycle max delta + EKF preflight + field policy gate), levers availability, and 6 deterministic replan rules (`guard_untrusted` P0 safe hold, `no_feasible_candidate` P0, `guardrail_blocked` P0 fallback, `llm_degraded` P1 local fallback, `objective_met` P1 monitor, `goal_violated` P0 human review). LLM still only ranks/selects verified candidates and explains; it cannot change targets, numbers, guardrails or milestone states.
- **Loop integration & evidence**: before the loop the plan is built from request + EKF guard + runtime field policy + accepted strategy; each cycle summary gets `task_plan_step` (focus / replanned / adaptations / milestone progress); progress summary stores a running `task_plan`; final summary stores the full measured plan (status planned/running/completed/partial/degraded_safe_hold, milestone progress computed from done+skipped milestones so safe hold cannot display 100%, `objective_checklist` with actual/target/passed, merged/deduped adaptations, state-derived `next_actions`). Existing decision-chain 8 stages and all APIs unchanged.
- **Read-only preview API**: `POST /api/v1/ai/plan/preview` (Viewer role; same request body as `POST /api/v1/ai/cycles`; validates request + EKF guard preview + current runtime field policy/accepted strategy; returns the planned task plan; enqueues nothing, writes nothing; OpenAPI 3.1 documented; ~5 ms on release).
- **AI tab task-plan card**: new `#ai-plan-card` between the 3D AI orbit and launch form: status badge + “按当前表单预览” refresh, milestone progress bar, 3 KPI cells (milestones done / current milestone / replan-safety events), 6-step rail with done/blocked/warning/skipped tones, objective checklist chips, last 4 replan/safety events, collapsed details (target boundary, next actions, 6 replan rules, execution boundaries). Old stored cycles without `task_plan` fall back to the current-form preview. Desktop 1600×950 and mobile 390×844 DPR2 touch layouts verified; all 8 tabs zero overflow, zero console errors.
- **Master plan refreshed**: `docs/V2-AI-AUTOMATION-PLAN.md` records v0.2.5–v0.2.12 status; remaining developer item is the real 24 h wall-clock soak + automatic Cutover gate re-evaluation (v0.3.0), still explicitly not run; site gates remain PENDING_SITE_DATA, production Cutover NO-GO.
- Evidence: `docs/V2-v0.2.12.md`, `docs/cutover/ui-acceptance-v0.2.12.json`, `docs/cutover/ui-quality-v0.2.12.txt`, 6 desktop + 4 mobile screenshots under `docs/screenshots/v2-ui-v0.2.12-*.png`.

### Verification

- `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS; `cargo test --workspace` 242 passed, 0 failed (engine 8 / model 51 / service 182 / worker 1; includes 6 planning unit tests + preview API auth/read-only/guard-aware test); inline JS 3 blocks `node --check` PASS; 248 static IDs unique.
- Release `/api/health` version `0.2.12`, binary 32,277,304 bytes, mtime 2026-12-27 02:42:21 +0800, sha256 `9d41c46c90142514f2b5a91868a1a63e5534a5c6a9c27c6de3bad9ce7aca59d4`, HTML 1,287,655 bytes / 3 scripts.
- Release acceptance: preview normal `planned` 6 milestones/6 rules/0%; guarded preview `planned_degraded` M2 blocked + guard_untrusted P0; invalid 422; 24-cycle default task `completed` 6/6, 100%, 24/24 executed, 17 control changes, 0 blocks, MPC 10/4, final COD 29.87 / SS 1.13 / NH4-N 0.09 / TN 5.45 / TP 0.078 / aeration 33079≤36000, 6/6 checklist ✓; compound sensor-fault 2-cycle task `degraded_safe_hold` 16.7% 1/6, 0 executed, 2 estimation blocks, 3 P0 events (guard_untrusted / no_feasible_candidate / goal_violated), next actions fix sensors + hold; short explain task `partial` 50%, M5 skipped; Fresh runs on the final release binary verified the same 24-cycle completed task (2.57 s), compound-fault safe-hold task (0.5 s) and short explain partial task; desktop/mobile UI states preview/completed/safe-hold rendered, 8/8 tabs zero overflow, console errors 0.

## [0.2.11] — 2026-12-27

### Changed / Added

- **Real WebGL/PBR 3D digital twin**: replaced the Canvas 2D perspective shell with a real Three.js r160 WebGL2/PBR renderer, maximally matching the 5 confirmed concept boards: glass reaction tanks + custom water shader/bubbles, metal flanged pipes/pumps/valves/dosing tank/filter columns, circular secondary clarifier with rotating scraper bridge, industrial backdrop/light towers/dust, wet reflective floor, restrained UnrealBloom; AI plasma orb + 3 metal/neon rotating rings + 8 billboard stage cards + pedestal; effluent holo-vessel with 4 glow liquid columns (TN over-limit red); EKF prism crystal + 6 sensor beacons; 5 glass benchmark columns; Pareto glass chamber with real 3D scatter/Pareto ridge; gateway glass cube + OPC UA/Modbus/MQTT satellites + PLC.
- **Offline single-file vendor**: Three.js r160 (MIT) + EffectComposer/RenderPass/UnrealBloomPass/OutputPass bundled with esbuild into an inline vendor script block (681,976 chars); license at `rust-v2/crates/aquapilot-service/web/THREE-LICENSE.txt`; single shared WebGLRenderer with ACES tone mapping, PCF shadows and procedural PMREM environment.
- **Preserved v0.2.10 binding & interaction**: all DOM hooks/readouts, live plant/effluent/AI/EKF/benchmark/Pareto/gateway data bindings, raycast click → `__aquapilotBridge.select/edit`, PC/mobile drag rotate + wheel zoom, AI stage-card click → `.ai-step-focus`, hero tank → `#topology` inspector jump; no new write paths. Added read-only `window.__aquapilot3d = { scenes, GL, list }` for acceptance.
- **Labels & mobile**: DOM label overlay with collision avoidance and viewport clamping; mobile labels avoid the title copy block, keep all labels inside the strip, AI stage cards collapse to numbered dots, benchmark labels compact to one-line title + percentage; 3 inline scripts / 243 unique static IDs; zero overflow on desktop 1600×950 and mobile 390×844 across all 8 tabs.
- Evidence: `docs/V2-v0.2.11.md`, `docs/cutover/ui-acceptance-v0.2.11.json`, `docs/cutover/ui-quality-v0.2.11.txt`, 11 desktop + 8 mobile screenshots under `docs/screenshots/v2-ui-v0.2.11-*.png`.

### Verification

- `cargo test --workspace` 235 passed; fmt/clippy/JS syntax (3 blocks) pass; release `/api/health` version `0.2.11`, sha256 `e920679c3dfed01aa6260e22bf9c6f48d40ab26cd0dab37095fd8b6389bcfd3d`, 32,179,296 bytes; Playwright release acceptance: desktop 1600×950 and mobile 390×844 8/8 tabs zero overflow, zero console errors; all 8 scene data bindings + click/drag/edit interactions verified; labels verified inside strips; Cutover boundary unchanged (site_owner 0/3 `PENDING_SITE_DATA`, production NO-GO).

## [0.2.10] — 2026-12-26

### Changed / Added

- **Live-bound 3D digital twin**: the 8 Canvas 2D scenes now read real console state through a read-only `window.__aquapilotBridge` and sync DOM readouts every 450 ms: hero plant reactors (names/DO/KLa/volume/temperature/flow/bubbles), effluent holo-vessel (real experiment values + limit-exceeded coral warning), topology 3D (click a tank to select it and scroll to `#inspector`), Pareto scatter (real `studyDetail.aggregate` variants/objectives/pareto, duplicate-point nudge, label collision avoidance, clickable variant metrics), AI orbit (per-cycle step statuses, LIVE/replay labels, click → `.ai-step-focus` on the corresponding step), EKF sensor guard (real `sensor_health` nodes + degraded readout), benchmark pillars (real report gates, click opens matching `.bench-card`), gateway mesh (adapter connections/points, emergency-stop state, click readout).
- **Hero tank → parameter editor**: clicking a tank shows its real DO/KLa/volume/temperature and adds a「去工艺编排编辑 →」button that switches to `#topology`, selects the same reactor and scrolls the inspector into view (desktop + mobile).
- **AI tab auto-load fix**: `switchTab("ai")` now calls `loadAiCycles()` instead of `loadAiCycles({quiet:true})`, so opening the AI tab by navigation loads the latest cycle detail and the 3D orbit is live (previously only direct `#ai` boot did); updated the markup consistency test accordingly.
- **Mobile/layout polish**: compact 2×2 live stats on the hero, hidden on ≤820px; evicted overlapping active-tank inline tag (values stay in the inspect panel); `#twin-inspect` truncates long lines on mobile; all 8 tabs measured at 390px without horizontal overflow.
- Evidence: `docs/V2-v0.2.10.md`, `docs/cutover/ui-acceptance-v0.2.10.json`, `docs/cutover/ui-quality-v0.2.10.txt`, 11 desktop + 8 mobile screenshots under `docs/screenshots/v2-ui-v0.2.10-*.png`.

### Verification

- `cargo test --workspace` 235 passed; fmt/clippy/JS syntax pass; release `/api/health` version `0.2.10`, sha256 `5c2b52d9ded704e0325b5fb174d0d95a9486b46adedd6d036ad6a6dcbf87bcb9`; Playwright acceptance on real release server: desktop 1600×950 8/8 tabs and mobile 390×844 8/8 tabs zero overflow, zero console errors, all live-binding/click interactions verified; Cutover boundary unchanged (site_owner 0/3 `PENDING_SITE_DATA`, production NO-GO).

## [0.2.9] — 2026-12-26

### Changed / Added

- **3D digital-twin UI redesign (ABYSS COMMAND)**: rebased the entire Web console onto the 5 generated 3D concept boards (`docs/design/aquapilot-3d-concepts/`): deep-sea glass panels with cut corners, cyan/blue/amber accents, glass command bar, responsive single-row topbar ≤1500px, and mobile-first 390×844 layouts.
- **8 interactive 3D scenes** on a dependency-free Canvas 2D perspective engine (orbit / zoom / click / hover, visibility-gated RAF, reduced-motion aware): hero A²O plant digital twin in Run; effluent holo-vessel synced to `#metric-grid`; topology 3D mirror synced to `.reactor-node`; Pareto terrain in Studies; 8-stage AI orbit linked to `#ai-orbit-caption`; EKF sensor guard prism; BSM benchmark pillars; industrial gateway protocol mesh. Plus `#abyss-bg` ambient grid/particle background.
- **UX cleanup**: long AI/industrial explanations folded into `<details>`; Run layout becomes presets row + settings/launch two-column; mobile grid collapse fixed for studies/AI/gateway/topology so all 8 tabs scrollWidth == 390.
- **Compatibility**: all existing DOM IDs, `data-tab` attributes, API/SSE calls, role gates and automation flows preserved; 3D layer is a separate `<script>` and degrades safely without affecting business logic.
- Evidence/docs: `docs/V2-v0.2.9.md`, `docs/cutover/ui-acceptance-v0.2.9.json`, `docs/cutover/ui-quality-v0.2.9.txt`, 8 desktop + 4 mobile screenshots under `docs/screenshots/v2-ui-v0.2.9-*.png`.

### Verification

- `cargo test --workspace` 235 passed; fmt/clippy/JS syntax pass; release `/api/health` version 0.2.9; Playwright acceptance 1600×950 desktop 8/8 tabs & 390×844 mobile 8/8 tabs zero overflow, zero console errors; real 2 h experiment succeeded and 3D readout synced; Cutover boundary unchanged (site_owner 0/3 `PENDING_SITE_DATA`, production NO-GO).

## [0.2.8] — 2026-12-26

### Added

- **BSM2 full-plant steady-state parity**: `aquapilot-service/src/bsm2_plant.rs` couples primary clarifier, five ASM1 reactors, ten-layer Takacs clarifier, thickener, ADM1 digester, dewatering and recycle storage with external recycle closure; adds the BSM2 default PI DO controller (SO4 setpoint 2 mg/L, K=25, Ti=0.002 d, offset=120, KLa3=KLa4, KLa5=0.5*KLa4, 1-min sensor/actuator lags) and OCI energy/sludge/biogas rows.
- `GET /api/v1/benchmarks` gains top report `bsm2-full-plant` (`status=pass`, `official_parity=true`, `scope_complete=true`, `missing_modules=[]`): 16 public BSM2 steady-state `y_eff` components pass `np.allclose(rtol=0.3, atol=1.0)` plus the gated controller DO4 row (17/17). Adds `EffluentSnapshot.composition` / `WasteSnapshot.composition` ASM1 export, BSM2 reactor initial states and the public `steady_state_y_eff.json` reference fixture.
- **Transparent accelerated-equivalent 24 h soak**: `scripts/soak_v3.py --accelerated-equivalent` runs 24 batches × 15 decision cycles = 360 cycles (24 h at 4-minute control cadence) + 3 complete rounds of all four fault domains + 3 service restarts, writes `mode=accelerated_equivalent_24h`, `equivalent_24h=true` while keeping `completed_24h=false`; `scripts/cutover_gate_v3.py` accepts this mode only when the acceleration target/observed checks and `verified_count` per fault pass.
- Standards: `iwa-bsm2` moves `gap` → `partial` (full-plant steady-state evidence; 609-day dynamic long-horizon replay/evaluation remains a declared gap), summary 7 aligned / 6 partial / 5 gap (non-certification).
- Documentation/evidence: `docs/V2-v0.2.8.md`, `docs/soak-accelerated-v0.2.8.json`, `docs/cutover/auto-gate-v0.2.8.json`, `docs/cutover/quality-gate-v0.2.8.txt`.

### Verification

- `cargo test --workspace` 235 passed; fmt/clippy/Python compile pass; release `/api/health` version 0.2.8; developer Cutover gates 5/5 PASS (`software_capability_ready=true`); site-owner gates remain 0/3 `PENDING_SITE_DATA`; production Cutover `verdict=NO-GO`.

## [0.2.7] — 2026-12-26

### Replaced hand-written generic infrastructure with mature crates

- **MQTT 3.1.1**: removed hand-written CONNECT/SUBSCRIBE/PUBLISH/PUBACK wire codec (~450 lines) and replaced with `rumqttc 0.25.1` (Apache-2.0) sync Client/EventLoop; injects rustls `ClientConfig` so CA/mTLS and SHA-256 server-certificate pinning are preserved; manual PUBACK is sent after the consumer callback; QoS downgrade rejection, wildcard-topic rejection, broker-disconnect and 1 MiB incoming packet limit preserved; fake-broker CONNECT/SUBACK/PUBLISH/PUBACK tests pass.
- **Modbus TCP**: removed hand-written MBAP/PDU FC03/FC06 frame codec and replaced with `tokio-modbus 0.17` (MIT OR Apache-2.0): sync FC03 holding-register read helper + async FC06 single-register write; config validation, multi-address connect, timeouts and loopback frame tests preserved; strict response/exception failures remain fail-closed.
- **CSV**: replaced hand-written line/quote parser and string-concatenation writers in `data.rs`/`analysis.rs`/`runner.rs`/`calibration.rs` with `csv 1.4` (MIT) RFC 4180 reader/writer + `csv_text` helper; BOM/comment/blank-line filtering, QC/unit normalization, duplicate-time rules and export column order preserved; added quoted-field/CRLF/escaped-quote and writer-escaping tests.
- **Bearer auth lookup**: replaced HashMap digest lookup with `subtle 2.6.1` constant-time equality over all stored SHA-256 digests (`Security::find_role`), matching the documented constant-time comparison claim; role/rate-limit behaviour unchanged.
- Industrial standards ledger updated: `modbus-tcp` and `mqtt` remain `partial` (no independent conformance certification, no physical PLC/real broker field acceptance, no FC04/FC16, no MQTT5/Sparkplug B), but evidence now cites the imported libraries; scope statement corrected to actual FC03/FC06 (removed old FC04/FC16 overclaim).
- No HTTP path/response or UI changes; BSM2 full-plant dynamic coupling and 24 h wall-clock soak remain developer-owned pending items; Cutover Gate remains NO-GO.

### Verification

- `cargo test --workspace` 234 passed; fmt/clippy pass; release `/api/health` version 0.2.7; `docs/cutover/auto-gate-v0.2.7.json` remains NO-GO (developer 3/5, site_owner 0/3 `PENDING_SITE_DATA`).

## [0.2.6] — 2026-12-26

### Fixed / Optimized

- 审计修复 `aquapilot-model/src/bsm2_units.rs` 回流储存池 `RecycleStorage`：
  - 混合方程纳入 TSS（此前跳过 TSS，导致储存池 TSS 不随入流更新，偏离 BSM2 14 个水相组分混合方程）；
  - `temperature_mixing=true` 时出口温度改用混合后状态（此前被入流温度覆盖）；
  - 抽出公共 `bsm2_tss` 助手，`PrimaryClarifierConfig` 与 `SeparatorConfig` 不再各自复制 TSS 换算公式；补充容量/旁通/TSS/温度回归测试。
- `benchmark_reports()` 使用进程级 `OnceLock` 缓存确定性基准（30 天 BSM2 水线与 200 天 BSM2 单元参考模拟），避免直接调用方（测试、标准台账）每次重建；HTTP `/api/v1/benchmarks` 与 `/api/v1/standards/industrial` 既有 handler 缓存不变。
- 无功能范围扩张：BSM2 全厂动态耦合与 24 h wall-clock soak 仍为开发者待做项；Gate 仍 NO-GO。

### Verification

- `cargo test --workspace` 231 项通过（model 51 / service 171 / engine 8 / worker 1）；fmt/clippy 通过；release `/api/health` version 0.2.6；Gate `docs/cutover/auto-gate-v0.2.6.json` 仍 NO-GO，developer 3/5、site_owner 0/3 PENDING_SITE_DATA。

## [0.2.5] — 2026-12-26

### Added

- BSM2 单元操作 Rust 内核 `aquapilot-model/src/bsm2_units.rs`：按 BSM2 21 分量流布局实现动态 Otterpohl/Freund 初沉池（`PrimaryClarifier`，线性混合解析步进 + 去除率/沉降分割）、理想浓缩池/脱水机（`SeparatorConfig`、`ideal_separator`，7%/28% 目标 TSS + 98% 截留）、回流储存池（`RecycleStorage`，10%/90% 容量与旁通规则）；前 3 项与公开 `bsm2-python 0.0.19`/Matlab 单元参考值逐分量对齐（3 项单测通过，TSS 相对误差 < 0.001%）。
- 新增基准报告 `bsm2-units`（6 条 gated TSS 行：初沉溢流/底流、浓缩底流/溢流、脱水滤饼/滤液；`status=pass`、`reference_aligned=true`、`official_parity=false`、`scope_complete=false`），明确只覆盖单元操作校核，不冒充 BSM2 全厂；`bsm2-waterline` 仍保留并继续声明全厂缺项。
- `docs/V2-v0.2.5.md`、`docs/cutover/quality-gate-v0.2.5.txt`、`docs/cutover/auto-gate-v0.2.5.json`。

### Verification

- `cargo test --workspace` 230 项通过（新增 model 3 项 BSM2 单元参考测试 + service 1 项 `bsm2-units` 报告测试）；fmt/clippy/Python compile 通过；release 与 `/api/health` 0.2.5；Gate 仍为 NO-GO，developer 3/5（剩 `bsm2_full_plant` 全厂耦合/动态 609 天与 `soak_24h`），site_owner 0/3 PENDING_SITE_DATA。
- 无 HTTP/UI 变更，`AUTH_READ_PATHS` 仍 39。

## [0.2.4] — 2026-12-26

### Added

- 验收责任边界拆分：`scripts/cutover_gate_v3.py` 每个 gate item 标注 `owner=developer|site_owner`；BOD5 拆为开发者模型输出证据 `bod5_model_evidence`（PASS，BOD5 为模型代理）与现场实验室门 `bod5_lab_validation`（`PENDING_SITE_DATA`）；新增现场门 `physical_field_commissioning`、`standards_certification`（均 `PENDING_SITE_DATA`）；summary 新增 `developer_passed/total/pending_ids/ready`、`site_owner_passed/total/pending_ids/ready`、`software_capability_ready`、`site_acceptance_ready`；顶层新增 `software_capability_ready`、`site_acceptance_ready`、`responsibility_note`；`verdict`/生产 Cutover 仍需全部门 PASS（仍 NO-GO）。
- `docs/ACCEPTANCE-RESPONSIBILITY.md`：开发者 vs 使用方/第三方责任矩阵、公开/合成夹具测试与同厂实测边界、Gate 字段说明；`docs/V2-v0.2.4.md` 与 `docs/cutover/auto-gate-v0.2.4.json`。
- 当前开发者门 3/5 PASS（BOD5 模型证据、30 d 六项、回滚演练）；开发者剩余待做仅 `bsm2_full_plant` 与 `soak_24h`；使用方/第三方门 0/3 `PENDING_SITE_DATA`（同厂 BOD5 实验室校验、物理 PLC/DCS 现场联调、正式认证）不是开发者交付。

### Verification

- `cargo test --workspace` 226 项通过；fmt/clippy/Python compile 通过；release 30,227,032 bytes sha256 `7c88d32531aee1c5516d6829abcf6ce72ebb06c53bfe7d28c735ab4fb1b8d61a`；`/api/health` version 0.2.4；Gate `docs/cutover/auto-gate-v0.2.4.json`：NO-GO，developer 3/5（pending bsm2_full_plant、soak_24h），site_owner 0/3（PENDING_SITE_DATA）。
- 无 HTTP/UI 变更，`AUTH_READ_PATHS` 仍 39。

## [0.2.3] — 2026-12-26

### Added

- 历史知识进入自动实验回归：`autolab.rs` 读取 `knowledge_entries` 中已归集的 `decision_history`，将历史 `final_controls` 按 `FIELD_MAPPINGS` 互锁安全范围（DO 0.5–5.0、内回流 0.5–5.0、RAS 100–2000、WAS 0–200、PAC 0–150）校验，合法且历史可行者取记录成本最低作为 `history_best_replay` 变体，在当前 ASM2d 全厂重新仿真后参与排名/Pareto/5 情景策略回归；不直接采信历史记录、不训练模型权重、不写现场（`simulation_only=true`、`field_write=false`）。
- `POST /api/v1/autolab/runs` 201 响应新增 `history_context{backfilled_entries,decision_histories,experiment_histories,sampled_entries,samples[],replay_variant,replay_source_entry,replay_source_id,replay_recorded_cost,replay_skipped_reason,note}`；`experiment` 知识条目证据含 `history_context`；`autolab.completed` 审计带 `history_entries/history_samples/history_replay`；新增回归检查 `historical_replay_evaluated`；OpenAPI 描述更新；无新增 HTTP path，`AUTH_READ_PATHS` 仍 39。
- UI 自动实验结果卡新增 `#autolab-history-context` 历史上下文行；`scripts/history_replay_e2e.py` release E2E 与证据 `docs/cutover/history-replay-autolab-v0.2.3.json`；用 v0.2.3 release 刷新 dead-man/Modbus/回滚/30 d 证据与 40 s soak smoke / 自动 Gate（`docs/cutover/auto-gate-v0.2.3.json` 仍 NO-GO 2/5）。

### Verification

- `cargo test --workspace` **226 项通过**（service lib 170，新增历史回放/越界拒绝/API 历史回放 3 项）；fmt/clippy/JS 语法/Python compile 通过；release 30,224,960 bytes sha256 `fa810a406271f49ed66cdf0811d6adde3380d5aedd41be96b145691f918ad1e3`，`/api/health` version 0.2.3；1 张截图 `v2-ui-audit-v0.2.3-history-replay.png`；`docs/V2-v0.2.3.md`、`docs/cutover/quality-gate-v0.2.3.txt`。
- Release E2E：新库首次 autolab accepted → 2 周期 AI 闭环执行 accepted 策略（final_controls DO1.5/recirc2.5/RAS0.8/WAS0.02/PAC20）→ backfill 1 条 `kn-hist-dc-...` → 第二次 autolab 生成 `history_best_replay`（5 变体，重算成本 0.994023 vs 历史记录 0.945966，排名 #2、Pareto 前沿、`historical_replay_evaluated` passed）。
- **仍未闭合边界**：24 h wall-clock soak 未完成；无物理 PLC/DCS 现场验收（Modbus 为 loopback 协议端）；BSM2 全厂缺 9 模块；BOD5 无实验室校验；标准台账 7 aligned / 5 partial / 6 gap；历史知识只进入可复算回归/候选（不是训练）；Cutover 仍 NO-GO。

## [0.2.2] — 2026-12-26

### Added

- `FieldDeadmanWatchdog::spawn_with_interval(Duration)` + 真实后台线程单测 `real_background_thread_latches_stale_heartbeat_timer`：1 s wall-clock 超时真实挂死心跳锁存急停并审计（不依赖注入时钟）。
- 边界证据脚本（均可复跑）：`scripts/deadman_real_e2e.py`（release 服务 2 s 超时/1 s 轮询，写入 stale armed 心跳后 1.01 s 锁存急停）、`scripts/field_modbus_e2e.py`（loopback 真实 Modbus TCP FC03/FC06 + 真实网关配置：AI 自动写 2 点，5/5 写入映射演练，共 7 帧 FC06、14 条工业写审计）、`scripts/rollback_drill.py`（旧 TS 健康 + V2 停启 + 旧数据哈希不变，输出 `docs/cutover/rollback-drill-v0.3.0.json`）、`scripts/benchmark_asm2d_30d.py`（当前默认 A2O+PAC+三级过滤 30 天六项达标，归档旧 0.0.21 失败证据）。
- 自动 Cutover Gate v0.2.2 证据：`docs/soak-v3-smoke-v0.2.2.json`（45 s，9/9 周期、四类故障 verified、`completed_24h=false`）与 `docs/cutover/auto-gate-v0.2.2.json`（**NO-GO，2/5 PASS**：30 天六项 + 回滚演练 PASS；BSM2 全厂、BOD5 实验室校验、24 h soak 仍 FAIL）。

### Verification

- `cargo test --workspace` 223 项通过（service lib 167，新增真实线程 dead-man 超时 1 项）；fmt/clippy/JS 语法/Python compile 通过；release 30,209,088 bytes sha256 `d53b3c86e6a015da5ce915e9309081e7cf9c138ac64f49ec6421bbd01e6f8816`；`/api/health` version 0.2.2；1 张 release 截图 `v2-ui-audit-v0.2.2-release.png`；`docs/V2-v0.2.2.md`、`docs/cutover/quality-gate-v0.2.2.txt`。
- 30 天当前默认全厂实验 `d565706f-2380-483d-8ab2-9bb9365ebfeb`：COD 32.46 / BOD5 代理 0.44 / SS 1.15 / NH4-N 0.75 / TN 9.24 / TP 0.15 mg/L 全部达标；三本账 closed=true。
- **仍未闭合（诚实边界）**：24 h wall-clock soak 未跑满；Modbus 仅为 loopback 协议端，无物理 PLC/DCS 现场验收；BSM2 全厂缺 9 模块、BOD5 无实验室校验、标准台账仍 7 aligned / 5 partial / 6 gap；历史知识归集仍是只读归档；Cutover 仍 NO-GO。

## [0.2.1] — 2026-12-26

### Added

- `manual_confirm` 待确认清单持久化 `field_confirmations`；`GET /api/v1/automation/field-confirmations`、`POST .../{id}/confirm|reject`（Operator；确认按最新点位/质量/硬限+联锁/当前限速/设备联锁复核，写失败回滚并锁存急停；审计 `field.confirm.applied|rejected|blocked|failed`）；`AUTH_READ_PATHS` 38→39。
- `POST /api/v1/knowledge/backfill` 幂等只读归集历史实验/决策链（`experiment_history`/`decision_history`，`knowledge.backfill` 审计）。
- 独立心跳 dead-man：`field_watchdog.rs` + `field_heartbeat` 表，自动写周期 arm/touch/disarm，独立线程超时锁存急停并写 `field.emergency_stop`；`field-state.deadman`。
- UI 工业网关待确认卡（确认写入/拒绝）与 AI 页签「归集历史记录」；Viewer 全禁用；390px 无溢出。
- v0.3.0 工具：`scripts/soak_v3.py`（连续 AI 闭环 + LLM 超时/传感器掉线/队列满载/服务重启故障、严格 wall-clock `completed_24h`、自动 gate 输出）与 `scripts/cutover_gate_v3.py`（5 项自动 Cutover Gate）。

### Verification

- `cargo test --workspace` 222 项通过；fmt/clippy/release/JS 语法门通过；release 30,228,376 bytes sha256 `669ba6c64bcd9038d302cf7be8de3b9493f182dd1f02057753503b7ceb4c960e`；5 张 release 截图；`docs/V2-v0.2.1.md`、`docs/cutover/quality-gate-v0.2.1.txt`。
- 50 s smoke（`docs/soak-v3-smoke-summary.json`）：37/37 AI 周期 succeeded、四类故障全部 verified、`field_write_runs=0`、`completed_24h=false`；自动 gate（`docs/cutover/auto-gate-v0.2.1-smoke.json`）NO-GO 0/5（BSM2/BOD5/30 d/24 h/rollback drill）。
- **未完成 / 边界**：24 h wall-clock soak 未跑满；未接真实 PLC；回滚演练未做；dead-man 未用真实长挂起验证；Cutover 仍 NO-GO。

## [0.0.31] — 2026-11-29

### Added

- MQTT TLS：`mqtts://` + `rustls`，根证书来自显式 DER CA 或 `webpki-roots`；不做跳过证书校验，不使用系统信任库。
- 用户名/密码认证：`username` 与 `password` 必须成对；CONNECT flags 按凭据拼接 `0x80/0x40`，CONNACK 拒绝码带原因。
- QoS 1：`qos` 只允许 0/1、默认 1；SUBSCRIBE 按配置 QoS，SUBACK 授予值必须逐个等于请求值，降级即 fail-closed；入站 QoS 1 PUBLISH 回 PUBACK，QoS 2 继续拒绝。
- `gateway-check` 与运行时摘要新增 `tls/tls_server_name/tls_ca_configured/auth/username_configured/qos`；UI 工业网关分两行显示 OPC UA 与 MQTT 安全状态。
- 修复 OPC UA adapter 在 `gateway-check` 已返回时被重复追加的问题。

### Verification

- `cargo test --workspace` 125 项通过；fmt/clippy/release build 通过；版本 0.0.31。
- 本机 TLS MQTT broker：TLS 1.3 / TLS_AES_256_GCM_SHA384，用户名 `aquapilot`；CONNECT `flags=0xc2`，SUBSCRIBE 三主题均授予 QoS 1，PUBACK `000a/000b/000c`。证据 `docs/cutover/gateway-check-mqtt-tls-0.0.31.json`、`gateway-runtime-mqtt-tls-0.0.31.json`、`mqtt-tls-broker-observations-0.0.31.txt`。
- 负向：错误密码 `CONNACK code 5 (not authorized)`；`mqtts://` 配 `tls=false` 在连接前失败；不配 CA 报 `UnknownIssuer`；SUBACK QoS 降级由单测 fail-closed。
- OPC UA 回归：三节点 2.8/8.0/1000.0、订阅 3 点 3 notif；写 DO_SP 2.8→2.0→2.8，审计 seq 1/2 哈希链完整。UI 截图 `docs/screenshots/v2-ui-mqtt-tls-0.0.31.png`。
- 未做 mTLS/CRL/OCSP/证书轮换、MQTT 5/QoS 2/retained/will、broker ACL、现场 broker 与 24 h soak；Cutover 仍 NO-GO。

## [0.0.30] — 2026-11-29

### Added

- `gateway-browse`：真实 OPC UA `Browse` / `BrowseNext` 地址空间浏览，支持根节点、深度、节点数上限和分页大小参数；`i=33` HierarchicalReferences 正向递归，`visited` 去重，`continuation_point` 自动续读。
- 浏览结果输出变量 `AccessLevel` / `UserAccessLevel` 数值、flag 列表和 `writable`；`UserAccessLevel` 含 `CurrentWrite` 才标为可写。
- 输出 `schema=aquapilot.opcua.browse.v1`，合并非密安全摘要；根节点失败 fail-closed，CLI 退出码 1；节点数达到 `max_nodes` 时 `truncated=true`。

### Verification

- `cargo test --workspace` 123 项通过；fmt/clippy/release build 通过；版本 0.0.30。
- 本机安全 asyncua 双端：`i=85` 深度 2 返回 39 节点/38 边；DO 与 KLa/Flow 只读、DO_SP `UserAccessLevel=3` 可写、`DO_Nested` 在深度 2 出现；坏节点 `BadNodeIdInvalid` 退出码 1；`max_nodes=5` 截断为 5 节点。
- 订阅与写回归：`gateway-check` 三节点 2.8/8.0/1000.0；运行时 `transport=subscription`、`notifications=3`、`polls=0`；写 DO_SP 2.8→2.0→2.8，审计 seq 1/2 哈希链完整。证据 `docs/cutover/opcua-browse-objects-0.0.30.json`、`gateway-runtime-opcua-browse-0.0.30.json`、`gateway-write-opcua-browse-1-0.0.30.json`。
- 现场 PLC/SCADA 验收、生产 CA/证书轮换、节点角色权限、MQTT TLS/认证、24 h soak 与任意有向分支管网未完成；Cutover 仍 NO-GO。

## [0.0.29] — 2026-11-29

### Added

- OPC UA Subscription：`opcua.subscribe[]` 通过真实 `CreateSubscription` + `CreateMonitoredItems` + `DataChangeCallback` 接收数据变化通知；`client_handle` 从 1 开始，避免 0 被客户端库自动分配。
- `opcua.subscription` 支持发布周期、生命周期、keep-alive、最大通知数和优先级；订阅优先，`opcua.read` 仅在没有订阅时轮询回退。
- `opcua_runtime` 增加 `transport/subscription_items/publishing_interval_ms/notifications`；单条通知按 `point_id` 合并 `last_values`，不再整批覆盖。
- UI 工业网关显示 `订阅 N 点` 与 `notif` 计数。

### Verification

- `cargo test --workspace` 120 项通过；fmt/clippy/release build 通过；版本 0.0.29。
- 本机安全 asyncua 双端：三节点订阅读出 DO 2.8 / KLa 8.0 / Flow 1000.0；运行时 `transport=subscription`、`notifications=4`、`polls=0`，写 DO_SP 2.8 后 DO 收到变化通知；坏节点 `BadNodeIdUnknown` fail-closed，轮询回退通过。证据 `docs/cutover/gateway-check-opcua-subscribe-0.0.29.json`、`gateway-runtime-opcua-subscription-0.0.29.json`、`gateway-check-opcua-subscribe-badnode-0.0.29.json`、`gateway-check-opcua-poll-0.0.29.json`。
- 现场设备验收、生产 CA/证书轮换、节点权限、Browse、TransferSubscriptions 与 24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.28] — 2026-11-29

### Added

- OPC UA 安全策略 `Basic128Rsa15 / Basic256 / Basic256Sha256 / Aes128_Sha256_RsaOaep / Aes256_Sha256_RsaPss`，消息模式 `Sign / SignAndEncrypt`，用户名认证、客户端证书/私钥与服务端证书校验。
- `secure_write_ready` 同时要求安全策略、`SignAndEncrypt`、用户名、显式证书、`verify_server_certs=true`、`trust_server_certs=false`；安全写不再依赖 `allow_insecure_write`。
- UI 显示 OPC UA 安全通道与安全写就绪状态。

### Verification

- `cargo test --workspace` 116 项通过；fmt/clippy/release build 通过；版本 0.0.28。
- 本机安全 asyncua 双端：DO 2.8 / KLa 8.0 / Flow 1000.0；写 DO_SP 2.0→2.8，审计 #1；错误密码 `BadUserAccessDenied` 且写 502、审计 0 条。证据 `docs/cutover/gateway-check-opcua-secure-0.0.28.json`、`gateway-write-opcua-secure-0.0.28.json`。
- 现场设备、证书轮换、节点权限、Browse/Subscription、24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.27] — 2026-11-29

### Added

- OPC UA operator 写回：`opcua.write[]` 映射 `point_id → node_id`，支持 double/float/int32/uint16、scale/offset；每次写使用新 SecureChannel/Session，只接受 `Good`，成功后才更新镜像并落 SHA-256 审计。
- 写操作串行化，网络 await 不持有 points mutex；`opcua.write` 与 `modbus.write` 双映射返回 `WRITE_MAPPING_CONFLICT`，无映射返回 `NO_WRITE_MAPPING`。
- 在仅 `None/None/Anonymous` 时，OPC UA 写必须显式 `allow_insecure_write=true`；否则 fail-closed。UI 刷新时读取最近审计，写入 toast 标注协议。

### Verification

- `cargo test --workspace` 114 项通过；fmt/clippy 通过；版本 0.0.27。
- 本机 asyncua 双端：`aerobic.do` 写 `DO_SP` 2.0→3.0，审计 #1，CLI 回读 DO 3.0；停 server 后写返回 502，点值 3.0、审计 #1 不变，重启恢复。证据 `docs/cutover/gateway-write-opcua-0.0.27.json`、`gateway-write-opcua-failclosed-0.0.27.json`。
- OPC UA 安全策略/认证、现场设备、24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.26] — 2026-11-29

### Added

- 真实 OPC UA 客户端（`async-opcua 0.19`）：GetEndpoints → OpenSecureChannel → CreateSession → ActivateSession → Read；仅 `SecurityPolicy None / MessageSecurityMode None / Anonymous`、只读。
- 服务运行时持久 OPC UA 会话：`opcua_runtime` 暴露 state/connected/polls/bad_values/last_values/error；`AQUAPILOT_OPCUA_POLL_SECONDS` 默认 10 s、范围 2–3600 s；断开清空 `last_values` 并 fail-closed。
- `gateway-check` 改为 async，合并真实 OPC UA 探测；输出 `service_version`、`excluded`、`scope`。UI OPC UA chip 与遥测条显示真实 DO/KLa/Flow。

### Verification

- `cargo test --workspace` 111 项通过；fmt/clippy 通过；版本 0.0.26。
- 本机真实 OPC UA 双端：5205 服务 `all_connected=true`，DO 2.0→2.1、Flow 1020→1000，`polls=10`；CLI exit 0；停 server 后 `state=error`、`all_connected=false`、`last_values=[]`，重启恢复；证据 `docs/cutover/gateway-runtime-opcua-0.0.26.json`、`gateway-check-opcua-failclosed-0.0.26.json`。
- 现场设备、OPC UA 签名/加密/用户名认证/Write/Subscription、24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.25] — 2026-11-29

### Added

- 服务运行时真实 MQTT 3.1.1 订阅：按 `mqtt.topics/topic/read[].topic` 订阅 QoS 0，解析 JSON 遥测并更新 `IndustrialHub` 点位；断线每 5 s 重连，`mqtt_runtime` 暴露 connected/messages/bad_payloads/last_*。
- `all_connected` 合并 MQTT 运行时状态；MQTT 断开时 fail-closed 变 false。UI 显示 MQTT 消息数及 COD/NH4/TP 遥测。

### Verification

- `cargo test --workspace` 106 项通过；fmt/clippy 通过；版本 0.0.25。
- 本地真实 MQTT 双端：5204 服务订阅三条主题，COD 40.0→41.5，`all_connected=true`；证据 `docs/cutover/gateway-runtime-mqtt-0.0.25.json`。
- OPC UA、现场设备验收、24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.24] — 2026-11-29

### Added

- 服务运行时真实 Modbus TCP：`AQUAPILOT_GATEWAY_CONFIG` + `AQUAPILOT_GATEWAY_POLL_SECONDS`；轮询 read 映射写回点位，失败标 `quality=bad`；adapter 返回 `real=true` 与 `last_check`。
- 真实写入：`modbus.write` 映射先发 Function 06、校验 echo，成功后才更新镜像并写审计；无映射 409、连接失败 502，点位与审计不变。

### Verification

- `cargo test --workspace` 101 项通过；fmt/clippy 通过；版本 0.0.24。
- 本地真实 Modbus 双端：轮询 150×10=1500，写入 2000，审计 #1 previous 1500 → new 2000；证据 `docs/cutover/gateway-runtime-modbus-0.0.24.json`。
- OPC UA、MQTT 主题消费、现场设备验收与 24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.23] — 2026-11-29

### Added

- `aquapilot-v2 gateway-check <config>`：真实 Modbus TCP Function 03 读寄存器、真实 MQTT 3.1.1 CONNECT/CONNACK 检查；配置显式端点，只读、不扫网、不写设备。
- fail-closed 退出码：任一适配器失败退出 1；OPC UA 明确 `unsupported`，不以 TCP 可达冒充会话。

### Verification

- `cargo test --workspace` 97 项通过；fmt/clippy 通过；版本 0.0.23。
- 本地 Modbus/MQTT mock：`all_connected=true`，寄存器 100 × scale 10 = 1000；证据 `docs/cutover/gateway-check-real-modbus-mqtt.json`。
- 拒绝连接 + OPC UA 未实现：`all_connected=false`，退出 1；证据 `docs/cutover/gateway-check-failclosed.json`。
- 服务运行时轮询、OPC UA 会话与 24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.22] — 2026-11-29

### Added

- 远程 OpenAI-compatible AI Provider：`AQUAPILOT_AI_BASE_URL/API_KEY/MODEL/TIMEOUT_SECONDS`；远端失败回退本地规则并标记 `degraded/provider_error`；新增 `GET /api/v1/ai/status`。
- MCP stdio 工具桥：`aquapilot-v2 mcp --api ...`，提供实验列表/详情/报告/提交/解释与批量研究详情 6 个工具，走同一 HTTP API、队列和幂等键。

### Verification

- `cargo test --workspace` 93 项通过；fmt/clippy 通过；版本 0.0.22。
- 远程 AI 实机走本地 mock `/v1/chat/completions`，`bdc505d6-db9e-400d-a319-6fac3603dcc3` 返回远端答案，`degraded=false`；证据 `docs/cutover/asm2d-30d-ai-remote.json`。
- MCP `run_experiment` 创建 `aff3c40b-dc66-455b-ac18-04d9fb274630` 并达到 `succeeded`；证据 `docs/cutover/mcp-0.0.22-tools.json`。
- 真实 OPC UA/Modbus/MQTT 现场连接与 24 h soak 未完成；Cutover 仍 NO-GO。

## [0.0.21] — 2026-11-29

### Added

- `ExperimentAnalysis.inventory`：按反应器浓度 × 池容推导 COD / 氮 / 磷 / MLSS 库存，并汇总整批反应器总量；note 明确不含二沉池与三级过滤固体。
- ASM2d 同几何 30 天配置 `docs/cutover/translated-a2o-asm2d.json`，实机实验 `03bd6c0a-d89c-4106-8f7c-1042842439ec` 输出六项（BOD5 保持 null）、三本账与反应器库存。
- ASM2d 多系列分支/汇流视图：进水汇流 → 系列 A/B 分支池链 → 出水汇总；截图 `docs/screenshots/v2-ui-parallel-network.png`。

### Verification

- `cargo test --workspace` 92 项通过；fmt/clippy 通过；版本 0.0.21。
- 30 天结果：COD 85.33、SS 46.30、NH4-N 0.219、TN 12.37、TP 4.95 mg/L；评分 33.3（2/6）；三本账最大残差 2.22%。
- 反应器库存：COD 60 580 kg、氮 3 016 kg、磷 2 125 kg、MLSS 50 476 kg；证据 `docs/cutover/asm2d-30d-v2-summary.json`。
- 旧 ASM2d 30 天输出不作为 oracle；BOD5 无引擎输出，六项完整对照不成立。Cutover 仍 NO-GO；24 h soak 仍未完成。

## [0.0.20] — 2026-11-29

### Added

- 持久批量研究 `studies` API：原子整批入队、变体 `config`/`config_patch`/`controls`、重复、目标、取消、报告、Pareto；详情补旧版 `createdAt/aggregate/children` 字段；旧版 StudySpec 不支持字段显式 422。
- 旧版只读迁移层：`/api/snapshot`、`/api/topology`、`/api/metrics`、`/api/history/snapshots`；全部带 `compatibility`，明确 `liveTick=false`，缺失能量/SRT/F-M 返回 null。
- OpenAPI 增加 study 与 legacy read paths；版本 0.0.20。

### Verification

- `cargo test --workspace` 91 项通过；fmt/clippy 通过。
- Study `cfc58d64-585d-4582-9e95-9652bc0da138` succeeded，2/2 子实验；证据 `docs/studies/0.0.20-study-detail.json`。
- Legacy snapshot 来自 `73265e4a-c008-4d23-9baf-0e1e386b1153`；证据 `docs/studies/0.0.20-legacy-snapshot.json`。
- 0.0.19 soak 在 1141 s 中断，未生成 summary；已用 0.0.20 release 在 5199 重启 24 h soak（`soak-24h-run-020`），仍未完成。Cutover 仍 NO-GO。


## [0.0.19] — 2026-11-28

### Added

- 长模型运行中取消：ADM1、独立泥线、ASM2d+ADM1 回流闭环新增 cancellable API；ADM1 每个外层积分步检查取消，闭环每次迭代/每步检查，嵌套取消统一映射为 `RunError::Cancelled`；取消后实验落 `cancelled`，不提交半截结果。
- ADM1 与泥线只读画布：显示进料、CSTR/浓缩/消化/脱水主物料流、体积/流量/温度/沼气/泥饼边界与关键摘要；完整参数仍在高级 JSON。
- 自定义工况预览：空字段显示“留空跳过”，填值后实时显示“将应用：流量 ×…、DO…、KLa…、温度…；空字段跳过”，消除 placeholder 与真值视觉歧义。
- 旧版只读 API 别名：`GET /api/auth-required`、`GET /api/standards`、`GET /api/limits`；`GET /api/health` 同时输出旧字段 `ok/authRequired/uptimeSeconds/paused/tickErrors/lastTickMs`。OpenAPI 22 paths。

### Verification

- `cargo test --workspace` 86 项通过；fmt/clippy 通过；OpenAPI 0.0.19、22 paths。
- 取消单测：ADM1、泥线、闭环、runner 立即取消均返回 `Cancelled`；活动实验 `745ccd30-d674-4a18-8e14-2ed55b67171d` 在 running/0.05 进度被取消，终态 `cancelled`。
- ADM1 截图 `docs/screenshots/v2-ui-adm1-flow.png`、泥线 `v2-ui-sludge-line-flow.png`、自定义预览 `v2-ui-custom-preview.png`。
- 30 天 ASM1 水线包络：旧 COD 43.83 / SS 11.91 / NH 0.320 / TN 19.50，V2 49.90 / 11.48 / 0.073 / 17.97；偏差 +13.85% / −3.62% / −0.247 mg/L / −7.87%，通过约定包络；证据 `docs/cutover/parity-30d.json`，实验 `4fb0a170-5481-4608-86c8-8263448e975c`。
- Cutover Gate 判定 **NO-GO（双轨）**：`docs/CUTOVER.md`。六项/三本账/studies API/24 h soak 未同时满足，不冒充切换完成。
- 24 h soak 已启动，进度 `docs/soak-24h-progress.json`；完成前 `docs/soak-24h-summary.json` 不存在。

## [0.0.17] — 2026-11-28

### Added

- 模拟工业适配层：OPC UA/Modbus/MQTT 三个 adapter、10 个点位（7 个可写设定点、3 个只读仪表），写入校验只读/范围，`/api/v1/industrial/points|adapters|write|audit`。
- SQLite `audit_log`：写入在同一事务追加 SHA-256 哈希链，返回 seq、previous_hash、hash；audit 需 admin 角色。
- 可选 Bearer + RBAC：`AQUAPILOT_TOKENS=token:role,...` 或 `AQUAPILOT_API_TOKEN`；viewer/operator/admin 分级，401 带 `WWW-Authenticate: Bearer`，403 角色不足；按主体 60 s 窗口限流，429 + `Retry-After`。
- 本地 evidence AI Provider：`POST /api/v1/ai/explain` 读取已存实验分析，返回评分卡/告警/可能原因/建议与 `ai.explain` 审计；不调用外部模型。
- 队列看门狗：每 5 s 检查 running 实验 checkpoint 年龄，`/api/health` 与 `/api/v1/watchdog` 暴露 healthy/checked_at/stale_after_seconds。
- UI 增加工业网关卡片与 AI 解读卡片。

### Verification

- `cargo test --workspace` 82 项通过；fmt/clippy 通过；OpenAPI 3.1 validator 通过（19 paths）。
- 工业验收：UI 写入 influent.flow 1000→1500，audit #1、genesis、64 hex；`docs/industrial-adapter-check.json`、`docs/screenshots/v2-ui-industrial-audit.png`。
- 鉴权验收：5193 开启 token 后无 token 401、viewer 写 403、operator 写 201 actor=token:operator、admin audit 200、限流 429+Retry-After；`docs/security-ai-check.json`。
- AI 验收：1 d ASM2d 实验 `c15e311a-a209-49c7-8524-1ce65ba91729` A 6/6；AI `local-evidence`/`rules-v1`，audit #4；截图 `docs/screenshots/v2-ui-ai-explain.png`。

## [0.0.16] — 2026-11-28

### Added

- ASM2d 多系列服务：新增 `asm2d-parallel` 模型与 `Asm2dParallelSimulator`，逐系列步进、按 interval 采样、检查取消并汇总全厂出水/三本账；`a2o-2train` preset 为 2×500 m³/h，各系列独立二沉池/RAS/WAS。
- 多系列画布：载入 `a2o-2train` 后出现系列 A/B 标签，切换标签编辑当前系列；所有系列的池体/回流/二沉池都可改，结果按总流量汇总。
- 自定义工况一次作用到所有系列：流量倍率乘全部进水/内回流/RAS/WAS，DO/KLa 改全部好氧池，温度改全部反应器；撤销/重做恢复整份多系列配置。
- 多系列校验逐系列检查重复 id、回流端点、RAS/PAC 投加点与进水流量，再显示系列数、池数与总进水；OpenAPI model enum 加入 `asm2d-parallel`，preset 数 9。

### Verification

- `cargo test --workspace` 77 项通过；`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；OpenAPI 0.0.16、13 paths、3.1 validator 通过。
- API 1 d 多系列：`44c47adb-c7f4-4db8-bcb2-6e969ad1c93d`，succeeded，2 系列 ×500，总出水 980 m³/h，C 4/6，COD 账 2.67%。
- UI 1 d 多系列 + 自定义 1.5/3/120/12：`dcc490e2-bcdd-4f34-a269-7baa5bce3924`，succeeded，2 系列各 750 m³/h，10 池 12°C、6 个好氧池 KLa 120/DO 3.0，二沉池 RAS 750/WAS 15，总出水 1470 m³/h；D 3/6，4 告警，最大三本账残差 30.75%（1 d 初始库存未闭合）。
- 证据：`docs/visual-multi-train-check.json`、`docs/screenshots/v2-ui-asm2d-multi-train.png`。

## [0.0.15] — 2026-11-28

### Added

- ASM2d / A2O 可视化工艺链接入同一个“自定义工况”面板：流量倍率 0.2–5、好氧 DO 0–10 mg/L、KLa 0–600 1/h、反应器温度 1–40°C；空字段跳过，至少填一项。
- 流量倍率同时乘进水、所有内回流、RAS 与 WAS，保持整厂流量比例；DO/KLa 只改好氧反应器；温度改所有反应器。自定义工况压入同一历史栈，面板内可撤销/重做，`Ctrl+Z` / `Ctrl+Shift+Z` 同样可用。
- 0.0.15 修复可视化模型撤销后“重做按钮仍禁用”的前端状态刷新问题；统一提示为“配置编辑”，不再只说“拓扑编辑”。

### Verification

- 默认 PAC + 三级过滤，5 池/1 内回流/1 二沉池；应用流量 ×1.5、DO 3.0、KLa 120、温度 12°C：进水 1500、内回流 3000、RAS 1500、WAS 30 m³/h，5 个反应器均 12°C，三个好氧池 KLa=120、DO=3；1 d 实验 `succeeded`，A 6/6，`MASS_BALANCE_OPEN` 30.83%（短时实验未闭合，不冒充 30 d 闭环）。截图 `docs/screenshots/v2-ui-asm2d-custom-scenario.png`，证据 `docs/visual-custom-scenario-check.json`。
- 撤销/重做实测：应用后撤销回 1000 m³/h、20°C，重做回 1500 m³/h、12°C；按钮状态同步。
- 0.0.15 回归：五条角色旅程 5/5（3.513 s），代表性矩阵 11/11（95.938 s，loop 30 天 74.65 s，最大残差 2.85%），自由拓扑旅程 4 units/3 connections、1 d D 1/4；`cargo test` 75 项、OpenAPI 13 paths。
- 24 h soak：0.0.14 的 5203 进程在 2026-11-28 22:18 环境重启时中断，最后 checkpoint 17 分钟、35/35 提交成功、0 请求/健康失败；`docs/soak-24h-summary.json` 不存在，不能算完成。0.0.15 不重复声称 24 h。

## [0.0.14] — 2026-11-28

### Added

- ASM1 自由拓扑“自定义工况”：流量倍率 0.2–5、好氧 DO 0–10 mg/L、KLa 0–600 1/h、进水/池温 1–40°C；空字段跳过，至少填一项。
- 流量倍率只乘进水与所有连接，保持节点流平衡；DO/KLa 只改好氧池；温度同时改进水与反应器初始温度；无好氧池时拒绝 DO/KLa。
- 自定义工况压入拓扑历史栈，可撤销/重做；连续应用在当前画布上叠加，范围校验在写入前完成。

### Verification

- ASM1 三池 5 节点/4 连接，应用流量 ×1.5、DO 3.0、KLa 120、温度 12°C：进水与四条连接均 1500 m³/h、KLa=120、DO 设定=3、水温=12°C；1 d 实验 `succeeded`，D 1/4，三条出水告警。截图 `docs/screenshots/v2-ui-custom-scenario.png`，证据 `docs/custom-scenario-check.json`。
- 撤销/重做实测：只改 DO=3 时撤销回到原 DO 设定，重做恢复 3；随后完整自定义工况提交成功。
- 0.0.14 回归：五条角色旅程 5/5（3.307 s），代表性矩阵 11/11（93.436 s，loop 30 天 71.88 s），自由拓扑旅程 3 预设 + 编辑后 1 d D 1/4；默认 PAC 7 d 仍为 A 6/6、`MASS_BALANCE_OPEN` 6.55%，截图与证据见 `docs/screenshots/v2-ui-mass-balance-explain.png`、`docs/mass-balance-explain-check.json`。
- `cargo test` 75 项、OpenAPI 13 paths；24 h soak 已用 0.0.14 二进制重启（端口 5203、workdir `soak-24h-run-014`），启动检查 1/1 提交成功、0 失败，预计 2026-11-29 22:07 完成。

## [0.0.13] — 2026-11-28

### Added

- 告警解释层：`Alarm` 新增 `evidence[]`、`possible_causes[]`、`recommended_actions[]`；覆盖出水指标超限、低 DO、质量平衡未闭合、无样本、单样本与非有限值六类告警。
- UI 告警条目改为可展开 `<details>`：点开显示证据、可能原因与建议动作，默认折叠；`report.md` 在告警表后追加 `### Alarm explanations`。

### Verification

- ASM1 三池 1 d 实测：5 节点/4 连接，succeeded，D 1/4，三条 `EFFLUENT_*_HIGH`；展开 SS 告警可见“minute=1440、SS=1978.8112 mg/L、限值 10.0”及三条建议。截图 `docs/screenshots/v2-ui-alarm-explain.png`；机器可读证据 `docs/alarm-explain-check.json`。
- 同一实验 detail 的 `analysis.alarms[]` 返回三段解释；`report.md` 含 `### Alarm explanations`；`cargo test` 75 项、OpenAPI 13 paths。
- 24 h soak 已用 0.0.13 二进制重启（端口 5202，持久 workdir `soak-24h-run-013`）：旧的 0.0.11 运行已停止，避免用旧 analysis 响应冒充当前版本；当前只有 `docs/soak-24h-progress.json` checkpoint，`docs/soak-24h-summary.json` 未生成，`completed_24h=false`。

## [0.0.12] — 2026-11-28

### Added

- ASM1 自由拓扑画布撤销/重做：增删节点、增删连接、工况注入、池型/边类型修改都会入历史栈；最多 50 步。
- 工具栏 `↶ 撤销` / `↷ 重做`，支持 `Ctrl+Z`、`Ctrl+Shift+Z` / `Ctrl+Y`（输入框内不拦截）；撤销恢复节点、连接和选中状态，并重新走服务端编译。

### Changed

- 版本统一到 `0.0.12`；切换预设、载入本机拓扑、应用高级 JSON 时清空历史，避免跨配置撤销。
- 24 h soak 继续跑在 0.0.11 的独立二进制上，不因这轮 UI 变更重启；V2-3/V2-4 整体仍未完成。

### Verification

- 浏览器实测：ASM1 三池 5 节点/4 连接，新增好氧池后 6 节点/5 连接；撤销回到 5 节点/4 连接，重做回到 6 节点/5 连接。删除新增节点时自动桥接 `in → ana`，保持 5 节点/4 连接且服务端编译通过；撤销删除恢复 6 节点/5 连接。
- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（74 项）；OpenAPI 13 paths。

## [0.0.11] — 2026-11-28

### Added

- ASM1 自由拓扑本机拓扑库：保存当前拓扑到浏览器 `localStorage`，列表可载入/删除，最多 12 个；保存前先本地检查，再调用 `POST /api/v1/topologies/validate`，不把未编译通过的拓扑存进去。
- 拓扑库条目显示节点/连接数和保存日期；载入后回到 ASM1 自由拓扑画布，重新走服务端编译。

### Changed

- 版本统一到 `0.0.11`。
- 拓扑库只存本机浏览器；换浏览器、清缓存会丢失，文档里明确说明，不冒充服务端持久化。

### Verification

- 浏览器实测：载入 BSM1 → 保存为 `我的 BSM1 副本` → 出现在本机拓扑库；刷新页面后仍在；载入后 9 节点/10 连接与服务端编译正常；删除后列表归零，再保存可恢复。
- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（74 项）。
- 0.0.11 重跑五条角色旅程 5/5、3.707 s；代表性矩阵 11/11、93.688 s；自由拓扑旅程仍 D、1/4。
- OpenAPI 仍为 13 paths；0.0.10 的 `/tmp` 24 h 试跑在环境清理后进程消失、未生成 summary，不能算完成。0.0.11 已改用项目目录持久 workdir（`soak-24h-run/`）并每 60 s 写 `docs/soak-24h-progress.json` checkpoint，真实 wall-clock 24 h soak 重新启动，仍不能宣称 `completed_24h=true`。

## [0.0.10] — 2026-11-28

### Added

- ASM1 自由拓扑工况注入：`高流量 ×1.5`（进水与所有连接流量同乘，保持节点流平衡）、`低 DO 胁迫`（所有好氧池 KLa=120、DO=1.0）、`冬季 12°C`（进水与反应器初始温度）、`回到预设`。
- 自由拓扑模式不再显示 A2O 的工况 chips，改为拓扑专用工况；每次注入仍走本地检查 + 服务端 `topologies/validate`。

### Changed

- 版本统一到 `0.0.10`；UI 顶栏版本从 `/api/health` 动态读取。
- `docs/V2-UI.md` 同步自由拓扑工况说明。

### Verification

- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（74 项）。
- 浏览器实测：三池拓扑点“高流量 ×1.5”后进水/4 条连接变为 1500 m³/h，底部仍显示“服务端已编译”；1 d 实验 succeeded、D 1/4、三条出水告警；低 DO 和冬季注入后节点参数同步变化；重置回预设正常。证据见 `docs/topology-scenario-check.json`。
- wall-clock 24 h soak 仍在后台执行；本轮不能宣称 `completed_24h=true`。

## [0.0.9] — 2026-11-28

### Added

- `POST /api/v1/topologies/validate`：接收完整 ASM1 `PlantTopology`，编译并返回 `units/connections/reactors/clarifiers/influent_flow_m3_h/effluent_flow_m3_h`，不创建实验；失败 `422 VALIDATION_FAILED` + `TOPOLOGY_INVALID`。
- 2 个 ASM1 预设：`asm1-three-stage`（三池无二沉池）、`asm1-single`（单好氧池）；preset 总数 6 → 8。
- UI ASM1 自由拓扑画布：分层自动布局、节点增删、池型/池容/初始场/KLa/DO/二沉池几何编辑、连接表增删、内回流/RAS/WAS 边、服务端编译状态。
- `scripts/topology_journey.py`、`docs/topology-journey.json`、`docs/screenshots/v2-ui-topology.png`。

### Changed

- 版本统一到 `0.0.9`；OpenAPI 13 paths，`openapi-spec-validator` 通过。
- `setModel` 从 ASM1/ADM1/泥线切回 ASM2d 时改为载入 visual preset，不再把拓扑误当 plant；ASM1 切换不再显示 A2O 工况 chips。
- ASM1 画布提交前先做本地拓扑检查并异步调用服务端编译；提交仍由服务端二次校验，前端不放行。
- `docs/V2-API.md`、`docs/V2-UI.md`、`docs/ROADMAP-V2.md`、`rust-v2/README.md` 同步到 0.0.9。

### Verification

- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（74 项 = model 39 + engine 8 + service 26 + worker 1）。
- 3 个 ASM1 预设全部 `200` 编译：BSM1 9 units/10 connections/5 reactors/1 clarifier；three-stage 5/4/3/0；single 3/2/1/0。
- 删除 three-stage 的厌氧池并补 `in → anx 1000 m³/h` 后，4 units/3 connections/2 reactors 编译成功；1 d 实验 `succeeded`，ASM1 四项评分 D、1/4，`EFFLUENT_COD_HIGH`/`EFFLUENT_SS_HIGH`/`EFFLUENT_TN_HIGH`。
- 浏览器实测：自由拓扑画布增删节点、加连接、切换 BSM1（9 节点/10 连接）和 A2O 均正常；底部显示“服务端已编译”。
- wall-clock 24 h soak 仍未执行；`completed_24h=false`，V2-3/V2-4 仍不标完成。

## [0.0.8] — 2026-11-28

### Added

- `analysis.rs`：出水限值评分卡（A/B/C/D/N-A）、告警（超标、低 DO、三本账未闭合、无样本/稀疏样本/非有限值）、日/周聚合、数据质量。
- `GET /api/v1/experiments/{id}/daily.csv` 与 `weekly.csv`；detail 新增 `analysis`；报告新增 Scorecard / Alarms / Daily averages / Weekly averages / Data quality。
- UI 右栏出水评分卡、告警条、日汇总/周汇总下载；7 d 实验评分卡 A、6/6 达标，但 `MASS_BALANCE_OPEN` 6.55% 如实显示。
- `scripts/journeys_v2.py`：暴雨 1500 m³/h、风机故障 KLa=0、三级过滤开/关 what-if、7 d 周报、脏数据五条角色旅程。
- `docs/journeys-v2.json`、`docs/screenshots/v2-ui-scorecard.png`、`docs/screenshots/v2-ui-alarm.png`。

### Changed

- 版本统一到 `0.0.8`；`/api/health` 返回 `version`，UI 顶栏从 health 读取，不再硬编码。
- OpenAPI 收录 `daily.csv`/`weekly.csv`，12 paths；`info.version` 由 `CARGO_PKG_VERSION` 提供。
- 周期边界样本归入刚结束的周期：7 d 得到 7 个日桶、1 个周桶；`LOW_DO` 只看 60 min 之后，避免启动 0 DO 误报。
- 评分卡只对出水限值打分；短时三本账未闭合单独告警，不把 A 冒充整厂闭环。
- ASM1 只评 COD/SS/NH4-N/TN 四项，不把未建模的 TP=0 当通过；UI 同步隐藏 TP/PO4。

### Verification

- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（73 项 = model 39 + engine 8 + service 25 + worker 1）。
- OpenAPI 0.0.8 用 `openapi-spec-validator` 验证通过，12 paths。
- 五条角色旅程 5/5 通过，3.745 s；三级过滤开/关 TP 0.1496 vs 1.0430 mg/L；脏数据覆盖 400/422/409/404/415。
- 浏览器实测 30 d 评分卡 A、6/6、0 告警；7 d 评分卡 A、6/6、1 个 `MASS_BALANCE_OPEN`；`daily.csv` 7 行、`weekly.csv` 1 行。
- wall-clock 24 h soak 仍未执行；`completed_24h=false`，V2-3 仍不标完成。

## [0.0.7] — 2026-11-28

### Added

- 同源可视化编排台：`GET /` 返回单文件 HTML，`GET /api/v1/presets` 返回 6 个内嵌场景预设；无需 Node 构建链，不新增前端进程。
- A2O 画布：反应器新增/复制/删除/拖拽排序，池型/池容/温度/KLa/DO 编辑；二沉池 RAS/WAS、内回流端点与流量、PAC、三级过滤、进水边界 inspector。
- 工况注入 chips：高流量 1500 m³/h、低 DO 1.0、冬季 12 °C、PAC 停加、三级过滤旁路、厌氧扩容、回到预设。
- 实验监看：SSE 状态、队列、出水六项、三本账残差、采样趋势、CSV/报告下载；高级 JSON 导入导出。
- `scripts/coverage_v2.py`：代表性端到端矩阵，覆盖 5 个服务模型 + 5 类 A2O 工况，逐 case 检查 detail/CSV/report/mass balance。
- `docs/V2-UI.md`、`docs/screenshots/v2-ui-editor.png`、`docs/coverage-matrix.json`。

### Changed

- `aquapilot-service` 增加 `/` 与 `/api/v1/presets` 路由；OpenAPI 0.0.7 收录这两条路径（共 10 paths）。
- CLI 服务二进制现在同时托管页面与 API；页面使用同源相对路径，不需要 CORS。

### Verification

- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（66 项 = model 39 + engine 8 + service 18 + worker 1）。
- 浏览器实测：默认 `PAC + 三级过滤` 30 天 succeeded，出水 COD 32.46、NH4-N 0.75、TN 9.24、TP 0.150、SS 1.15、PO4-P 0.05 mg/L；三本账 2.13% / 1.09% / 1.49%。切 BSM1 后 1 天 succeeded；场景注入和新增反应器生效。
- PAC/三级过滤胶囊可点开 inspector；PAC 投加点改为索引 2、剂量 25 mg/L，二沉池 RAS 回流点改为好氧池 3（索引 4），1 天实验提交成功且未出现 422。`+ 内回流` 新增/删除回流、厌氧池后移后的端点/RAS/PAC 索引重映射也已在浏览器中验证。
- 代表性矩阵 11/11 通过、72.571 s；loop 30 天单例 56.132 s，最大残差 2.85%。
- wall-clock 24 h soak 仍未执行；`completed_24h=false`，V2-3 仍不标完成。

## [0.0.6] — 2026-11-28

### Added

- 实验请求步数/采样预算：`duration_min / dt_min` 与 `sludge_days / sludge_dt_days` 上限 5,000,000 步、`duration_min / sample_every_min` 上限 1,000,000 个采样点，避免单 worker 被一条恶意长步请求拖死。
- `aquapilot-v2 backup --db <src> --out <dst> [--force]`：用 SQLite `VACUUM INTO` 写一致快照；`Store::backup_to` 拒绝覆盖已有文件，除非 `--force`。
- `simulate_adm1` / `simulate_sludge_line` 拒绝非有限或非正的时间步，CLI 不再可能因 `dt=0` 死循环。

### Changed

- `Content-Type` 只接受媒体类型 `application/json`（允许 `charset` 参数），`application/jsonx` 等后缀不再误放行。
- `Store::cancel` 改为单条条件 UPDATE，消除“queued 被 worker 抢到 running 与取消同时发生”的读改写竞态。
- `Store::create` 使用 `BEGIN IMMEDIATE` 事务，把容量检查和插入放在同一个写锁内，避免并发创建把队列挤过容量。

### Verification

- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（65 项）。
- 60 s soak smoke 重新跑通：30/30 succeeded、P50 2.807 ms、P95 3.359 ms、max RSS 12,800 KB、13 fds；24 h soak 仍未执行，`completed_24h=false`。

## [0.0.5] — 2026-11-28

### Added

- `aquapilot-service`：Axum HTTP + SSE（`/api/v1/experiments/{id}/events`）、OpenAPI 3.1、RFC 9457 problem+json（含 413/405 映射）、64 KiB 请求体上限。
- SQLite 持久实验队列：`queued/running/succeeded/failed/cancelled`、队列容量 32、429 + `Retry-After: 30`、`Idempotency-Key` 重放/冲突、进程重启自动重排队。
- 实验模型：`asm1`、`asm2d`、`asm2d-adm1-loop`、`adm1`、`sludge-line`；CLI `serve` 单二进制启动服务。
- CSV 采样与 Markdown 报告；`GET /api/health`、`GET /api/openapi.json`。
- `scripts/soak_v2.py`：60 s smoke / 24 h soak 脚本，输出 `summary.json` 与 RSS/fd/延迟。
- 11 项 service 测试（10 单元 + 1 worker 集成）；60 s soak smoke 30/30 成功、max RSS 11,048 KB、13 fds。

### Changed

- workspace 版本 `0.0.4 → 0.0.5`；CLI 新增 `serve --bind/--db/--queue-capacity`。
- `docs/V2-API.md` 成为 Rust V2 服务契约；`docs/API.md` 顶部标注旧 TS 契约仅作 cutover 参考。

### Verification

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全过（57 项）。
- OpenAPI 3.1 文档通过 `openapi-spec-validator`。
- 60 s soak smoke 通过；**24 h soak 未执行**，`completed_24h=false`，因此 V2-3 尚未标完成。


## [0.11.23] — 2026-11-26

### Added

- M1b phase 2 第四刀：`solveReactors` 的 `asm1` 分支移植为 `solve_reactors_asm1`。包含 13 组分 CSTR 输运、首次进入时的 `max(cod,150)+MLSS` 初始化、缺氧区外加碳源、ASM1 无磷时的 TP 惰性示踪，以及 `fromAsm1` 聚合量回写。
- 复用 `aquapilot-core::asm1` 的化学计量与温度 Arrhenius 速率，并在 sim 层补上 TS 的三层抑制：外部毒性（自养平方、异养开方）、pH 胁迫、游离氨抑制；温度速率按 TS 的 0.1 ℃ 分档缓存语义取整。
- ASM1 池的 DO 不再贴设定值，改用 `stepAeration` 的 KLa/积分/速率限幅闭环，实际氧传递计入 `o2TransferredKgH`；非曝气池按 `exp(-3dt)` 衰减。
- 新增 `scripts/gen-sim-react-asm1.ts` 与 `rust/golden/sim-react-asm1.json`：16 组一步用例，覆盖好氧/厌氧/缺氧、碳源 0/60、低 DO、无曝气、低碱度、高氨氮、毒性 0.2/0、三池串联、RAS/内回流、孤立池、双进水、30 ℃ 与预初始化 ASM1；`tests/react_asm1_parity.rs` 3 项测试逐池比对 11 个聚合字段 + 13 个 ASM1 组分 + 9 个 flux 字段，并校验 5 个源文件 SHA-256。

### Changed

- `aquapilot-sim` 新增对 `aquapilot-core` 的路径依赖，复用已验证的 ASM1 速率与曝气模型，不复制第二套常数。
- `npm run gen:sim-react-asm1 -- --check` 纳入 `npm run ci`；`ReactorFlux` 补齐 3 个钳制计数字段，simple 分支保持为 0。

### Verification

- Rust 119 项全过（60 单元 + 59 集成/parity）；`cargo fmt/clippy` 干净。
- TS 1739/1739（144 文件）不变；`npm run typecheck` 通过。
- **只完成 `solveReactors` 的 `asm1` 分支**。ASM2d 网络逐池积分、`solveClarifier`、`stepNetwork`、`createNetworkState`、`PlantSnapshot` 仍未移植；M1b 不因本切片关闭。
- **M2-1 仍被 M1b 阻塞**，M2-3 仍无有效 24 h soak。

## [0.11.22] — 2026-11-26

### Added

- M1b phase 2 第三刀：`solveReactors` 的 `simple` 分支移植为 `solve_reactors_simple`，覆盖厌氧/缺氧/好氧三类池型的 COD、NH、NO3、TP 与碱度积分，DO 的 `klaNeed → effective → doTarget → tau → clamp` 曝气闭环，非好氧池自然衰减，以及 `codIn` 碳源外加只作用于缺氧区。
- 新增 `kinetics.rs`，冻结简单模型的 17 个速率/化学计量常数（`kCod*`、`kNit`、`kDen`、`kPRel`、`kPUp`、`ks*`、`o2PerCod`、`o2PerNh`、`alkPerNh`、`alkPerNo3`、`nitrateYieldPerNitrifiedN`、`doSat20`）。
- 新增 `scripts/gen-sim-react-simple.ts` 与 `rust/golden/sim-react-simple.json`：aerobic/anaerobic/anoxic、碳源 0/60、低/高 DO、无曝气、低碱度、三池串联、三池带 RAS/内回流、孤立池、双进水、30 ℃ 共 13 组；`tests/react_simple_parity.rs` 3 项测试比对每个池 10 个状态字段与 6 个 flux 字段，并校验 3 个源文件 SHA-256。
- `kinetics`、`reactors` 挂入 `aquapilot-sim` 公共 API，导出 `ReactorKind`、`SimpleReactorState`、`SimpleReactorsInput`、`ReactorFlux`、`solve_reactors_simple`。

### Changed

- `src/sim/networkEngine.ts` 导出 `solveReactors` 供 oracle 调用；函数体未改。
- `npm run gen:sim-react-simple -- --check` 纳入 `npm run ci`；重新生成全部 6 份 sim golden，源哈希随 `networkEngine.ts` 导出同步刷新。

### Verification

- Rust 113 项全过（57 单元 + 56 集成/parity）；`cargo fmt/clippy` 干净。
- TS 1739/1739（144 文件）不变；`npm run typecheck` 通过。
- **只完成 `solveReactors` 的 `simple` 分支**。ASM1 / ASM2d 反应积分分支、`solveClarifier`、`stepNetwork`、`createNetworkState`、`PlantSnapshot` 仍未移植；M1b 不因本切片关闭。
- **M2-1 仍被 M1b 阻塞**，M2-3 仍无有效 24 h soak。

## [0.11.21] — 2026-11-26

### Added

- M1b phase 2 第二刀：`aggregate_asm1_inflow` 移植 ASM1 13 组分入流混合，包含 RAS 颗粒态按二沉池浓缩倍数放大、内回流末端取水、上游池状态、厂外进水回退与不足 1 g/m³ 时的比例兜底。
- 同步移植 `toAsm1` / `influentToAsm1` 映射：进水无活性生物量、MLSS 路径按 0.75×COD_PER_VSS 估算生物量、总 COD 拆分与 S_ALK 换算。
- 新增 `scripts/gen-sim-asm1-inflow.ts` 与 `rust/golden/sim-asm1-inflow.json`：8 组映射、2 组进水映射、12 组混合入流；`tests/asm1_inflow_parity.rs` 5 项测试逐组分比对 13 维状态与 4 个源文件 SHA-256。

### Changed

- `src/sim/networkEngine.ts` 导出 `aggregateAsm1Inflow` 供 oracle 调用；函数体未改。
- `npm run gen:sim-asm1-inflow -- --check` 纳入 `npm run ci`。

### Verification

- Rust 108 项全过（55 单元 + 53 集成/parity）；`cargo fmt/clippy` 干净。
- TS 1739/1739（144 文件）不变；`npm run typecheck` 通过。
- **M1b 仍未关闭**：ASM1 入流混合完成，不等于反应器求解。`solveReactors` 的反应/曝气积分、`solveClarifier`、`stepNetwork`、`createNetworkState`、`PlantSnapshot` 仍未移植。
- **M2-1 仍被 M1b 阻塞**，M2-3 仍无有效 24 h soak。

## [0.11.20] — 2026-11-26

### Added

- M1b phase 2 第一刀：`aggregate_inflow` 移植 flow-weighted 反应器入流聚合，覆盖厂外来水、上游反应器、RAS/内回流末端取水、未知源回退、零/负流量跳过与边顺序。
- 新增 `scripts/gen-sim-inflow.ts` 与 `rust/golden/sim-inflow.json`：12 组入流用例；`tests/inflow_parity.rs` 3 项测试比对 6 个聚合字段与 2 个源文件 SHA-256。

### Changed

- `src/sim/networkEngine.ts` 导出 `aggregateInflow` 供 oracle 调用；函数体未改。
- `npm run gen:sim-inflow -- --check` 纳入 `npm run ci`。

### Verification

- Rust 101 项全过（53 单元 + 48 集成/parity）；`cargo fmt/clippy` 干净。
- TS 1739/1739（144 文件）不变；`npm run typecheck` 通过。
- **M1b 仍未关闭**：此刻只完成聚合入流，`solveReactors`（含 ASM1/ASM2d 分支）、`aggregateAsm1Inflow`、`solveClarifier`、`stepNetwork`、`createNetworkState`、`PlantSnapshot` 仍未移植。
- **M2-1 仍被 M1b 阻塞**，M2-3 仍无有效 24 h soak。

## [0.11.19] — 2026-11-26

### Added

- M1b phase 1 移植：`resolve_hydraulics` 保存暴雨调蓄状态机（16,000 m³ 上限、雨后 320 m³/h 缓释、200 m³/h 最低进厂流量），并原样返回本步进水。
- 告警历史 `AlarmLedger`：45 分钟同码去重、`A0001` 序号、80 条上限；`raise_limit_alarms` 把 `evaluate_alarms` 与历史写入串起来。
- 新增 `scripts/gen-sim-step.ts` 与 `rust/golden/sim-step.json`：10 组调蓄、7 组告警历史；`tests/step_parity.rs` 4 项测试比对进水全字段、调蓄水位、告警全字段与序号。
- `serde_json` 之外新增 `sha2` dev-dependency，测试会实际计算 3 个 TS 源文件 SHA-256，而不是只检查哈希长度。

### Changed

- `src/sim/networkEngine.ts` 导出 `resolveHydraulics`、`pushAlarm` 供 oracle 调用；函数体未改。
- `npm run gen:sim-step -- --check` 纳入 `npm run ci`。

### Verification

- Rust 95 项全过（50 单元 + 45 集成/parity）；`cargo fmt/clippy` 干净。
- TS 1739/1739（144 文件）不变；`npm run typecheck` 通过。
- **M1b 仍未关闭**：phase 2 `solveReactors`、phase 3 `solveClarifier`、`aggregateInflow`、`stepNetwork` 编排与 `PlantSnapshot` 仍未移植。当前完成的是 phase 1、4–7 与告警历史，不是整厂闭环。
- **M2-1 仍被 M1b 阻塞**，M2-3 仍无有效 24 h soak。

## [0.11.18] — 2026-11-26

### Added

- `aquapilot-sim` 继续补 M1b 的 `stepNetwork` 输出阶段，并保持 TS oracle 逐字段 parity：
  - phase 4 `solveBiomass`：simple / ASM1 / ASM2d 三种生物量口径、SRT 与 F/M。
  - phase 5 `solveEffluent`：ASM1/ASM2d 溶解性 COD、SS/NH/TN/TP/pH，以及化学药剂短缺时 PAC 截断。
  - phase 6 `solveEnergyAndCost`：鼓风机/搅拌/泵功率、日清零、累计成本与三本账积分。
  - `metrics.ts`：`qualityScore`、`effluentMarginRows`、`worstRatio`、`estimateMargin`。
  - `alarmRules.ts`：9 条活跃告警规则、三种排放标准文案与 `LIVE-*` 告警结构。
- 新增 `scripts/gen-sim-phases.ts` 与 `rust/golden/sim-phases.json`：12 组 metrics、12 组告警、48 组出水、36 组生物量、24 组能耗用例；`tests/phases_parity.rs` 6 项测试逐字段比对。
- `npm run gen:sim-phases -- --check` 纳入 `npm run ci`。
- `serde_json` 启用 `float_roundtrip`：默认解析器会把 `12502.364791666667` 读成相邻 f64，启用后 golden 小数可精确还原，不需要放宽 `1e-12` 门禁。

### Changed

- `src/sim/networkEngine.ts` 导出 `solveBiomass`、`solveEffluent`、`solveEnergyAndCost`，仅供 oracle 直接调用；函数体与生产路径未变。

### Verification

- Rust 85 项全过（core 41 + ops 17 + contract 6 + sim 21）；`cargo fmt/clippy` 干净。
- TS 1739/1739（144 文件）不变；`npm run typecheck` 通过。
- **M1b 仍未关闭**：`createNetworkState`、`NetworkSimState` 依赖、`resolveHydraulics`/`solveReactors`/`solveClarifier`、`stepNetwork` 编排与 `PlantSnapshot` 仍未移植。当前完成的是输出阶段纯函数，不是整厂闭环。
- **M2-1 仍被 M1b 阻塞**，M2-3 仍无有效 24 h soak。

## [0.11.17] — 2026-11-26

### Added

- 新增 Rust crate `rust/crates/aquapilot-sim`，开始补 M1 未覆盖的整厂
  `networkEngine` 闭环：本版先移植纯外部强迫与进水合成层。
  - `diurnal`、`seasonalTemperature`、`scenarioEnvelope`、`toxicSuppression`、
    `aerationCapacity`、`recycleFactors`、`mixed` 与 TS `src/sim/forcing.ts`
    逐函数对齐。
  - `deriveInfluent` 的合成进水分支、真实 `influentSeries` 循环插值分支、
    uncertainty 缩放、Mulberry32 随机序列与 JS `>>> 0` 语义全部移植。
  - `sampleAt` 的循环窗口、二分查找、物理区间夹紧与单点/空序列回退一并移植。
- `scripts/gen-sim-forcing.ts` 与 `rust/golden/sim-forcing.json`：从 TS oracle
  冻结 112 组 forcing、96 组回流、1098 组进水（含 8 类场景、ramp 边界、
  真实序列、单点、空序列与 uncertainty）；`tests/forcing_parity.rs` 逐项比对。
- `npm run gen:sim-forcing -- --check` 纳入 `npm run ci`，TS 强迫/进水逻辑
  改动而 golden 未重生成会直接失败。

### Changed

- `src/sim/networkEngine.ts` 导出 `deriveInfluent`，仅用于 golden oracle 直接
  调用；函数体与运行路径不变，不改变生产行为。

### Verification

- Rust 74 项全过（core 41 + ops 17 + contract 6 + sim 10）；`cargo fmt/clippy` 干净。
- TS 1739/1739（144 文件）不变；`npm run typecheck` 通过。
- **M1b 未关闭**：本版只完成纯强迫/进水的 parity，`createNetworkState`、
  `stepNetwork` 编排、`PlantSnapshot`、水力/回流/控制/趋势/快照尚未移植；
  Rust 仍不能独立跑整厂闭环，M2-1 继续被 M1b 阻塞。
- **M2-3 仍无有效证据**：v0.11.16 TS soak 于 01:58 CST 启动，02:16 最后样本
  （19 个、18 分钟），无 `summary.json`；进程已消失，宿主 boot id 已变化，
  该轮不计入 24 h。

## [0.11.16] — 2026-11-26

### Added

- `scripts/gen-http-contract.ts` 与 `rust/golden/http-contract.json`：从 TS 生产服务
  冻结 M2-1 的 HTTP/WS 契约——32 条 legacy 路由、3 个别名前缀、9 条版本化路由、
  3 个公开端点、`/mcp`、`/ws`、19 类客户端消息、14 类服务端消息与 512 KiB
  WS 帧上限；同时记录 8 个源文件 SHA-256。
- 新增 Rust crate `rust/crates/aquapilot-contract`：只读加载 golden，暴露
  `all_http_paths()` 与 6 项契约完整性测试。它明确是**迁移义务清单**，不是
  已完成的 Rust 服务端。
- `npm run gen:http-contract -- --check` 纳入本地 `npm run ci`；TS 路由/协议
  改动而 golden 未重生成时门禁直接失败，防止契约静默漂移。

### Changed

- `scripts/soak.ts` 拒绝覆盖已有 `samples.csv`，并把 `run.json`、启动时的
  `/proc/sys/kernel/random/boot_id` 写入证据目录；结束时若宿主 boot id 变化，
  报告 `hostRebooted` 并判失败，不再让跨重启的样本冒充连续 24 h。
- `.gitignore` 增加 `/soak/`：soak 证据默认写到仓库根目录的忽略区，避免再次
  被 `git add -A` 误带进发布提交。

### Verification

- Rust 64 项全过（58 + 6 契约测试）；`cargo fmt/clippy` 干净。
- `npm run gen:http-contract -- --check` 通过：32 legacy / 9 versioned / 19→14 WS。
- **M2 仍未关闭**：本版只完成 M2-1 的契约冻结与门禁，Rust HTTP/WS 服务端尚未
  实现；M2-3 24 h soak 仍无有效证据，上一轮 TS soak 因宿主重启中断，未计入。

## [0.11.15] — 2026-11-25

### Added

- 新增 Rust crate `rust/crates/aquapilot-ops`，把 M2-2 的四项服务能力落到目标语言：
  - `provider`: OpenAI 兼容 / Anthropic Messages / Google Gemini 三种协议的 chat
    调用；base URL 校验、云元数据/链路本地拒绝、DNS 解析后地址钉扎、禁跟随重定向、
    密钥不进错误串。
  - `audit`: append-only JSONL 账本，事件带 `prev_hash/hash` SHA-256 哈希链；
    启动时复验，篡改/断链直接报错；决策去重窗口与 TS `shouldRecordDecision` 一致。
  - `rate_limit`: 每连接固定窗口（control 500 ms / topology 5 s / decision 2 s /
    chat 1.5 s / snapshot 1 s）、提示 2 s 冷却、LLM 在途上限 2。
  - `watchdog`: 10 项确定性自检，输出既有 `WatchdogReport` 契约；正常/暂停/停钟/
    LLM 降级/持久化/钩子/CSV 循环等分支全部有测试。
- `scripts/gen-ops-cases.ts` 与 `rust/golden/ops-cases.json`：从 TS oracle 冻结
  14 组 watchdog 输入、5 组决策去重、2 组限流序列、9 组 URL 守卫；Rust
  `tests/ops_parity.rs` 逐项比对。
- `scripts/soak.ts`：真实墙钟 soak harness，采样 `/proc` RSS/线程/FD，并周期
  探活 HTTP health/snapshot 与真实 WS hello；`SOAK_MINUTES` 默认 24 h，
  1 分钟快速跑只用于验证 harness，不能当作 24 h 验收。
- `package.json` 新增 `gen:ops-cases` 与 `soak` 命令。

### Verification

- Rust 58 项全过（34 单元 + 24 集成/parity）：core 41 + ops 13 单元 + ops 4 parity。
- `cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 干净。
- M2-2 退出条件“AI Provider、审计、限流、看门狗在目标语言中可用”满足。
- **M2 未关闭**：HTTP/WS 契约迁移（M2-1）与 7×24 soak（M2-3）仍未完成；
  本版没有用 Rust service crate 冒充服务端迁移，也没有把 1 分钟 soak 冒充 24 h。

All notable changes to AquaPilot are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.11.14] — 2026-11-25

### Added

- `src/sim/networkTrace.ts` + `stepNetwork` 可选 trace hook：在生产路径捕获
  ASM2d 反应器 pre/post state、边流量/回流、二沉池 10 层剖面、泥线 ADM1 27
  组分与气体、三本账真实 `BalanceInput`、出水/库存/生物量投影；不传 hook 时零克隆。
- `scripts/gen-plant-replay.ts` 与 `rust/golden/plant-replay-96step.json`：
  seed 21、20 d spin-up、`carbonDose=8`、96 步 × 15 min 的整厂 production 轨迹。
- `rust/crates/aquapilot-core/src/plant_replay.rs`：生产出水 clamps、逐池
  ASM2d 库存、MLSS/SRT/F-M 的 Rust 投影。
- `tests/plant_replay_parity.rs`：96 步逐态 replay，覆盖反应器 19 组分/flux、
  Takács 剖面、ADM1 泥线、三本账 row/inventory/error、出水/库存/生物量。
- `golden/asm2d-cstr-aerobic-30h.json` 与对应 Rust 测试，锁定 CSTR 好氧段
  磷酸盐 uptake 后处理。

### Fixed

- Rust ASM2d `ammonification` 补齐 `S_F:-1 / S_A:0.3 / S_I:0.7 / S_NH4:i_N_SI`；
  `k_amm` 由 0.08 改为与 TS 一致的 0.008。
- Rust 网络反应路径按 TS 的 0.1 ℃ 速率缓存口径取整；曝气仍用真实温度。
- Rust `o2_transferred_kg_h` 去掉重复 `/dt_h`，修复 4 倍偏大。
- Rust CSTR `q_pp` 由 1.5 改为 20.0，并补齐好氧段磷 uptake / PHA 消耗 / DO 下限。
- `network_parity` 与 `asm2d_parity` 改为直接读取 golden fixture，移除过期硬编码；
  重生成 `asm2d-network-48h.json` 与 `asm2d-cstr-24h.json`。

### Verification

- TypeScript 1,739/1,739（144 文件）；Rust 41 项（21 单元 + 20 集成/parity/fuzz）。
- 整厂 replay 的实测最大绝对残差 1.73e-9，测试容差 1e-8（模块 golden 仍为 1e-12）。
- M1 三项退出条件（模块逐点 parity、同输入整厂误差、无 unsafe/panic/fuzz）已满足；
  M2 的 HTTP/WS 迁移、AI/看门狗与 7×24 soak 未在本版冒充完成。

## [0.11.13] — 2026-11-25

### Added

- Ported `src/sim/plantBoundary.ts` to
  `rust/crates/aquapilot-core/src/plant_boundary.rs`: COD/N/P balance rows,
  component and scalar load paths, inventory deltas, sludge-line filtrate
  recycle, methane COD, clamp losses, diagnostics and reset.
- `rust/golden/plant-boundary-96step.json`: 96 half-hour steps generated from
  the TypeScript oracle, alternating component/scalar accounting, dynamic
  sludge feed and explicit clamp losses.
- `tests/plant_boundary_parity.rs`: 1e-12 row/inventory/diagnostic parity over
  all 96 steps, plus 500-step residual/flag invariants and a disabled-sludge
  no-recycle property.

### Status

- M1 mass-balance module parity is complete. The full-plant replay gate
  (production `stepNetwork` trajectory captured step-by-step and replayed on
  the Rust kernel) is still open, so M1 is not closed and M2 is not started.

### Verification

- Rust: 39 tests pass (21 unit + 18 integration/parity/fuzz).
- TypeScript: 1,736 tests remain unchanged.
## [0.11.12] — 2026-11-25

### Fixed

- **Resistance split no longer loses flow after a capacity cap.** The old
  two-pass allocator overwrote the first-pass shares of uncapped branches with
  only the residual, and indexed weights by the filtered pass array. A 64-case
  randomized differential corpus exposed a 33.48 m3/h loss on a three-branch
  case. The split now redistributes the residual iteratively until no branch
  caps; branches that cannot absorb the total return
  `HYDRAULICS_UNSOLVABLE_SPLIT` instead of silently under-allocating.
- TypeScript and Rust split implementations were fixed together; two
  regression tests lock conservation and the capacity-shortfall error path.

### Added

- `rust/golden/hydraulics-fuzz.json`: deterministic 64 state cases (191 edges),
  64 split cases and 64 geometry cases, generated from the TS oracle.
- `tests/hydraulics_fuzz_parity.rs`: randomized differential parity plus
  property invariants (non-negative flows, capacity bounds, mass conservation,
  no NaN, segment bounds).
- CodeQL workflow upgraded from `codeql-action@v3` to v4 at a pinned commit;
  the actions declare `node24`, clearing the Node20 deprecation annotation.

### Verification

- Rust: 36 tests pass (21 unit + 15 parity/integration/fuzz).
- TypeScript: 1,736 tests pass; coverage 94.10% lines / 82.06% branches / 95.21% functions.
- `cargo fmt` / `clippy -D warnings` / `npm run ci`: pass.

## [0.11.11] — 2026-11-25

### Added

- **Rust hydraulics / transport parity.** Ported `src/sim/hydraulics.ts` into
  `rust/crates/aquapilot-core/src/hydraulics.rs`: resistance-based split,
  friction and valve/weir losses, pump H-Q curve, segmented-CSTR transport,
  tracer injection/RTD moments, mass balance, train aggregation and snapshot
  projection.
- Golden fixture `rust/golden/hydraulics-48h.json` (6 edges, 48 × 1 min steps,
  900/850/1000 m3/h transients, 60 kg feed tracer pulse) and
  `tests/hydraulics_parity.rs`. Pure functions, every edge field, per-segment
  tracer/5-component concentrations, RTD and train aggregation match the TS
  oracle within 1e-12 relative tolerance. No tolerance was loosened.
- `examples/hydraulics.rs`; `serde_json` is a test-only dev-dependency.

### Milestone

- **M1 module slices are complete** across the six defined units: ASM1 reaction/network,
  Takács, ADM1 CSTR, ADM1 sludge line, hydraulics/transport. The overall M1
  exit gate still requires a full-plant same-input TS↔Rust comparison (effluent,
  inventory, three balances) plus fuzz/property tests. M2 (Rust server/AI/CLI),
  M3 (3D/industrial acceptance) and M4 are still open and are not represented by
  placeholders.

### Verification

- `cargo test`: 33 tests pass (21 unit + 12 parity/integration).
- `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings`: pass.
- TypeScript suite unchanged at 1,734/1,734; `npm run ci` ALL GREEN.

## [0.11.10] — 2026-11-25

### Added

- **Rust ADM1 sludge-line integration.** Ported the full process chain behind
  the TypeScript `sludgeLine.ts` oracle: gravity thickener split, ADM1 CSTR
  digester sized by SRT, VS-based gas accounting, dewatering cake/filtrate
  split, cumulative loads and flow-weighted filtrate recycle into the plant
  influent. `apply_filtrate_to_influent` is the explicit coupling point; it
  refuses to apply a load without a positive plant flow.
- Golden fixture `rust/golden/sludge-line-48h.json` (80 m3/h WAS, 8000 g/m3
  SS, 48 h at 0.5 h steps) and `tests/sludge_line_parity.rs`; all 27 ADM1
  components, gas, dewatering and cumulative fields match the TS oracle within
  1e-12 relative tolerance. No tolerance was loosened.
- `examples/sludge.rs` and rust README status row.

### Verification

- `cargo test`: 26 tests pass (17 unit + 9 parity/integration).
- `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings`: pass.
- TypeScript suite unchanged at 1,734/1,734; `npm run ci` ALL GREEN.

## [0.11.9] — 2026-11-25

### Fixed

- **Node 20 deprecation annotations actually removed.** `v0.11.8` only set
  `FORCE_JAVASCRIPT_ACTIONS_TO_NODE24`, so the runner still reported
  `actions/checkout@v4` and `actions/setup-node@v4` as Node 20 actions forced
  onto Node 24. This release upgrades every JavaScript action to a Node 24
  build: checkout v5, setup-node v5, upload-artifact v6, setup-buildx v4,
  login v4, metadata v6, build-push v7 and action-gh-release v3, all pinned by
  commit SHA. The force flag is no longer needed and was removed.

### Verification

- Workflow YAML parses; `npm run ci` ALL GREEN; e2e six widths 0 errors.
- Full suite unchanged at 1,734/1,734 (143 files).

## [0.11.8] — 2026-11-25

### Fixed

- **Rust core is now gated in CI and Release.** `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings` and `cargo test` run on Rust
  `1.100.0`; previously the parity suite was only executed locally, so an M1
  regression could reach a release tag without being seen.
- **Invalid release input removed.** `softprops/action-gh-release` was given
  `allow_updates`, which is not part of its input schema (GitHub reported
  "Unexpected input(s)"). The release still succeeded, but the annotation was
  noise; the input is gone.
- **Node 20 deprecation annotations.** All workflows set
  `FORCE_JAVASCRIPT_ACTIONS_TO_NODE24=true` instead of bumping action majors,
  keeping action behavior unchanged while adopting the runner's Node 24.
- **Stale plan/baseline counts.** `INDUSTRIAL-READINESS-PLAN.md` no longer
  claims "current 0.11.5 / 132 files / 1614 tests / ASM1, ADM1, Takács missing";
  `PROJECT-BASELINE.md`, `ADR-0001-language.md` and `QUALITY-ROADMAP.md` now
  match 143 files / 1,734 tests. Historical rows are explicitly marked as
  snapshots rather than current state.
- **MCP surface documented and counted correctly.** `docs/API.md` now describes
  `POST /mcp` (stateless Streamable HTTP, 2025-06-18, 20 tools, role mapping,
  60 req/min/IP, Origin check), and `AGENT-HARNESS.md` says 20 tools instead of
  the stale 10.

### Added

- Five API-route contract tests for `/api/models`, `health?deep=1`, bounded
  history windows, Markdown export headers and unconnected industrial domains.
- Coverage: lines 94.07%, branches 82.02%, functions 95.22% (thresholds
  unchanged at 90 / 81 / 95); full suite 1,734/1,734 in 143 files.

### Verification

- `npm run ci`: ALL GREEN.
- `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test`: pass (21 tests).
- `npm run e2e`: pass at six widths, 0 console errors.

## [0.11.7] — 2026-11-25

### Fixed

- **Topbar clipping at 1366 px on Linux/CJK runners.** The right-most control
  ended at 1369 px; the <=1500 px layout now trims 2 px of gap and 2 px of
  horizontal padding per side, leaving font-metric headroom without hiding
  fields.
- **Flaky replay-tab smoke check.** The e2e runner waited a fixed 600 ms and
  then asserted `.scroll-panel` visibility; on a 2-core CI runner the panel can
  arrive later. It now polls the real marker for up to 4 s, so slow render is
  no longer reported as a missing panel.

### Verification

- `npm run e2e`: PASS at 1920/1600/1440/1366/1280/1024, 0 console errors.
- Full TypeScript suite: 1729/1729; coverage 93.84/81.81/95.16.

## [0.11.6] — 2026-11-25

### Fixed

- **Release coverage gate restored without lowering thresholds.** The
  `v0.11.5` Release failed `npm run ci` at the coverage gate (lines 89.51%,
  functions 92.19%, branches 76.66%); the same gate was already red at
  `v0.11.4` (89.44 / 92.19 / 76.38), masked by the WP2 test failure.
- Added branch-level tests for the MCP HTTP shell, MCP tool matrix, chat and
  model-config handlers, experiment-store memory fallback, OPC UA/MQTT
  simulators, and experiment/study REST error paths.
- Coverage is now lines 93.84%, branches 81.83%, functions 95.16%, above the
  existing 90 / 81 / 95 thresholds. No threshold value was changed.

### Verification

- Full TypeScript suite: 1729/1729 passed (143 files).
- No production behavior changed in this release.

## [0.11.5] — 2026-11-25

### Fixed

- **WP2 plant-boundary COD/N/P closure** (`src/sim/networkEngine.ts`,
  `src/sim/asm2dNetwork.ts`): the ASM2d WAS ratio was clamped to 0.1% Q while
  the design comment said 0.6%–1.5% Q, starving biological P removal. It now
  runs at 0.6%–1.74% Q (default 1.74%, SRT ≈ 12 d).
- **Clarifier N/P inventory** now uses the underflow component content instead
  of fixed 0.07/0.02 g/g; biological-P sludge at 6%–8% P was under-counted by
  3–4×.
- **Effluent N/P** includes suspended solids at `xEff`, not only soluble
  `S_PO4`/`NH4+NO3`.
- **RAS denitrification** is booked as N₂: nitrate returned to zero in the
  anoxic zone is accounted at `Qr × S_NO3`.
- **RAS underflow P** is closed from feed/effluent/flows and returned as
  `X_PP`, without raising soluble P or disturbing PAO growth. Waste P uses a
  98% dewatering capture factor (2% filtrate/analysis loss).

### Verification

- `tests/plantBoundary.test.ts`: 17/17 passed; COD residual 4.93%, N 4.64%,
  P 4.89%, all `closed=true`.
- Full TypeScript suite: 1652/1652 passed (139 files).
- No `it.fails`, tolerance widening, projection or back-solving was used.

## [0.11.4] — 2026-11-25

### Fixed

- **ADM1 hydrolysis mapping corrected** (`src/sim/adm1.ts`,
  `rust/crates/aquapilot-core/src/adm1.rs`): `hydCh/hydPr/hydLi` now read
  `X_ch/X_pr/X_li`; disintegration routes its particulate products to
  `X_ch/X_pr/X_li` instead of incorrectly feeding `X_su/X_aa/X_fa`. This is
  the standard ADM1 structure, replacing the oracle quirk mirrored in 0.11.3.
- **ADM1 numerical stability**: the public step now splits any requested dt
  into <= 0.05 h explicit-Euler substeps. At 0.5 h the corrected model
  otherwise oscillated to pH 6.42 and S_ac ≈ 200 g/m³; substeps keep pH ≈ 7.14.
- **Sludge feed COD double count removed** (`src/sim/sludgeLine.ts`): `X_c`
  is no longer accompanied by separate `X_ch/X_pr/X_li` fractions that ADM1
  disintegration would count again.

### Changed

- Regenerated `rust/golden/adm1-48h.json`; all 27 states, methane rate,
  methane fraction, pH and inhibition flag match within 64 f64 ulps.
- Version `0.11.4`.

## [0.11.3] — 2026-11-25

### Added

- **ADM1 CSTR parity** (`rust/crates/aquapilot-core/src/adm1.rs`,
  `tests/adm1_parity.rs`): 27-component anaerobic digester state, 11 rate
  processes, gas transfer, pH and inhibition diagnostics, explicit-Euler
  constant-volume CSTR. The 48 h / 0.5 h golden
  (`rust/golden/adm1-48h.json`) matches all states, methane rate/fraction,
  pH and inhibition flag within 64 f64 ulps.

### Notes

- The TypeScript oracle has a naming/process inconsistency: `hydCh/hydPr/
hydLi` are driven by `X_su/X_aa/X_fa`, and `X_ch/X_pr/X_li` are never
  depleted. Rust mirrors this on purpose so parity is exact; correcting the
  oracle is tracked as a separate model change, not hidden by test changes.

## [0.11.2] — 2026-11-25

### Added

- **Takács 10-layer clarifier** (`rust/crates/aquapilot-core/src/takacs.rs`):
  double-exponential settling velocity, limiting-flux interfaces, feed layer,
  CFL sub-stepping and solids-loading output. 24 h BSM1 profile matches the
  TypeScript oracle `src/sim/takacs.ts` within 64 f64 ulps (bottom layer
  ~14,349 g/m³), with `rust/golden/takacs-24h.json` as the reference profile.
- Rust unit tests for settling velocity and invalid-geometry no-op; one
  TS-golden parity test.

### Changed

- Rust README and baseline now distinguish Takács parity from ADM1 /
  hydraulics, which remain unported.

## [0.11.1] — 2026-11-25

### Added

- **ASM1 CSTR / network slice** (`src/sim/asm1Network.ts`,
  `rust/crates/aquapilot-core/src/asm1_network.rs`): constant-volume CSTR,
  ordered multi-reactor advection, ASM1 reaction and optional RAS thickening.
  TypeScript and Rust now match to `<= 1e-12` on 24 h CSTR and 48 h five-tank
  fixtures (`rust/golden/asm1-cstr-24h.json`, `asm1-network-48h.json`).
- Three TypeScript invariants (finite/non-negative, RAS head thickening,
  deterministic replay) and two Rust golden parity tests.

### Changed

- Removed the remaining Rust `AP_DEBUG_REACT` environment probe from the
  ASM2d network path; the production engine no longer prints state vectors.
- Rust README and project baseline updated for the new M1 slice.

### Known issue

- WP2 30 d plant-boundary COD/N/P closure remains the single red test:
  COD 13.2% / N 49.35% / P 116.67%. No tolerance relaxation, projection,
  `it.fails` or parameter masking was used.

## [0.11.0] — 2026-11-24

### Added

- **Simulation studies** (`src/sim/study.ts`): one base experiment + 1–12
  variants + 1–2 replicates (max 24 children), deterministic seed derivation,
  per-variant metrics/ranking, multi-objective Pareto front and Markdown report.
- **Study control plane** (`studyService.ts`, `studyStore.ts`, `routes/studies.ts`):
  `POST/GET /api/v1/studies`, detail with ETag/304, batch cancel, `report.md`;
  whole-batch `429 STUDY_QUEUE_FULL` when the experiment queue cannot fit it;
  `Idempotency-Key` replay/conflict; SQLite WAL or in-memory fallback.
- **MCP study tools**: `create_study`, `get_study`, `list_studies`,
  `cancel_study`, `get_study_report`.
- **CLI** `aquapilot study --file study.json`: offline batch execution and
  Markdown/JSON output using the same planner and aggregator as the server.

### Changed

- Experiment store exposes a summary-only `findStudyRows()` query so a study
  never loads 24 full sample sets into memory.
- Removed leftover `AP_DEBUG` probes from the ASM2d network path; the engine
  no longer writes console diagnostics in production.

### Fixed

- Study aggregation now computes certification and operating-compliance rates
  per variant, not from a global pass/fail count.

## [0.10.1] — 2026-11-24

### Added

- **Reproducible experiment control plane** (`src/sim/experiment.ts`):
  topology snapshot + explicit spec + seed; fixed or in-experiment AI policy;
  30-day / 20,000-sample / 288-AI-decision limits; cancellation and progress.
- **Durable queue and recovery** (`experimentStore.ts`, `experimentService.ts`):
  SQLite WAL when available, in-memory fallback, `queued→running→succeeded|failed|cancelled`,
  concurrency 2 / queue 24 defaults, `429 + Retry-After`, `Idempotency-Key`
  replay/conflict, restart requeue, graceful SIGINT/SIGTERM.
- **Versioned API** (`/api/v1/experiments`): OpenAPI 3.1.0 / JSON Schema
  2020-12, RFC 9457 `application/problem+json`, `202 + Location`, ETag/304,
  cursor pagination, `samples.csv` and `report.md`.
- **MCP experiment tools** (`create_experiment`, `get_experiment`,
  `list_experiments`, `cancel_experiment`): async create/poll for external
  agents, operator role for writes.
- **CLI** `aquapilot experiment`: headless runs with summary, validation and CSV.
- **Multi-dimensional validation**: finite/non-negative/coverage checks,
  separate `operatingCompliant`, optional repeatability and 1-vs-2-min
  step-convergence, plant COD/N/P mass balance when enabled.

### Changed

- README product positioning is now **simulation modelling software**, not only
  a live simulator; English and Chinese versions updated.
- `docs/API.md` documents the versioned experiment API; new
  `docs/BACKEND-MODERNIZATION.md` records standards, limits, performance and
  known gaps (FMI/SSP not implemented).
- JSON body reader now accepts only `application/json` or `+json` media types
  (no longer `application/jsonp`), and versioned API auth errors keep RFC 9457
  shape.

### Fixed

- Removed two lint errors in new code (`no-control-regex`, useless assignment).
- Formatting normalized for new backend files.

### Known issues

- WP2 30-day plant COD/N/P mass balance is still red:
  `tests/plantBoundary.test.ts` fails at `cod 账应闭合`.
  `plantEnabled=true` experiments honestly report `massBalance.closed=fail`
  and do not certify; no `it.fails`, tolerance widening or projection was used.
- FMI 3.0 / SSP 1.0 interoperability is not implemented; REST/OpenAPI/MCP are
  the current integration boundary.

## [0.10.0] — 2026-11-23

Nine work packages behind one integration point. The plant can now be wired, not
just drawn: hydraulics, instrumentation, interlocks, compliance reporting, asset
state and industrial protocols all live on the same state contract.

### Added

- **Hydraulics and multiple trains** (`src/sim/hydraulics.ts`): parallel branches
  split by resistance (`Q ∝ 1/√R`, not by train count), pipe volume and transport
  delay, pump/valve/weir characteristics, tracer residence-time distribution. A
  0.3/0.7 valve split moves 303.99/696.01 m³/h through two branches; the tracer
  peaks at τ = 4.5 min with σ² = 11.98. Two complete trains compile with their own
  recycle and waste line.
- **Instrumentation, actuators and control layer** (`instruments.ts`,
  `actuators.ts`, `controlLayer.ts`): dead time, drift, noise, stuck and out-of-range
  faults; valve/pump/fan rate limits, saturation and safe positions; PID loops,
  six interlocks with latch/reset/hysteresis, and ESD. Alarms, health and the AI
  snapshot read **measured** values, never truth. Default instruments are ideal, so
  every existing benchmark number is unchanged; faults are opt-in.
- **Compliance reporting** (`sampling.ts`, `compliance.ts`): daily composite
  samples, time-weighted mean, type-7 95th percentile, QA/QC rejection with
  completeness accounting, permit-window validation and CSV export. A 40-day
  minute-reading ring buffer feeds it from the engine.
- **Calibration uncertainty** (`uncertainty.ts`): profile observations, bootstrap
  confidence intervals, correlation matrix, Monte-Carlo P10/P50/P90 prediction
  bands. Synthetic recovery: mu_A 3.9%, K_NH 4.8%, b_H 11.6%; interval coverage
  19/20.
- **Asset management** (`assets.ts`, `maintenance.ts`): 21 assets with health
  decay, fault codes, standby auto-start after 5 minutes, preventive/corrective
  work orders and ESD latch. Blower failure halves group capacity and drags DO
  down; the standby unit restores it.
- **Industrial protocols** (`src/server/protocols/*`): 28-tag map across OPC UA,
  Modbus and MQTT; a real Modbus TCP socket server exercising FC03/04/06/16;
  exponential reconnect backoff (100→200→400→800→1000 ms); quality codes; write
  audit with actor, role and rejection reason.
- **Industrial panel**: a fourth sub-view in the 工业 tab shows measured vs truth,
  quality codes, interlock states and the rejected-command audit.

### Changed

- `NetworkSimState` gains optional `instruments`, `controlLayer` and `assets`
  subsystems; snapshots (full and patch) carry the same three optional fields.
- `/api/models` marks `asm2d` as `experimental` and `inRuntime`, matching what the
  engine actually runs.
- `/api/assets` now reads engine-owned asset state instead of requiring a separate
  injected ledger.

### Known gaps

- **ASM2d plant-wide boundary is a partial delivery.** Process- and batch-level
  conservation is closed (residuals < 1e-9) and the ammonification coefficient bug
  (1 gN/gCOD instead of `i_N_SI`) is fixed, but the 30-day network ledger still
  does not close: MLSS 1284 mg/L (gate 2000–4000), effluent TN 28.2 (<20), TP 5.86
  (<1.5), X_PAO washed out, COD/N ledger residuals >5%, and effluent N exceeds
  influent + recycle (ratio 1.71). Three plant-boundary tests are marked `it.fails`
  with assertions and thresholds intact; see `docs/PLANT-BOUNDARY.md`.
- Field acceptance (real calibration data, PLC connection, SIS certification,
  signed permits) remains outside code scope, as listed in
  `docs/INDUSTRIAL-READINESS-PLAN.md` §6.

### Tests

132 files, 1614 passing + 3 expected failures, 240 s; `tsc`, `eslint`, `prettier`
and `npm run build` clean.

## [0.9.0] — 2026-11-07

Auditability release: what an operator does with a recommendation is now recorded
with the same fidelity as the recommendation itself, and the eleven side panels
become usable from a keyboard and a screen reader.

### Added

- **Operator verdicts in the audit trail** (`reviews` table,
  `GET /api/history/reviews`, `GET /api/export/reviews.csv`). Three verdicts are
  recorded: `approve` (a human adopted the recommendation), `reject` (a human
  declined it, optionally with a reason) and `auto` (the agent executed on its
  own). Previously only adoption produced a record, so a recommendation with no
  follow-up was indistinguishable from one an operator deliberately rejected.
  The decision panel now offers _Decline and log_ plus four one-click reasons;
  the acting role is stored with every row.
- **WAI-ARIA tabs for the side panels** (`src/client/components/tabNav.ts`).
  Roving tabindex (only the selected tab is in the Tab sequence), Arrow/Home/End
  navigation with focus following selection, `aria-controls` on every tab and a
  labelled `role="tabpanel"` per view. Keyboard and screen-reader users could
  previously only reach the eleventh panel by pressing Tab eleven times.

### Changed

- `src/server/index.ts` 2340 → 2258 lines: the influent CSV handler moved to
  `src/server/influentHandler.ts` (pure, injectable state) and the post-topology
  rebuild sequence — previously **copy-pasted three times** across preset switch,
  version revert and custom apply — collapsed into `adoptTopology()`
  (`src/server/topologyRebuild.ts`). The three copies had to stay byte-identical;
  dropping one line meant stale trends, a shadow plant still running the old
  flowsheet, or a carried-over manual-override window.
- The browser smoke test's panel assertion was a false green: it queried
  `.scroll-panel, .side-body` and `.side-body` is always visible, so a crashed
  panel still passed. It now asserts exactly one `tabpanel`, that
  `aria-labelledby` matches the selected tab, that the panel's content marker is
  visible, that only one tab sits in the Tab sequence, and that ArrowRight moves
  the selection. Negative control: removing `role="tabpanel"` fails the test.

### Fixed

- **`dist/aquapilot.exe` rendered as garbage in both READMEs.** The quick-start
  block contained a literal BEL character (0x07): `dist/aquapilot.exe` had been
  written through a backslash-a escape. Both files now carry the forward-slash form.
- **Nine moderate `npm audit` findings** came from `minimatch@10.2.6` reachable
  through ESLint and Stryker. Pinned to `11.0.5` via `overrides`; `npm audit`
  now reports zero vulnerabilities on both the production and dev trees.
- **A failing store test could silently disable persistence for every later
  test.** Two cases set `AQUAPILOT_PERSIST=0` and cleared it on the last line; if
  an assertion threw first, the variable leaked and the remaining cases failed
  with a misleading "node:sqlite unavailable". Reset moved to `afterEach`.

### Security

- **API path detection is now normalised** (`src/server/httpRoutes.ts`).
  `//api/snapshot`, `/API/snapshot` and `/x/../api/snapshot` previously missed the API
  branch and returned the SPA shell with HTTP 200, so a client asking for JSON got
  HTML and the auth gate keyed on the same predicate. Paths are now slash-folded,
  dot-resolved and compared case-insensitively. Verified against a running server:
  all three now return 401 JSON.
- **Topology ids are whitelisted** (`isSafeId`). `__proto__`, `constructor` and
  `prototype` were accepted as unit, port and connection ids and then used as
  object keys — a real prototype-pollution path. Negative control: the old validator
  accepts all four dangerous ids on a mutated real topology, the new one rejects them.
- **Dynamic deletes are guarded** (`safeDelete`, `dropPending`) so a
  server-supplied or document-supplied key can no longer reach the prototype chain.
- **Static file serving uses one handle** for the type check and the read, closing a
  `stat`/`readFile` TOCTOU window.
- **The live-topology script sanitises console output**, so a forged notice containing
  ANSI escapes can no longer clear the screen and disguise a failing run.
- Full reproduction, negative controls and the items deliberately left alone are in
  `docs/SECURITY-HARDENING.md`.

### Docs

- `docs/REFERENCE-LEARNING.md` gains five projects studied this cycle
  (waterworks-ai, aloha-water-treatment, digital-twin-water,
  Multi-PLC-Water-Treatment-Testbed, asm1-influent-generator) with what was
  adopted and what was deliberately not.
- `docs/API.md` documents the reviews endpoint, the CSV export and the
  `dismissRecommendation` message; `docs/DEPLOYMENT.md` records the actual
  encode settings used for the demo video.

## [0.8.0] — 2026-11-06

Federation release: the simulator becomes exchangeable and scriptable, and a
class of silent-truth defects is closed.

### Fixed

- **MCP `serverInfo.version` reported 0.6.0 on any non-`npm run` start.** The
  server read `process.env.npm_package_version`, which only exists under npm,
  and fell back to a hardcoded string — Docker, `node dist/server/index.mjs`
  and the SEA exe all advertised a version three releases stale. The version now
  comes from `src/shared/version.ts`, asserted against `package.json`,
  `CITATION.cff` and `CHANGELOG` by both `npm run check:version` and a test.
- **Recycled influent CSVs looked live.** A CSV series shorter than the run
  loops silently; the curves keep moving while the plant replays old history.
  The watchdog now reports the source, its span and the loop count, and raises a
  warning once the series has wrapped.

### Added

- **Topology import / export** (`src/model/topologyExchange.ts`): a versioned
  JSON envelope with `format`, `formatVersion`, `exportedAt` and `appVersion`.
  Import accepts both the envelope and a bare topology, enforces a 2 MB cap,
  rejects unknown formats and future format versions, and then runs the same
  server-side sanitiser as live edits — a file the CLI accepts is a file the
  editor accepts.
- **Trend range selector**: `6 h / 12 h / 24 h / 72 h / all`, shared by all three
  charts and remembered across reloads. Windows longer than the 720-point
  buffer say so instead of pretending to be full.
- **LTTB downsampling for trends** (`src/client/components/trendData.ts`):
  peaks and troughs survive reduction to 260 points, so an effluent exceedance
  can no longer be averaged away by the chart.
- **CLI**: `aquapilot version`, `aquapilot topology export`,
  `aquapilot topology validate --file <path>` (structure + run-readiness gate,
  exit code 1 on failure), and `simulate --json` for machine-readable output.
- **MCP tool descriptions in English** with English business errors: external
  agents consume these strings directly, and a mixed-language catalogue reads
  as an unfinished integration.

### Added (continued)

- **Operational scorecard** (`src/sim/scorecard.ts`): four weighted dimensions —
  effluent compliance (40), energy (20), biological stability (20) and crisis
  response (20) — computed from simulation output, never self-reported. The
  reference benchmark found LLM self-assessment inflated its own score by up to
  20 points, so the rule here is that only the engine may score the operator.
- **Discharge standard profiles** (`src/sim/standards.ts`): GB 18918-2002 Class
  1A / 1B and the IWA BSM1 evaluation envelope. A run judged against Class 1A
  and against the BSM1 envelope legitimately produces different scores; the
  scorecard now states which one it used instead of leaving the reader to guess.
  Running the standard 30-day crisis script makes the difference visible —
  Class 1A flags 1023 SS samples, the BSM1 envelope flags 75, because the
  benchmark plant settles at TSS ~11.7 mg/L against a 10 mg/L Class 1A limit.
- **`aquapilot scorecard`**: runs the standard 30-day crisis timeline (six
  disturbances: storm, shock load, toxic inlet, cold spell, blower failure,
  chemical shortage), then prints the four dimensions with per-metric deduction
  reasons. `--standard` switches the judging envelope; `--json` for CI.
- **`get_scorecard` MCP tool** (11 tools total) and a `scorecard` field on every
  snapshot, so the browser, the CLI and external agents all read the same score.
- **Score tab** in the UI: total, four dimensions with bars, deduction reasons,
  violation distribution and normal-vs-scenario energy comparison.

### Added (continued)

- **Real-world capability exam** (`npm run exercise`): five automated journeys
  modelled on real roles - a duty operator riding out a 6 h storm, crisis
  handling during a blower failure, a process engineer running what-if
  comparisons over MCP, a plant manager's weekly CLI report, and a data triage
  pass over a dirty influent CSV. 25 checks graded on physics and accounting
  (inflow must actually surge past the design flow, DO must actually fall when
  air is halved, the CSV must be exactly 336 rows), not on "endpoint returned
  200". First run caught a real defect: the operational scorecard was missing
  from `snapshotPatch` and from the client merge, so the Score tab froze at the
  last full frame precisely while scores were moving.

- Test suite: 1286 tests across 100 files (CI-enforced counts; the exam itself is a live-server harness, not vitest).

### Changed

- `docs/REFERENCE-LEARNING.md` recommendations that were still open (trend
  range + LTTB, no-update detection, topology exchange) are now implemented
  rather than aspirational.

## [0.7.2] — 2026-11-04

Full-UI audit release: every side tab, topbar button, editor toolbar
button and panel tab clicked by automation, with DOM overlap/overflow
checks and a screenshot per state.

### Fixed

- **Opening the settings menu slid the whole topbar out of the
  viewport.** Focusing the first menu item made the browser
  programmatically scroll the `overflow: hidden` topbar (~38 px).
  `overflow: clip` + `preventScroll` on both focus calls.
- **Identical consecutive toasts stacked three cards over the panels**
  (the AI executes the same emergency adjustment every decision beat).
  Same-text repeats now merge into a timestamp refresh.

## [0.7.1] — 2026-11-04

Interaction-quality release: a real drag/wire/click walkthrough of the
editor (not just screenshots) found the "building blocks" feel broken.

### Fixed

- Node boxes in the editor rendered live telemetry (truncating
  mid-character at box width); they now render as structural blocks —
  role + design parameter, opaque fill so wires no longer show through
- Connect mode had no rubber band; a dashed guide now follows the
  cursor from the source port
- Dragged nodes lift above siblings with a shadow
- Minimap background was black (unstyled SVG rect); lane labels were
  buried under the first node row — both fixed

## [0.7.0] — 2026-11-04

Closes out the v0.6.0 roadmap: the remaining reference-project lessons
land, and the AI now sees the plant the way an engineer draws it.

### Added

- **Per-kind tank sparklines**: aerobic reactors draw DO (teal), anoxic/
  anaerobic reactors draw NH4 (amber) — each tank shows the variable its
  operator actually watches. History buffer carries do/mlss/nh.
- **Flow-aware pipe pulses**: recycle, WAS, air and chemical line
  animation speed derives from the live setpoints (raise internal
  recycle and that line visibly speeds up), clamped 0.9-4 s.
- **Inspector upgrades (editor)**: per-unit validation issues render
  inline in the property panel; volume/area inputs warn on impossible
  values while typing; one-click duplicate unit (no connections copied).
- **Structured P&ID grounding for the AI**: the chat grounding now
  includes a compact three-line P&ID summary (train order, unit list
  with volumes, recycle links, <1200 chars). FALCON 2025 found
  structured graph representations beat natural-language plant
  descriptions for LLM context (docs/REFERENCE-LEARNING.md R3).

### Changed

- 1209 tests (+1 P&ID summary gate).

## [0.6.0] — 2026-11-04

Ecosystem release: the simulator becomes a tool the whole agent ecosystem
can call (MCP), leaves the browser (CLI), and leaves the terminal (a
standalone exe) — plus the two research documents that grounded those
choices.

### Added

- **MCP server** (`POST /mcp`, protocol 2025-06-18, conservative no-SSE):
  ten tools — plant_state, set_control, list_scenarios, start_scenario,
  clear_scenario, reset_sim, apply_recommendation, simulate_headless,
  get_report, get_metrics — with JSON-Schema inputs, readOnlyHint
  annotations, structuredContent, `isError`-style business errors and
  JSON-RPC -32602 for unknown tools. Tiered token auth (viewer reads,
  operator writes), Origin allow-list and a 60 req/min/IP limiter.
  LangGraph / OpenAI Agents SDK / CrewAI / Vercel AI SDK / Mastra connect
  with just the URL. 18 protocol tests; live-verified initialize, storm
  what-if and the 405/403 edges.
- **`aquapilot` CLI**: simulate (days/scenario/controls/CSV export with a
  GB-18918 compliance summary), report (Markdown), bench (BSM1 Table 6
  gates, same thresholds as the regression test), calibrate
  (identifiability + coordinate descent), serve (full stack). Ships as
  `bin` in package.json and a bundled `dist/cli.mjs`.
- **Standalone exe**: `npm run exe` → `dist/aquapilot.exe` (~84 MB, Node
  SEA + postject). No Node installation needed; `simulate` verified.
- **Research docs**: docs/AGENT-HARNESS.md (MCP/A2A/AG-UI landscape and
  what shipped) and docs/REFERENCE-LEARNING.md (14 peer open-source
  projects studied and where each lesson landed).

### Changed

- README: architecture diagram, three ways to run (npm / exe / CLI),
  refreshed counts (1208 tests).

## [0.5.2] — 2026-11-03

A full-code-review release: four parallel review passes read every source file
(~29k lines), and the findings ship here — client data-integrity, server
robustness, AI decision-chain correctness, and the switch to a light default
theme.

### Added

- **Light theme by default.** The UI shipped dark-only; it is now light
  (`color-scheme: light`, page background `#f2f6f5`) with the brand teal
  deepened to hold WCAG AA on white. Canvas, charts, stream colors, crash
  screens and overlays all follow. Verified with real-browser screenshots
  across nine views.
- **Feedback surfaces**: AI chat shows a typing indicator while an answer is
  in flight; 「重新推演」 disables its button until the next decision frame
  arrives; ReplayPanel reports network failures as network failures instead of
  claiming persistence is disabled.

### Fixed

- **Client**: a snapshot patch without a full `controls` object used to blank
  `snap.controls` and crash the control panels; LLM/agent-config responses are
  now filtered by the latest requestId so stale replies can't overwrite newer
  ones; discarded frames, non-JSON WS frames and socket errors leave console
  traces; `margins[0]` is guarded; ErrorBoundary now wraps every side panel
  (a panel crash no longer takes the whole app down).
- **Server**: reset / preset / topology apply no longer leak the manual-override
  window, alarm dedup set or forecast cache into the new run (a leftover
  override window muted the AI for an entire run); topology persistence failures
  are reported to the client instead of pretending success; an
  `unhandledRejection` handler keeps void-async crashes from killing the
  process; the SQLite flush self-recovers from a poisoned transaction;
  `httpErrors` no longer double-counts 500s; LLM strict-retry failures report
  the retry's real reason; estimator noise is independent per state dimension.
- **AI / model**: `candidateLabel` misread the magnitude digit, so every
  candidate was labelled 「（大幅）」 — alternative dedup silently dropped
  small-step moves and robust ensembles collided by label; cycle detection no
  longer trusts the client-controlled `recycle` flag (it was an escape hatch
  past the CYCLE check into a solver crash); a what-if with an all-NaN forecast
  reports divergence instead of "stays within limits"; `reasoning_effort` is no
  longer sent with `off` on OpenAI-compatible endpoints; a non-numeric
  `AQUAPILOT_LLM_TIMEOUT_MS` falls back to the default instead of failing every
  call as "timeout".

### Changed

- 1189 tests (+30), all green in CI; `solveReactors` complexity 66 → 21
  (v0.5.1) with bit-identical benchmark numbers.

## [0.5.1] — 2026-11-03

A quality-and-closure release: every quantified item still open in the audit's
red-line table gets either resolved, measured, or honestly backfilled, and the
first of the UI-architecture backlog items (port snap) ships.

### Fixed

- **`calibrateAsync` ignored the caller's target during fitting.** `evaluate()`
  hardcoded `bsm1SyntheticTarget()`, so identifiability screening ran against the
  target the caller passed while coordinate descent optimised a different one.
  Harmless today because the only call site passes the synthetic target — but the
  signature promised otherwise. `evaluate` now takes the target explicitly; both
  phases optimise the same objective, as the sync `calibrate()` already did.

### Added

- **Port snap + highlight during drag-to-connect** (`PlantCanvas`). While dragging
  from an outlet, the nearest inlet port within 16 sheet-px becomes the snap
  target: the port highlights (`data-snap='true'`), the rubber band sticks to its
  anchor, and release connects to it — `elementFromPoint` hit-testing is now only
  the fallback. Connecting to the source unit's own inlet is excluded, matching
  the click-path rule. UI-architecture backlog §8 item "拖近端口时自动吸附高亮"
  is therefore done.
- **Branch-coverage batch** (+16 tests): `calibrationService` guard/cancel/concurrency
  branches (`run`/`identify`/`calibrateAsync`), ADM1 edge branches (default params,
  non-finite clamping, zero-gas fraction, `emptyAdm1State`), snapshot forecast &
  recommendation paths. Total branch coverage 81.70 % → **82.68 %**; line 94.63 %,
  statements 92.89 %, functions 96.54 % (1175 tests).

### Changed

- **`solveReactors` refactor** (topology engine): inflow composition and ASM1
  inflow aggregation extracted into pure helpers (`aggregateInflow`,
  `aggregateAsm1Inflow`). ESLint cyclomatic complexity 66 → 21; the function
  shrinks by ~190 lines. BSM1 Table 6 comparison and all network tests are
  bit-identical — verified before and after.
- `docs/BENCHMARKS.md` gains a mutation-testing baseline section (28.07 %,
  measured 2026-10-23, deliberately not in CI).

### Docs

- `docs/AUDIT-REPORT.md` §九: the red-line table was left contradicting later
  sections of the same file. A dated backfill now records what happened to each
  row: topologyRuntime branch gap closed (100 %), `solveReactors` refactored,
  mutation score measured instead of "未测".
- `docs/UI-ARCHITECTURE.md`: the closing sentence still claimed topology-driven
  solving "排在路线图第一位" while the same file's header said it was done.
  Removed; the remaining UI backlog is now listed explicitly.

## [0.5.0] — 2026-11-02

This release turns the prototype into an auditable operations tool: the model can be
calibrated against measurements, the state can be estimated from noisy signals, the
plant can be edited as a flowsheet, and every AI action is now bounded by guards that
report honestly when they block a move.

### Added

- **Model registry with per-process conservation checking** (`src/sim/modelRegistry.ts`).
  ASM1, ASM2d and ADM1 are described as data (components / processes / stoichiometry /
  conservation weights), so adding a model no longer means copying a solver and a
  conservation test. The checker returns residuals per process rather than a boolean, and
  keeps an explicit `exempt` list for rows that physically must not close (nitrification COD
  comes from inorganic carbon; denitrification nitrogen leaves as N₂; ammonification moves
  nitrogen only). Deliberately faking those closed would hide real coefficient errors.
- **ASM2d** (`src/sim/asm2d.ts`): 19 components / 19 processes including biological and
  anoxic phosphorus removal. The conservation checker found and fixed nine real coefficient
  errors during construction (PAO growth consumed 1 g PHA instead of 1/Y_PAO; autotroph COD
  origin; hydrolysis nitrogen split; lysis nitrogen release). Behaviour is verified by
  direction: anaerobic storage raises S_PO4, subsequent aerobic operation lowers it relative
  to the anaerobic state; 240 steps stay non-negative and finite.
- **ADM1** (`src/sim/adm1.ts`): 27 components / 15 processes (disintegration, three
  hydrolysis steps, seven uptake/methanogenesis steps, decay, gas transfer). Explicit Euler
  with hydraulic mixing, pH and inhibition diagnostics; 2000 steps stay non-negative and
  finite. It is a standalone unit — not wired into the water train, because it has not been
  validated against the full BSM2 flowsheet.
- **Data-source adapters** (`src/sim/dataSources.ts`): one contract (`read` / `status` /
  `close`) with simulator and CSV replay implemented, and MQTT / OPC UA declaring themselves
  unavailable instead of returning fabricated values. A chain degrades simulator ← CSV ←
  live and records which source is actually driving the screen.
- `GET /api/models`: the registry plus data-source capabilities, with `active` / `inRuntime`
  separated so "implemented" is never mistaken for "enabled".

- **Parameter calibration** (`calibration/identify|start|cancel` over WebSocket, 「校准」 tab).
  Identifiability by central differences, then bounded coordinate descent over the
  physics-constrained parameter ranges. Measured: 10 of 11 ASM1 kinetic parameters are
  identifiable from effluent data (`mu_A` 22.2, `b_A` 10.6, `K_O_A` 6.2 are the most
  sensitive); a full run improves the objective by 71.1%.
- **State estimation** (diagonal EKF, `AQUAPILOT_ESTIMATOR=1`). Six-state estimator with
  observability reporting; converges from ±30–100% initial error to RMSE below sensor noise.
  Both peer projects that have this (PyADM1ODE) use UKF/ensembles — diagonal EKF is the
  right size for six states, and the reasoning is recorded in the module.
- **Real influent series** (`influent/load|apply|clear`). CSV with linear interpolation and
  wrapping, so a 24-hour profile can drive any duration. Parsing keeps raw values; clamping
  happens at sampling time so the quality report can still see bad inputs.
- **Influent data-quality checks** (range / spike / stuck-sensor / gap). Error-level issues
  block application rather than letting the engine silently clamp 99999 m³/h into 5200.
- **Unified unit conversions** (`src/sim/units.ts`). `1.42` was hardcoded in five places;
  a single change would have split the COD accounting silently.
- `docs/COMPETITIVE-SOURCE-ANALYSIS.md`: source-level comparison (file trees read, key
  source files decoded) against seven peer projects.

### Changed

- `src/server/index.ts` split from 2556 into 1731 lines across six single-purpose
  modules: `staticFiles`, `queryBounds`, `snapshotView`, `llmChat`,
  `agentConfigHandler`, `rateLimit`.
- WebSocket message validation moved from hand-written checks to a `valibot`
  schema. Three real gaps closed: `scenario.kind`, `sim.action` and
  `llmConfig.protocol` previously accepted any value.

### Fixed

- **Guard-blocked AI moves were logged as executed.** When the step limiter or the
  allowed-controls whitelist clamped every target back to the current value, the
  recommendation kept `action: emergency` and the original summary. The server then
  broadcast 「AI 已执行：预测到 出水超标风险，立即执行应急调节：」 — with an empty
  payload after the colon — every 65 seconds, while the controls never changed. An
  operator reading that log would conclude the risk had been handled. The guard
  pipeline now lives in `src/server/aiGuard.ts` and degrades the action to `hold`
  with a summary that names what blocked it. `severity` is deliberately preserved,
  so the risk stays visible in alarms and scoring.
- **Runtime state directories were shadowing tracked reference data.** The
  `.gitignore` rule `data/` (intended for the server's SQLite directory) also matched
  `src/sim/data/`, so the IWA BSM2 reference CSVs were never committed even though
  `docs/COMPETITIVE-SOURCE-ANALYSIS.md` said they were "on disk". Rules are now
  anchored to the repository root (`/data/`, `/dist/`, `/out/`, `/coverage/`).
- **The built-in BSM2 influent was invented, not measured.** `bsm2ConstantSeries()`
  returned COD 300 / NH 31.6 / SS 171 / T 15 °C and described them as "converted from
  ASM1 components". The official 22-column vector gives COD 592.53 / NH 23.86 /
  TSS 380.34 / T 14.858 °C, and the flow used BSM1's 18 446 m³/d rather than BSM2's
  20 648 m³/d (860.35 m³/h). The series is now parsed from the upstream file, with a
  test asserting the inlined constant is byte-identical to the CSV on disk.
- **Buttons were stretched to full panel height.** `.btn` carried `flex: 1`
  (`1 1 0%`), which is fine in a horizontal row but grows vertically inside a
  `flex-direction: column` side panel. The 「开始分析」 button measured 48 × 729 px
  with its label pinned to the top. `.btn` is now `flex: 0 0 auto`; horizontal groups
  that genuinely need equal widths declare it explicitly.
- **"No alarms" was presented as "all clear".** The alarms panel printed
  「全部受控指标在限值内」 whenever no alarm had fired, while the health score directly
  above read 69 / 需要关注 — alarms only fire on limit breaches, whereas health is a
  continuous score that also drops on thin margins. The empty state now says what it
  actually means and names the health score when it is not good.
- **Two different numbers were both called "daily cost".** The top bar shows
  day-to-date cost (`costToday`, reset at midnight); the insights panel showed
  `cumulative cost ÷ elapsed hours × 24`. Side by side they read as a contradiction
  (809 元 vs 9.2 千元). The extrapolated figure is now 「折算日成本」 and the panel
  states the difference.
- **AI-vs-baseline deltas were rounded away.** Per-m³ energy was shown to three
  decimals, so a real difference between the two chains (0.1638 vs 0.1610 kWh/m³)
  rendered as `0.170 / 0.170 / +0.0` — indistinguishable from "the shadow run never
  started". Precision raised to four decimals with the relative change alongside.
- **The mass-balance audit labelled a delta as a stock.** 「系统内库存」 displayed
  `−0.4 t` when biomass decreased over the period, which reads as negative inventory.
  The row is now 「系统内库存变化」 with an explicit sign.
- **The onboarding tour pointed at tabs that do not exist.** It named 趋势分析,
  工艺编辑, 模型设置 and Agent 设置 (none are side tabs) and omitted 告警, 效益, 校准,
  进水 and 自检 (all are). Steps were rewritten against the real 10-tab layout,
  exported as `ONBOARDING_STEPS`, and a test cross-checks every tab name against
  `App.tsx` so the two lists cannot drift again.
- **Local browser smoke no longer depends on a managed Playwright download.** `npm run e2e` uses an existing Edge/Chromium executable when `AQUAPILOT_BROWSER_PATH` is set (or when a standard system path is found), while CI still installs and uses the managed Chromium binary by default. Browser resources are closed during cleanup.
- **Public fetches now pin DNS validation to the selected address.** Skill imports and webhook targets reject private DNS answers, IPv4-mapped private addresses, redirects, and oversized response bodies before the result is stored or returned.
- **HTTP query tokens are no longer accepted outside `/ws`.** API clients must use the `Authorization` header; WebSocket clients should use the subprotocol.
- **Connections ended nowhere.** 8 of 23 flowsheet edges stopped at a node's
  horizontal/vertical centre or at the top edge instead of the port dot the user
  sees (cross-layer sludge, aeration, chemical and storm-bypass lines). In the
  editor they read as broken wires, and the reported flow pointed at the wrong
  place. Cross-layer routes now climb in the gutter between units and terminate
  on the declared port anchor; a test asserts all 23 edges start and end on their
  anchors within 0.75 px (`tests/auditPolish.test.ts`).
- **Compact-mode titles overlapped their neighbours.** 「污泥浓缩池」 at 24 px
  ran into 「脱水机房」 in the all-in-view mode. Titles are now fitted to the
  node width (24 → 16 px, then ellipsis), the icon is dropped in compact mode to
  free 14 px, and the MLSS sub-line got a compact size so it stays readable at
  60 % zoom instead of shrinking to 7 px.
- **Top bar clipped its own controls.** At 1440/1600 px the row is 1553 px wide:
  the brand was pushed off-screen to −101 px and the right-most link pill was
  cut. The e2e guard only measured value heights, so it stayed green. The bar now
  drops the duplicated 处理规模 / 执行标准 fields below 1600 px and tightens gaps
  below 1400 px; `scripts/e2e-ci.ts` measures real geometry at six widths.
- **Side tab label wrapped.** 「控制与工况」 broke into two lines in the 372 px
  rail, misaligning all tabs. Tabs are now nowrap at 10.5 px, asserted by e2e.
- **The AI nudged the plant every cycle.** Closed-loop runs showed 1–2 point
  "adjustments" every 15 minutes with the internal recycle oscillating between
  0.8 and 1.6×Q. A `AI_HOLD_DEADBAND = 18` score deadband now holds when the best
  candidate is not materially better; critical risks always pass. 24 h closed-loop
  measurement: 24 actions / 72 holds versus 34 / 14 before, with TN staying inside
  limits (10.7–14.2 mg/L).
- **Forecast fan and AI-vs-fixed panel froze at connection time.** Both fields
  only existed in full snapshots, so the trend fan and the shadow comparison never
  advanced. They now travel in every `snapshotPatch` and are merged client-side.
- **Toasts never disappeared.** The notice stack appended forever, covering the
  chart corner with stale 「AI 已执行」 rows. Notices are now capped at three and
  expire after 12 s (`src/client/hooks/notices.ts`).
- **The 重新推演 button could stall the tick loop.** Each click runs a ~200 ms
  synchronous forecast burst with no throttle. It is now rate-limited to one call
  per 2 s per socket with an explicit warning.
- **Static assets were re-downloaded on every visit.** The server sent neither
  `ETag` nor `Content-Encoding`: 901 kB of JS on each navigation. Text payloads now
  gzip to 290 kB, hashed `/assets/*` are cached for a year, `index.html` stays
  `no-cache`, and conditional requests return `304`.
- **Two routes were missing from the metrics label set.** `/api/topology/history`
  and `/api/history/alarms` were folded into `__unmatched__`, so their traffic was
  invisible in Prometheus.

### Fixed — model accuracy

- **Secondary clarifier was over-estimating settling efficiency by 31%.** The Takács
  velocity law was missing the non-settling fraction `f_ns`: the reference implementation
  computes `v0·(exp(−rh·(X − f_ns·X_feed)) − exp(−rp·(X − f_ns·X_feed)))`, we used
  `v0·(exp(−rh·X) − exp(−rp·X))`. BSM1 steady-state TSS went from 8.14 mg/L to
  12.33 mg/L against the IWA reference of 11.73 — the deviation dropped from −31% to +5.1%.
  The limiting-flux threshold `X_t` was added at the same time.
  **This was invisible because the BSM1 benchmark only checked soluble components**
  (`S_S`, `S_NO`, `S_NH`) and never TSS — the one quantity `f_ns` affects. A TSS
  assertion was added.
- Knock-on design corrections (physics, not tuning): clarifier area 3600 → 4000 m²
  (surface load 0.56 → 0.50 m³/(m²·h), matching BSM1's 0.51), aerobic volume
  5000 → 5750 m³ per tank (+15% HRT).
- Three test assertions were rewritten from absolute thresholds to relative criteria
  (blower failure: "≥2× worsening and >80% of limit" instead of "must exceed"; denitrification:
  "anoxic NO₃ < 60% of aerobic end" instead of "< 4"; clarifier scaling: relative to baseline).
  Absolute thresholds drift with plant sizing; the relative relations are the real evidence.

- **Run-time analysis surface** (`analysis/run` over WebSocket, new 「分析」 tab).
  Three capabilities no peer project in the domain offers in one place:
  parameter sensitivity by central differences (which knob actually moves the
  compliance margin), a Pareto frontier over compliance vs operating cost (the
  trade-off a single weighted score hides), and a plant-wide COD mass-balance
  audit (does the accumulated bookkeeping close). All three run on the same model
  the controller uses, so analysis and control cannot drift apart.
  The mass audit accounts for all four COD destinations — effluent, waste sludge,
  **aeration oxidation** and **in-system inventory**. Missing either of the last
  two produces a fake 30–90% "leak": oxidation is the single largest sink in an
  aerobic plant, and the biomass inventory is a large temporary store. ASM1 runs
  are labelled `approximate` (±20%) because its three sampling points use
  different bases; claiming strict closure there would be over-claiming.
- **Three-role access control**: `viewer` / `operator` / `admin` via
  `AQUAPILOT_VIEWER_TOKEN` / `AQUAPILOT_OPERATOR_TOKEN` / `AQUAPILOT_TOKEN`.
  A wall display can watch without being able to change setpoints. Single-token
  deployments keep working unchanged.
- `docs/COMPETITIVE-ANALYSIS.md`: verified comparison against seven peer projects
  (`bsm2-python`, QSDsan, PooPyLab, PyADM1ODE, Junction-2025, wwtw-digital-twin,
  wwtmodels/Activated-Sludge-Models), including an explicit list of what
  AquaPilot does _not_ do.

### Performance

- Client bundle split by vendor + lazy-loaded chart/settings panels: first-load JS
  went from 906.56 kB (gzip 294.12) to 133.15 kB (gzip 40.90) for the entry chunk,
  with ECharts fetched only when the trends panel scrolls into view.
- Static asset gzip results are cached by (path, mtime) instead of recompressed on
  every request.
- Incremental snapshots are built once per frame and shared across clients
  (20 clients: 0.497 → 0.295 ms/frame, −40.7%). A per-frame memo keyed on control
  values was tried and **reverted**: building the key cost more than recomputing
  (derived metrics total 6.3 µs).

### Security

- **Stored LLM API keys could be exfiltrated.** `llmConfig` `discover`/`test`
  accepted an arbitrary `baseUrl` while resolving an empty `apiKey` to the saved
  secret. The current local working tree also binds key reuse on `save` to the saved
  origin (scheme, host and port); changing origin requires re-entering the key.
- **Outbound response and address handling.** The current local working tree asks
  for identity encoding, decodes forced gzip, x-gzip, deflate and br responses,
  rejects unsupported or stacked encodings on responses with a body, and enforces response size limits
  before and after decoding. The local-use NAT64 prefix `64:ff9b:1::/48` is
  rejected even for embedded public IPv4 addresses; custom NAT64 prefixes still
  require network-level restrictions.
- **Skill import was a readable SSRF.** `agentConfig/importSkill` fetched any URL
  server-side (private networks included) and stored the body in the skill, which
  `agentConfig/get` returned verbatim. Fetching now uses a strict public-only
  guard and refuses redirects. Webhook hooks use the same guard.
- **Single malformed request could kill the process.** Query strings were parsed
  against a client-controlled `Host` header (`new URL` throws on `Host: a b`), and
  non-integer `?limit=` reached SQLite as a `LIMIT ?` binding (`datatype
mismatch`). Both raised outside any try/catch. Query parsing no longer touches
  `Host`, every HTTP handler is wrapped, and LIMIT values are truncated.
- **Permission model allowed self-escalation.** One `save` could switch
  `permission` to `open` and add a webhook hook in the same payload; open-only
  capabilities now take effect from the next save.
- **SSRF guard bypasses.** IPv4-mapped IPv6 (`[::ffff:169.254.169.254]`),
  trailing-dot hosts (`metadata.google.internal.`), AWS IMDS IPv6 and redirect
  follow-ups are now rejected; LLM response-body reads are covered by the same
  timeout as the request head.
- `qs` (transitive via Stryker) updated; `npm audit` reports zero findings.
- **0.25× and 0.5× speeds were fake.** `Math.round(SIM_MINUTES_PER_TICK * speed)`
  turned a 0.5-minute step into a full minute, so low speeds ran exactly like 1×.
  Fractional accumulated minutes are carried between frames.
- **A critical forecast could be reported as "stable".** `actionFor` checked the
  deadband before severity, so a predicted exceedance with no control delta was
  downgraded to `hold`. Critical now always wins, and non-finite model output
  produces an explicit "prediction invalid" state instead of NaN advice.
- **"Hold" was scored on guard-clamped controls**, so `chosens.controls` could
  differ from what the operator actually had set.
- **Topology validation gaps.** Non-recycle cycles passed validation and then
  crashed the solver with an empty-reference `TypeError`; connections were not
  required to run out→in, nor to match the source port's stream. Volumes above
  engineering scale (1e308) overflowed derived values to Infinity, duplicate
  train ids doubled plant volume, and the layout produced `-Infinity` coordinates
  when no main-line unit existed.
- **Incremental snapshots were barely validated.** `effluent: {}` passed the
  three-field check and crashed the page; `tanks` were merged by id so added or
  removed units never appeared; influent quality froze at connect time. Patches
  now get field-level validation and tank sets follow the patch.
- **WebSocket token subprotocol broke reconnects.** Base64 tokens contain
  `=`/`+`/`/`, which are illegal in `Sec-WebSocket-Protocol`; `new WebSocket`
  threw outside any handler and the reconnect chain died. Tokens now travel
  base64url-encoded under `token.b64.`.
- **Slider drags flooded the control channel.** A range input fires ~60 Hz; the
  server allows one control change per 500 ms, so nearly every event was rejected
  with a notice and the final value could be dropped. Sliders are throttled with a
  trailing commit.
- **Forecast bands lingered after reset.** `setOption({notMerge:false})` kept the
  previous P10/P90/P50 series when `forecastBand` became null.
- Login probe failure no longer fails open; agent settings keep unsaved edits when
  a save fails; history replay reports 401/403 instead of "no data yet"; the
  topology editor's `dirty` flag no longer stays true forever.
- Log redaction covers `apiKey`/`accessToken`/`privateKey`; the watchdog no longer
  broadcasts an absolute config path.

## [0.4.0] — 2026-10-27

Six unbounded `[Unreleased]` blocks accumulated between v0.3.0 and this release; they are
merged here unchanged (newest first) so "what shipped in which version" is answerable again.
Minor version, not patch: the release adds user-facing capabilities (flowsheet authoring,
version history, drag-to-connect, along-train profile, custom model onboarding, Agent
settings) alongside the correctness fixes.

### Added

- **Flowsheet version history with rollback.** Each apply and each preset switch appends
  to `data/topology-history.json` (newest 20, ~18 KB each; `AQUAPILOT_TOPOLOGY_HISTORY`
  relocates it). The boot topology is seeded as v1 (`标准厂基线` / `启动恢复`) so there is
  always something to roll back to. The editor's new 版本 tab lists revision, label,
  unit and connection counts and offers a one-click 回滚. A rollback re-applies the old
  document through the same readiness validation and 30-day warm-up and records it as a
  **new** revision — `revision` only ever grows, so client caches and audit chains stay
  unambiguous. Exposed as `GET /api/topology/history` and WS
  `{ type: 'topology', action: 'history' | 'revert' }`.
- **Along-the-train profile in the unit inspector.** Selecting any main-train unit
  renders the five-stage DO / NH₄ / NO₃ walk through the train with the current unit
  highlighted, so an operator can see _where_ nitrification and denitrification happen
  instead of only the selected tank. Non-train units (blower, chemical) show nothing,
  and a snapshot without live reactor state does not render an empty table
  (`src/model/trainProfile.ts`, 6 unit tests + 3 inspector tests).
- **Drag-to-connect on the flowsheet.** Dragging from an outlet dot to an inlet dot
  creates a connection with a rubber-band preview; a <6 px gesture still counts as a
  click. Both entry points share one `addConnection`, so stream inference, duplicate
  rejection and the `recycle` flag cannot drift apart. The ports now expose
  `data-unit` / `data-port` (also used by assistive tech and end-to-end tests).

- **Batch delete in the flowsheet editor.** Delete/Backspace and a toolbar
  「删除选中」 button now remove every selected unit together with all connections,
  train entries, stored positions and waypoints — in one undoable step. The earlier
  implementation deliberately deleted only the last selected unit.
- **Hand-routed connection waypoints.** In edit mode every connection shows a
  midpoint handle; dragging it pins an orthogonal waypoint stored under the
  topology's new `routes` field, further handles can be added, and a × restores the
  automatic corridor route. Waypoints survive apply/reload and are drawn as H/V
  segments only.
- **Ten-layer clarifier profile in the unit inspector.** The Takács settler layer
  concentrations are now sent in the snapshot (`clarifier.profile` +
  `feedLayer`) and rendered as ten bars with the feed layer highlighted.
- **`GET /api/history/alarms`.** Persisted alarms, newest first, optionally scoped to
  a run. The server now records an alarm row the first time each code becomes
  active, so `/api/history/stats` no longer reports a permanently empty alarms table.
- **The flowsheet now survives a restart.** Applying a topology or switching a preset
  writes the document (units, links, hand-placed positions, connection waypoints) to
  `data/topology.json` (0600, atomic rename) and the next start restores it. A damaged
  or non-runnable file falls back to the standard plant with a logged reason instead
  of silently losing the layout.

#### the flowsheet is now actually edible, like a process simulator

- **Drag-and-drop authoring.** Palette items can be dragged onto the canvas (or
  clicked to add); the drop point snaps to a 14 px grid. Units already on the
  canvas can be dragged freely, and their coordinates persist in the topology's
  new `positions` field so undo/redo, save and reload all keep the layout. An
  「自动排列」 toolbar action clears manual coordinates and returns to the layered
  auto layout.
- **Visible ports and click-to-connect.** Every unit renders a dot for each port on
  its boundary (inlets on the left, outlets on the right, coloured by stream).
  Clicking an outlet then an inlet creates the connection using the _target_ port's
  stream type; duplicate links are rejected at the click rather than surfacing as a
  validation error afterwards.
- **Auto-splice for new biological tanks.** Dropping an anaerobic/anoxic/aerobic
  unit inserts it into the main train between the previous last train unit and its
  downstream node (rewriting that edge instead of adding a second one), so a new
  tank passes validation with 0 errors and the plant can be applied immediately.
- **Per-unit inspector.** Selecting any unit in the monitoring view opens a floating
  panel with its volume, live DO/MLSS/NH₄/NO₃, clarifier blanket, flowsheet degree,
  and only the controls that unit declares in `interventions` — aeration tanks show
  DO/dosing, the clarifier shows RAS/WAS — each writable through the same control
  channel as the side panel.
- **Collapsible side-panel groups.** 工艺模板 / 工艺控制变量 / 工况注入 (and the
  decision panel's candidate comparison) now collapse to one summary row that keeps
  the current DO / recirculation / PAC / active-scenario reading visible.

#### selection, alignment and unit-level polish

- **Multi-select with marquee.** Drag on empty canvas to box-select; Shift/Ctrl+click
  to add or remove. Selected units move together (one undo step), and the toolbar
  grows an align/distribute group (left/right/top/bottom, horizontal/vertical
  distribute) that works off the selection bounds.
- **Keyboard editing.** Arrow keys nudge the selected unit by one 14 px grid step
  (Shift = 5), Delete removes it together with its links, Esc clears the selection.
  An always-visible hint bar in the editor lists these bindings.
- **Port colours and labels.** Port dots now take their stream colour (influent
  blue, mixed liquor green, RAS amber, air pale blue…) and show a two-character
  stream label on hover or while connecting.
- **Unit icons.** Every unit kind has a monospace glyph in its title bar
  (≣ 格栅, ◉ 好氧, ◎ 二沉, ≋ 鼓风…), so the flowsheet reads without labels at a glance.
- **Unit inspector grows 设备参数.** The unit's `meta` (metre type, blower count,
  surface loading…) is available behind a disclosure, and the panel shows the kind
  icon plus volume/area/depth.
- **Collapsible trend strip.** The three trend charts collapse to one header row,
  handing the height back to the flowsheet (canvas 339 → 530 px at 1280×720);
  re-expanding restores all three charts without re-initialising them.
- **Settings moved into one menu.** 模型设置 and Agent 设置 collapse into a single
  top-bar 设置 dropdown that also shows the current model / persona / permission
  inline, and both configs are fetched on connect so the menu is never stale.

#### the AI operator is now configurable from UI, chat, CLI and file

- **Agent 设置 dialog (top bar, six tabs).** Persona (name/role/tone + answer length),
  prompt blocks (enable/edit/add/delete), skill library (4 built-ins + custom + URL
  import), declarative hooks, constraint engineering, and the permission matrix with
  a read-only core-protection list. A "preview composed prompt" button renders the
  exact system prompt that will be sent, including the draft — so what you see is
  what runs.
- **Chat commands.** `/命令` lists the syntax; `设置角色 首席值班长`,
  `添加技能 名称|触发词,触发词|正文`, `添加钩子 名称|事件|匹配|动作|目标`,
  `约束 允许控制 doSetpoint,pacDose`, `约束 人工确认 开`, `权限 完全放开`,
  `列出技能/钩子/提示词`, `恢复默认配置` all mutate the same store the UI uses.
  Commands are parsed before the rule engine, so a config command never returns a
  plant-status answer.
- **CLI + hot reload.** `scripts/agent-config.ts` (show / set-persona / add-skill /
  add-hook / add-prompt / set-constraint / permission / reset) writes
  `data/agent-config.json` atomically; the server watches its mtime and reloads
  without a restart. A direct file edit behaves the same way.
- **Constraints actually constrain.** `allowedControls` is enforced on manual
  control writes (the server rejects the patch with a readable reason) and on AI
  moves (out-of-scope keys are pinned to the current value); `maxStepPct` clamps
  every AI control move by the percentage of each control's _range_; and
  `requireHumanApproval` stops automatic execution while keeping the suggestion.
- **Declarative hooks.** alarm / decision / chat / config events trigger notice,
  log, skill or webhook actions with a per-key cooldown. Hooks never execute shell;
  webhooks require the `open` permission. For the current stricter public-only
  webhook guard, see the Unreleased security notes.
- **Permission matrix with a real core-protection boundary.** `readonly` blocks all
  writes, `standard` allows everything except webhook hooks and step > 30 %,
  `open` allows the rest. Effluent limits, safety guardrails, authentication,
  secrets and kinetics are outside the writable schema and stripped during
  normalization at every level, with a warning returned to the caller.
- **自检 (watchdog) panel.** The server evaluates nine deterministic checks every
  10 seconds (tick errors, clock progress, tick latency, model fallback rate,
  persistence, Agent config warnings, hook failures, config file presence, client
  connections) and broadcasts a report only when the verdict changes. Each finding
  carries an actionable next step.

#### custom model onboarding in the UI

- **模型设置 dialog (top bar).** Connecting a model is now
  a real UI flow: pick a protocol, paste a base URL (one-click presets for
  OpenAI, DeepSeek, 智谱 GLM, 通义千问, Kimi, UniSound MaaS and local Ollama),
  paste the key, and the dialog discovers the live model list from the endpoint.
  The list expands for selection with a filter field; clicking a model fills its
  id and locks in the matched capabilities.
- **Three native protocols, zero new dependencies.** `src/ai/providers.ts`
  speaks OpenAI-compatible (`/models`, `/chat/completions`), Anthropic Messages
  (`/v1/models`, `/v1/messages`) and Google Gemini
  (`/v1beta/models`, `:generateContent`). The existing `AQUAPILOT_LLM_*`
  environment variables still work as a headless fallback.
- **Automatic capability matching.** Context window, output limit and the tools /
  vision / reasoning / streaming flags come from endpoint metadata when present
  and from model-name inference otherwise. 自动 can be switched to 自定义 to
  override every value; the override is what gets saved.
- **连接测试 button.** Issues a real chat completion and reports latency plus the
  model's reply, or a readable cause (`鉴权失败（HTTP 401）…`, `端点不存在`,
  `触发限流`, `请求超时`). Reasoning models that burn a small budget on
  `reasoning_content` and return an empty `content` with `finish_reason: length`
  are retried once with a larger budget instead of being reported as failures.
- **Server-side configuration store.** `data/llm-config.json` (mode 0600) is
  hot-read on every chat turn; the browser only ever receives
  `hasKey` + `apiKeyMasked`. The current local working tree restricts empty-key
  reuse to the saved origin; see the Unreleased security notes.
  Requests travel over the existing WebSocket (`llmConfig` frames) with a
  `requestId` and an 800 ms per-socket rate limit.
- **SSRF guard on user-supplied base URLs.** Only `http(s)`, no embedded
  credentials, and cloud metadata hosts plus `169.254.0.0/16` are refused, while
  localhost and private ranges stay usable for self-hosted endpoints.

### Changed

- **Coverage thresholds re-pinned to the Node 20 measurement.** The previous gate
  (lines 91 / branches 82 / functions 93) came from an older suite; on the current one
  Node 20 measures 90.70 / 81.04 / 95.81, so the `node: [20, 22]` CI matrix would have
  failed on branches. Thresholds are now 90 / 81 / 95 — still above any real regression
  (a one-point drop fails) but valid on both runtimes.
- **One forcing module.** Diurnal flow, seasonal temperature, scenario envelope, toxic
  suppression, aeration capacity and recycle derating had up to five copies across the
  two engines. They now live in `src/sim/forcing.ts` and both the engine and the
  forecast clone call the same functions.
- **One alarm rule table.** `sim/networkEngine.raiseLimitAlarms`, the server's
  `currentAlarms` and the reference engine each had their own thresholds, severities
  and messages. All three now consume `src/sim/alarmRules.ts`; the metric strings and
  limits are identical everywhere.
- **One presentation table.** Stream colours/widths/dash/labels and unit icons/labels
  were duplicated in `PlantCanvas`, `ProcessEditor` and `UnitInspector`. They now come
  from `src/shared/streamMeta.ts`; a test fails if a component embeds a colour literal.
- **One clock formatter.** `D2 03:40` was hand-assembled in eight places (charts,
  replay, alarms, exports, report, top bar). All of them call `src/shared/time.ts`.
- **One tariff table.** The shadow benchmark hard-coded 0.68 ¥/kWh and 2.2 ¥/kg PAC;
  it now reads `TARIFF` from `kinetics.ts`, so a price change cannot silently skew the
  AI-vs-fixed comparison.
- **One plant geometry.** `PLANT.tanks` / `BIO_VOLUME` duplicated the topology's tank
  list for the reference engine; the reference geometry is now derived from
  `PLANT_TOPOLOGY`.

- **Overview canvas is denser and readable.** Node sizes, gaps and lane spacing
  were tightened (the corridor heights were retuned so no pipe crosses a unit —
  caught by the existing no-crossing test) and the auto-layout width dropped, taking
  the overview from 44 % to ~51 % at the same viewport. The authoring view now opens
  at 1:1 with scrolling instead of being squeezed to fit.

### Fixed

- **Three test entry points wrote into the developer's real `data/`.** Turning off
  `AQUAPILOT_PERSIST` only disables SQLite; the flowsheet document, its version history
  and the model/Agent configs are separate files. Measured pollution: `npm run e2e`
  clicked 「应用到仿真」 and grew `data/topology-history.json` to 66 KB with test plants,
  and `tests/topologyStore.test.ts` constructed `new TopologyStore(path)` without the
  second argument, so its default history path was the real `data/topology-history.json`.
  The E2E and media scripts now point every config path at `out/<script>-data/`, and the
  store test passes an explicit history path inside its temp dir.
- **What-if forecasts simulated the wrong severity.** The forecast clone hard-coded
  `magnitude: 1`, but the field's meaning differs per scenario: `blower_failure` uses
  it as _remaining_ aeration capacity (1 = no fault) and `winter` as the target water
  temperature in °C. Consequences measured before the fix: "what if the blower fails"
  returned the baseline NH₄ bit-for-bit (0.67 vs 0.67) while the real fault drives it
  to 8.04 mg/L; winter forecast produced 8 °C instead of 12 °C. The clone now reads
  `SCENARIOS[type].defaultMagnitude`, and the scenario window is stretched to cover the
  whole forecast horizon (power outage defaults to 45 min against a 240 min forecast, so
  the last sample used to be back to normal operation).
- **`aerationCapacityOf` could amplify aeration instead of derating it.** The protocol
  allows `magnitude` 0–30 (reserved for storm/shock multipliers); feeding that into the
  blower formula produced a capacity of up to 30× (3000 % oxygen). Non-finite input
  produced `NaN` for the whole aeration factor. The value is now clamped to 0–1 and a
  non-finite magnitude falls back to the 0.5 default.
- **An injected scenario never disappeared from the UI.** `scenario` was only present in
  full snapshots, so after the window ended (and after `清除场景`) the control panel kept
  showing 「进行中 · 剩 N 分钟」 forever. The incremental patch now carries `scenario` and
  `snapshotMerge` applies it; verified in the browser: server `scenario=null` after the
  window → UI summary count returns to 0.
- **Per-tank MLSS was a disguised plant average.** The snapshot repeated one global
  `biomassKg / bioVolume` value on every reactor, so five tanks all read 2475 mg/L and
  looked like per-zone measurements. `server/tankStates.ts` now emits
  `mlssSource: 'plant-average' | 'reactor'`: in the simplified model the value is the
  plant average and the inspector labels it 「全厂均值」; in ASM1 mode each reactor's
  own particulate components (X_I+X_S+X_B_H+X_B_A+X_P)/1.42 are used, giving genuinely
  different concentrations per zone (2339/1943/1931/1924/1918 in the standard plant).
  Full snapshot and patch frames now derive tanks from the same function.
- **Port dots had no unit binding in the DOM.** End-to-end tests could only guess a
  dot's owner by render order and screen readers could not say which device a port
  belonged to; the port layer now carries `data-unit`, each dot `data-port`.
- **Slow closed-loop test exceeded the 20 s timeout under coverage instrumentation.**
  The test measures whether DO stays controlled over 48 cycles, not the ensemble; it now
  runs with `robust: false` (the ensemble adds three trajectories per candidate).

- **Per-tick derived work was recomputed 2–3×.** `buildPatch`/`buildSnapshot` called
  `currentAlarms` twice, `estimateMargin` three times and rebuilt health/attribution
  for every client. Each is now computed once per frame.
- **Prediction clones deep-copied the compiled network.** `structuredClone` cost
  0.146 ms per forecast; a shallow clone of the mutable fields costs 0.0006 ms and
  shares the read-only compiled result. Single step 0.0175 → 0.0118 ms, nominal
  decision 142.5 → 104.7 ms, robust decision 199.4 → 134.9 ms, 30-day warm-up
  495 → 390 ms.
- **Hot loop filtered and sorted the edge list every step.** `CompiledNetwork` now
  carries `incomingByReactor` / `outgoingByReactor` / `order`, built once at compile
  time.
- **Production gates ran on the retired engine.** `engine.test.ts`, `agent.test.ts`,
  `coverage-extra` and `network.test` asserted the fixed five-tank reference engine —
  a path the server no longer executes. They now run `networkEngine`, so the gates
  cover what ships.

- **`carbonDose` was a fake control.** It was only added to the chemical-cost ledger;
  0 and 60 mg/L produced bit-identical effluent (measured, four doses). External carbon
  is now injected as readily biodegradable COD into the anoxic reactor (the
  denitrification zone), which is where a real plant doses it: TN 11.44 → 9.37 mg/L
  and anoxic NO₃ 1.28 → 0.38 at 60 mg/L. `tests/carbonDose.test.ts` (4 cases) locks
  the monotonic response, the zone scope and that dosing is still billed.

- **Nitrification yield was 0.88 instead of 1.0.** Every gram of ammonia oxidised
  produced only 0.88 g of nitrate, so 12 % of nitrified nitrogen disappeared and the
  plant's nitrogen balance was systematically optimistic. Both engines now use
  `KINETICS.nitrateYieldPerNitrifiedN = 1.0`; denitrification was retuned in the same
  commit (`kDen` 4.6 → 8.0) because the corrected balance otherwise pushes TN over
  the limit (15.40 mg/L at the old kDen). Measured after the pair: TN 11.18 mg/L,
  nitrogen removal 65 % → 75 %. `tests/nitrogenBalance.test.ts` (8 cases) locks the
  stoichiometry, the removal range and the scenario responses.

- **Drag delta accumulated per frame.** Node dragging used the just-laid-out
  coordinates on every pointermove, so a two-grid drag moved three grids. The
  gesture now snapshots its origins and moves by `origin + total delta`.
- **Manual positions ignored utility and sludge units.** `applyManualPositions` ran
  before the blower/chemical/thickener nodes were placed, so dragging them had no
  effect. Positions are now applied in two passes.
- **Arrow keys teleported auto-laid-out units to the top-left.** Nudging used
  `positions[id] ?? {0,0}`; it now starts from the rendered position (`nudgeUnit`).
- **Incremental patches dropped controls, totals, F/M and alarms.** The client kept
  the values from the last full snapshot, so AI-executed setpoints, the cumulative
  water/energy/cost block and the alarm history stayed frozen. Merging moved into
  `snapshotMerge` (unit-tested) and the patch now carries those fields.
- **Trends froze after a reset or topology change.** Each client's incremental
  cursor stayed at the old simulation time while the buffer restarted at t=0. Full
  snapshots now re-sync the cursor to the buffer tail.
- **SMIL animation regression.** The flowing-dash overlay was still an SVG
  `<animate>` element, the mechanism previously measured at 92 % main-thread time;
  it now uses the `flow-pulse` CSS animation (0 `<animate>` elements in the DOM).
- **Topology apply trusted arbitrary JSON.** `topology.apply` frames were cast to
  `ProcessTopology` after a single `Array.isArray` check. `sanitizeTopologyInput`
  now validates units, ports, connections, train, positions and routes, caps counts
  and coordinate ranges, and rejects malformed frames before the engine sees them.
- **AI decision cadence drifted with playback speed.** Decisions fired on
  `tick % 30`, i.e. every 60 simulated minutes at 1× and every 240 at 4×, despite
  the UI promising a 15-minute cycle. Cadence is now based on simulated time
  (`aiCadence.ts`).

- **自检面板的告警项没有样式。** 数据里的严重度是 `warn`，而 `.issue` 的
  CSS 选择器写的是 `[data-sev='warning']`，两者对不上，警示项渲染成了默认的
  灰边——看起来像"正常项"，实际是模型降级/钩子失败。现在面板做 severity 映射
  （`warn → warning`），并由 `tests/watchdogPanel.test.tsx` 锁定。
- **画布缺渲染层测试。** 端口数量/配色、多选标记、单元图标、端口点击回调都没有
  断言，只有浏览器手工验证。新增 `tests/plantCanvas.test.tsx`（8 项）补上，
  并在测试里补了 jsdom 缺失的 `ResizeObserver` 桩。

- **Reasoning models produced no "model supplement".** u2-flash spends small token
  budgets entirely on `reasoning_content` (empty `content`, `finish_reason:
length`, 17–39 s). The chat path now uses a reasoning-aware budget/timeout,
  retries once with a larger budget, and exposes a new 推理强度 control
  (自动 / 压低思考 / 关闭思考) that maps to `enable_thinking` / `reasoning_effort` /
  `thinking` for OpenAI-compatible endpoints.
- **Grounded-number check rejected legitimate answers.** It only accepted numbers
  that appeared literally in the grounding text, so "去除率约 89.6%" (derived from
  337 and 35) was thrown away. The check now accepts exact derivations (difference,
  ratio, percentage change, and ratio × 100 when a ≤ b) while still rejecting
  fabricated magnitudes; a divide-by-zero path that let arbitrary numbers match
  through `Infinity` was also closed.
- **Insights showed "100 % saving" on a freshly reset plant.** Zero accumulated
  volume produced a 0 kWh/m³ reading; the panel now shows 数据不足 until it has a
  real sample and hides the percentage delta.

### Removed

- **Phantom intervention keys.** `aerationOn` and `pumpSpeed` were listed as unit
  interventions and shown in the editor palette, but neither exists in
  `ControlSettings` / `CONTROL_BOUNDS`; the inspector had to filter them by name at
  render time, i.e. the UI advertised controls that could not be written. Both keys
  are gone and `tests/interventions.test.ts` asserts every declared intervention is
  actually writable.
- `legacyModel` adapter, `unitsByKind`, `neighboringUnits`, `createShadowBenchmark`,
  `looksLikeCommand`, `commandNeedsOpenPermission`, `AGENT_CAPABILITIES`,
  `summarizeForLog`, `permissionLabel`, `capabilitiesFor`, `unitIcons.ts`,
  `state.edgeFlows`, `CompiledReactor.inlets` / `receives*`, `PLANT.tanks`,
  `BIO_VOLUME`, `AEROBIC_VOLUME`, `TankConfig`, `TankKind` — 855 deleted lines in total.
- The `plantModel ↔ networkEngine` import cycle (the leg adapter was the back-edge) and
  the `shared/protocol → server/benchmark` reverse dependency.

### Docs

- READMEs: test count and coverage are refreshed at release time (794 tests, 92.9 % lines /
  82.4 % branches on Node 24, 90.7 / 81.0 on Node 20), source tree updated
  (forcing/alarmRules/topologyEdit/topologyInput/trainProfile/tankStates/topologyStore added,
  reference engine removed from the runtime description).
- `docs/BENCHMARKS.md`, `docs/DEPLOYMENT.md`, `docs/UI-ARCHITECTURE.md` and
  `scripts/README.md` were re-measured against this build; every number now names the
  command that produced it.
- `.aqg/code-construction/debt-payoff-and-theory-audit.md` and
  `.aqg/code-construction/cross-round-audit.md` record the two audit rounds below.

### Audit trail (measured, not opinion)

| #   | Finding                                                                                     | Evidence                                                                           |
| --- | ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| T1  | Simplified nitrification runs ~420× the ASM1 rate constant, compensated by a biomass factor | `kNit=14/h` vs `ASM1 mu_A/24≈0.033/h`, `bf=xBiomass/DESIGN_MLSS`                   |
| T2  | **Fixed together with T3**: default control exceeded the 15 mg/L TN limit                   | 15.40 → 11.18 mg/L at seed 7                                                       |
| T3  | **Fixed**: nitrate yield was 0.88, so 12 % of nitrified N vanished                          | `KINETICS.nitrateYieldPerNitrifiedN = 1.0` + `kDen` 4.6 → 8.0                      |
| T4  | **Fixed**: every tank reported the plant-average MLSS                                       | `server/tankStates.ts` now labels `mlssSource`; ASM1 mode gives per-reactor values |
| T5  | ASM1 and simple modes expose different TP definitions through one field                     | simple 0.010 vs asm1 2.509 mg/L                                                    |
| T6  | Takács thickening zone has ~4 distinct values                                               | profile `8,13,22,53,254,258,259,260,259,5474`                                      |
| T7  | Clarifier solids balance residual 1.5 %                                                     | 7020 vs 6917 kg/h steady state                                                     |
| T8  | **Fixed**: `carbonDose` changed cost only                                                   | now enters the anoxic zone; TN 11.44 → 9.37 at 60 mg/L                             |

## [0.3.0] — 2026-10-24

### Changed (branch and hosting cleanup)

- **Default branch is `main` on every remote.** The repository was created on
  `master`; all five hosted copies now use `main` as the default branch and the
  `master` refs have been deleted. CI triggers watch `main` only.
- **AtomGit is GitCode, not a sixth platform.** Both hostnames resolve to the same
  IPs, share the same API (`api.atomgit.com` and `api.gitcode.com` return the same
  repository id for `badhope/aquapilot`), and share credentials. The duplicate
  `atomgit` remote, `.gitcode/workflows/` and the unused `.gitlab-ci.yml` were
  removed; the delivery surface is five repositories on three services
  (GitHub ×3, Gitee, GitCode).

### Added

- **Robust decision layer.** The decision engine now runs a fixed three-member
  parameter-perturbation ensemble (inflow ±15 %, COD/NH₄ ±20 %, TP ±15 %,
  water temperature ±1.5 °C, biomass ±10 %) on the shortlisted candidates and
  folds the exceedance probability into the ranking. The recommendation reports
  `exceedanceProbability` and a P10/P50/P90 band; when the model cannot support
  perturbation (legacy adapter) the UI says "not evaluated" instead of showing a
  fake 0 %. Measured cost: 215 ms per decision on the production engine
  (`scripts/bench.ts`), still far inside the 30 s decision cycle.
- **Shadow benchmark (AI vs fixed strategy).** A second plant runs the same seed,
  the same influent and the same initial state under a fixed manual control set.
  Both sides accumulate compliance minutes, energy, cost and effluent score; the
  Benefits panel shows the live comparison and marks samples shorter than six
  hours as indicative. A two-day offline run measured 92.3 % vs 56.7 % compliance,
  0.150 vs 0.159 kWh/m³ and ¥0.142 vs ¥0.196 per m³.
- **Topology presets.** Three runnable plant layouts (`A²/O standard`,
  `A²/O enhanced denitrification`, `A/O without anaerobic zone`) are derived from
  the standard topology and validated by readiness + compile + 30-day warm-up in
  `tests/release030.test.ts`.
- **Data export.** `GET /api/export/snapshots.csv`, `/api/export/decisions.csv`
  and `/api/export/report.md` (a one-page Markdown shift report). The UI downloads
  them with the session token in a header, never in the URL.
- **Optional LLM dialogue.** Set `AQUAPILOT_LLM_BASE_URL`, `AQUAPILOT_LLM_MODEL`
  and optionally `AQUAPILOT_LLM_API_KEY` to add a second, model-written answer on
  top of the rule engine. The adapter speaks OpenAI-compatible
  `/chat/completions`, sends only computed facts, rejects answers containing
  numbers that do not appear in the grounding text, and silently falls back to
  the rule engine on timeout, HTTP error or ungrounded output. `llmCalls` and
  `llmFallbacks` are exported as Prometheus counters.
- **Cumulative-volume integration.** `NetworkSimState.totals` now integrates
  inflow, energy and waste sludge per step. The four snapshot totals no longer
  extrapolate from the current rate, which overstated inflow and energy whenever
  flow was above the instantaneous value.
- **Alarm attribution and plant health.** Every active alarm now carries the
  affected process unit, the most likely cause (toxicity suppresses nitrification
  before low DO is blamed), an executable action and a trend-extrapolated
  consequence with the metric's limit. A five-part weighted health score
  (effluent margin 35 %, DO 15 %, SRT 15 %, clarifier 20 %, alarms 15 %) is
  exposed in the snapshot and shown in the top bar and alarm panel. Covered by
  `tests/alarmAttribution.test.ts` (15 cases) and three component cases.
- `GET /api/presets`, `tests/release030.test.ts` (20 contract tests), a media
  generator (`scripts/media.ts`) and refreshed screenshots / demo video.
- Test suite 347 → 381: alarm attribution (15), AuthGate token lifecycle (5),
  plus component coverage for the health block and attribution rows.

### Changed

- **Secondary clarifier sized to BSM1 surface loading.** 2 400 → 3 600 m²
  (0.56 m³/(m²·h) at design flow, BSM1 reference is 0.51). At the old area the
  steady-state effluent SS sat at 11.1 mg/L, permanently above the 10 mg/L
  class-1A limit, and the AI entered emergency mode at every decision cycle
  because of an unattainable constraint. At 3 600 m² the steady state is
  SS 7.6 mg/L, COD 38.7 mg/L and the recommendation returns to normal mode.
- **KPI strip** now surfaces effluent TN as a seventh tile, so every discharge
  limit in `LIMITS` has a visible indicator.
- Influent and effluent stream colours differ (blue vs teal); previously both
  used the same hex value and could not be told apart in the flowsheet.
- Decision candidates carry `exceedanceProbability` in the shared
  `DecisionCandidate` type so the panel can render it without casts.
- `stepShadow` resets the shadow plant from the _same_ default controls and
  warm-up as the main plant before switching to the fixed strategy; comparing a
  differently-initialised plant measures initial conditions, not strategy.
- Dockerfile creates and chowns `/app/data` before `USER node` (persistence
  previously failed silently with EACCES when running as the non-root user).
- Savings metric and KPI now use integrated totals; the "cumulative chemical and
  sludge" line reads the cumulative ledger rather than today's counter.

### Fixed

- **Trend stream stopped after 720 points.** Incremental patches used the number
  of received points as a cursor; once the ring buffer filled, `slice(count)` was
  always empty and every connected client's charts froze while the simulation
  kept running. Now a timestamp cursor (`src/server/trendCursor.ts`) sends exactly
  the new points, with a regression test that rolls the buffer.
- **Stored-token dead end.** `AuthGate` used to accept any token found in
  sessionStorage without verifying it; after rotation the page loaded but the
  WebSocket was rejected, leaving a permanent "reconnecting" state with no way
  to re-enter the token. The gate now probes `/api/snapshot` and re-prompts.
- **Missing effluent alarms.** BOD₅ and TN exceedances had no alarm code even
  though both are discharge limits; they now raise `EFF_BOD` / `EFF_TN`.
- **A/O preset claim.** The first template attempt removed the anaerobic tank by
  deleting units; that leaves the influent and RAS ports dangling. The preset now
  re-kinds the tank to anoxic, which is what an A/O plant actually looks like.
- **Two tariff tables.** `src/sim/config.ts` carried a second `TARIFF` (and an
  unused `SETPOINT_LIMITS`) alongside `src/sim/kinetics.ts`; the engine now reads
  the single source and the duplicate is gone.
- `<meta name="color-scheme">` said `light` on a permanently dark UI, causing
  light form controls and scrollbars in Firefox.

### Removed

- Unused `TARIFF` / `SETPOINT_LIMITS` exports from `src/sim/config.ts`.

### Implementation notes

- The secondary-clarifier area change (2 400 → 3 600 m²) is a **model correction**,
  not a tuning trick: at the old area the steady state violated the plant's own
  discharge limit (SS 11.1 mg/L vs 10), which made the AI enter emergency mode at
  every cycle. The new area matches the BSM1 design surface loading within 10 %.
- The shadow benchmark resets the manual plant from the **same** warm-up and the
  **same** default controls before switching to the fixed strategy. Comparing two
  differently-initialised plants would measure initial conditions, not policy.

## [0.2.2] — 2026-10-23

### Fixed

- **Autotrophic nitrification stoichiometry was understated 16.8×.** Each gram of
  autotrophic biomass growth must oxidize 1/Y_A = 4.17 g of ammonia nitrogen; the
  stoichiometric row carried 0.247 g. The nitrogen conservation test stayed green
  because S_NO was excluded from the ledger — the books were self-consistent but
  wrong. Found by the BSM1 Table 6 benchmark, where nitrification could never
  establish itself. (`src/sim/asm1.ts`)
- **Anoxic growth missed the denitrification alkalinity credit** (+1/14 mol per g
  of nitrate nitrogen reduced), and nitrification drew only 1/14 instead of 2/14
  mol alkalinity per g N. Effluent alkalinity now lands within 2% of the official
  benchmark value.
- The default settler feed layer moved from the 6th to the 5th layer (top-down) to
  match the official "2.2 m from the bottom" specification.

### Added

- **BSM1 Table 6 benchmark** (`src/sim/bsm1.ts`, `tests/bsm1-benchmark.test.ts`):
  the five-tank BSM1 open-loop configuration (Qintr 55 338 m³/d, KLa 240/240/84
  d⁻¹, Henze-1987 parameter set used as tabulated) runs to steady state and is
  compared against the official values. Effluent S_S deviates −2.6%, S_NO +7.4%,
  S_ALK −2.0%, S_O +7.6%, autotroph biomass ≈ official; S_NH −19.6% (0.34 gN/m³
  absolute, under 1% of the nitrogen flux) is locked with a 25% regression gate
  and tied to the known settler limitation.
- Mutation testing pilot (Stryker, devDependencies only) scoped to
  `src/sim/asm1.ts` + `src/sim/takacs.ts` via `npm run mutation`; not wired into
  CI (measured runtime recorded in `docs/AUDIT-REPORT.md` §12.3).
- Rejection-path tests for `createRuntime` (unreadable and uncompilable
  topologies), closing the `topologyRuntime` branch gap.

### Changed

- Test thresholds recalibrated to the corrected physics, each with its measured
  justification: long-SRT CSTR autotroph biomass >2 (chemostat mass balance) with
  a new `S_NO > 20` nitrification lock; network-plant autotroph biomass >30
  (measured 66); effluent SS gates 10 → 15 (measured 11.1; official BSM1 steady
  state is 12.5 — the 10 mg/L class-1A limit presumes filtration). Test count
  315 → 324; branch coverage 85.43% → 85.85%.

## [0.2.1] — 2026-10-23

### Fixed

- **Unknown `/api/*` paths returned `200` with the SPA shell.** A client asking
  for JSON got HTML. They now return `404` with a JSON body.
- **Every `/api/*` route accepted any HTTP method.** `POST /api/snapshot` and
  `OPTIONS` both answered `200`. All API routes are read-only, so non-`GET`/`HEAD`
  requests now return `405` with `Allow: GET, HEAD`.
- **Route matching used `startsWith`.** `/api/snapshot-evil` matched
  `/api/snapshot`; routes now compare the exact pathname.
- **Missing static assets fell back to `index.html`.** `/assets/missing.js`
  answered `200 text/html`, so the browser executed HTML as JavaScript. Only
  extension-less client routes fall back now; assets return `404`.
- **`WebSocket` metrics were wrong in two ways.** `aquapilot_ws_connections` was a
  counter that only ever grew (now a gauge of open connections), and an `error`
  followed by `close` counted the same disconnect twice. `accepted` is now its own
  counter, `aquapilot_ws_connections_total`.
- **`src/server/index.ts` contained a literal NUL byte** in the path-traversal
  guard. Tools that sniff for binary content treated the file as binary; the
  check now uses the `\u0000` escape.

### Added

- `src/server/httpRoutes.ts` — pure path/method predicates with 5 unit tests that
  lock the four routing regressions above.
- `docs/API.md` — every HTTP endpoint and the WebSocket message contract.
- `Dockerfile`, `.dockerignore`, `.env.example`, `CODE_OF_CONDUCT.md`,
  `.github/dependabot.yml`, `.github/CODEOWNERS`, `scripts/README.md`.

### Changed

- `SECURITY.md` no longer claims "Authentication: None" or "In-memory state only",
  both of which stopped being true in 0.2.0.
- `docs/QUALITY-ROADMAP.md` carries a status banner: it is a 2026-10-21 snapshot,
  not a description of the current code.
- Test count 307 → 315.

### Removed

- 34 `scripts/__diag_*.ts` one-off diagnostics and 8 superseded check/e2e scripts.
  Their conclusions live in tests and in `docs/AUDIT-REPORT.md`; the scripts were
  never referenced by any doc, CI job or npm script.

## [0.2.0] — 2026-10-22

### Added

- **`/api/metrics`** in Prometheus text format, plus `?format=json` for humans.
  Counters cover HTTP by route/status, auth failures, rate limiting, rejected
  WebSocket frames, AI cycles, simulation ticks, and persistence flushes;
  a latency histogram covers 5 ms – 10 s.
- **Structured logging.** Every server event is a single JSON line with
  `ts`/`level`/`msg` plus context. Credential-shaped fields are redacted, and
  circular references degrade to `[circular]` instead of throwing.
- **SLO definitions in code** (`src/server/observability.ts`) mirrored in
  `docs/SLO.md`, with suggested alerting thresholds.
- **Backup and restore.** `npm run backup -- create|restore|list` writes a
  consistent snapshot via `VACUUM INTO` and refuses to restore a file it cannot
  verify. Restore is a two-step operation: preflight by default, `--yes` to apply.
- **Component tests** (jsdom + Testing Library) for the decision, alarm, control,
  insights and chat panels — 17 cases covering render, callbacks and empty states.
- **Layout regression tests** asserting that no flowsheet connection crosses a
  unit body, and that corridor edges are not labelled.
- **ESLint 9 + Prettier 3** with `npm run lint` / `npm run format` wired into
  `npm run verify` and CI.

### Changed

- `stepNetwork` split into seven named phases (hydraulics, reactors, clarifier,
  biomass, effluent, energy/cost, alarms). The simulation trajectory is
  bit-identical before and after the split, for both kinetic models.
- Coverage thresholds set to lines 91 / branches 82 / functions 93, the strictest
  values that hold on both supported Node versions.
- Test count 245 → 307; branch coverage 83.79% → 85.23% on Node 24, 82.97% on Node 20
  (V8 counts branches more conservatively there).

### Fixed

- Today's operating cost in incremental snapshot patches used the lifetime
  total, so the KPI grew linearly with simulated days.
- Trend and replay x-axes printed `55h10` / `0h 0h 0h` instead of a clock.

## [0.1.0] — 2026-10-21

Initial public version: topology-driven A²/O simulation, ASM1 kinetics, Takács
ten-layer clarifier, AI operator with guardrails, flowsheet editor, replay, and
a bilingual README.
