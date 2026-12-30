# wwtmodels / Benchmark-Simulation-Models 对照笔记（Batch 1）

- 参考：`wwtmodels/Benchmark-Simulation-Models` commit `4695b14c`（2020-11-13），目录 `../aquapilot-refs/BSM`。
- 仓库本体只有 `README.md` 与 logo，实际模型以 GitHub Release 压缩包发布（BSM1/BSM2，R2019b 与旧版）；仓库无独立 LICENSE 文件，发布包内含 `BSM2_agreement_LU.pdf` 学术使用协议。**发布包不入公开仓、不复制源码**，仅用于公开公式核对。
- 本版下载了官方 `BSM2_R2019b.zip` 到临时目录只读核对 `perf_plant_bsm2.m`、`perf_risk_bsm2.m`、`Influent_data/*`、`risk_calculation/*.fis`。

## 对照结论

| 官方 BSM2 能力 | AquaPilot 对应 | 状态 |
|---|---|---|
| EQI/IQI 权重与公式、出水限值（COD 100/TN 18/NH4 4/TSS 30/BOD5 10） | `bsm2_eval::advanced_quantities`、`influent_quality_index`、`effluent_quality_index`、`effluent_limit_violations` | ✅ 已对齐（v0.2.41，oracle 对 bsm2-python） |
| OCI 公式与能耗权重 `PF_*` / `ME_AD` | `bsm2_eval::operational_cost_index`、`Bsm2PerformanceWeights` | ✅ 已对齐 |
| 55 周（245–609 d）动态评价：流量加权平均、违规次数/时长/百分比、95 分位 | `bsm2_stats::{percentile_linear,flow_weighted_average_stream,violation_stats,evaluate_bsm2_series}`（v0.2.43）；BSM2 报告新增 `dynamic.*` 行，基于 60 d 闭环恒定进水每 6 h 采样自检 | ✅ 统计能力已落地；609 d 官方动态进水回放仍未导入（明确标注） |
| Risk estimation package（LEQUIA 专家规则 + fuzzy FIS：N 缺乏膨胀、低 DO 膨胀、低 F/M 膨胀、浮渣/起泥等） | `fuzzy.rs` 通用 Mamdani 引擎 + `bsm2_risk.rs` 六类风险 FIS + `bsm2_risk_fis.rs` 规则数据（Rust 重建，不复制 .fis 文件）；60 d 闭环 series 输出 `risk.*` 摘要（平均值/严重占比/最长严重段） | ✅ v0.2.44 已落地；609 d 动态序列与 UI 曲线仍列后续 |
| 609 天动态进水（`dyninfluent_bsm2` / `dynsludge_bsm2` 20 MB） | 不入仓；官方 55 周动态进水回放仍列后续（B1-E3/B1-W1） | ◐ |
| 恒定进水/初沉/二沉/浓缩/脱水/ADM1 官方参考值 | 已有 `fixtures/reference/bsm2-python/` 及 `bsm2_units` 门控 | ✅ |

## 本版结论

- wwtmodels/BSM 的公开公式与 bsm2-python 的 `PlantPerformance` 一致，进一步确认 v0.2.41 的评价模块正确。
- 官方 `perf_risk_bsm2.m` 暴露出“动态 55 周统计 + 95 分位 + 风险专家规则”是可继续补齐的方向；本轮先完成 WaterTAP TEA 落地，风险/动态模块不虚报完成。


## v0.2.44 追加：通用 Mamdani fuzzy 引擎与 LEQUIA 风险模块

- `fuzzy.rs`：tri/trap 隶属度、min AND、min implication、max aggregation、centroid defuzzification（2001 点网格）；`exponential_smooth` 按官方 `smoothing_data.m` 的 `alpha = 1 - dt/T`（3 d 膨胀/浮渣，0.0833 d 起泥）。
- `bsm2_risk_fis.rs`：由公开 `Deficiency / LowDOBulking / FtoMBulking_1 / FtoMBulking_2 / Foaming1863_1 / Foaming1863_2 / Rising` 规则重建的 Rust 数据表；官方 `.fis` 文件不入公开仓。
- `bsm2_risk.rs`：从 `Snapshot` 和原始进水提取 `BOD5/N`、`F/M_COD`、`F/M_BOD5`、`SRT`、`SS/XS`、反应器 1 SS、反应器 5 SS/XBH/DO/SNO/温度；计算六类风险曲线、bulking/foaming/overall=max；官方阈值 `>0.8` severe、`>0.0001` any。
- 边界：`rising_ratio` 用末池 XBH 代替二沉池底部 XBH（公开 snapshot 不含底部 XBH 组分）；风险摘要来自 60 d 恒定进水闭环 series，不是 609 d 官方动态进水。
