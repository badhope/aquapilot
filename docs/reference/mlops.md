# ML 实验室与 MLOps 参考对照

| 参考项目 | 许可证 | 关注能力 | AquaPilot 落地 |
|---|---|---|---|
| MLflow | Apache-2.0 | 实验追踪、模型注册、模型卡、lineage | 现有 `ml.rs` 训练/注册；`mlops.rs` ModelCard/Markdown；alias/lineage 待接入 |
| DVC | Apache-2.0 | 数据集哈希与版本化 | 现有数据集内容哈希；lineage 字段待接入 |
| Optuna | MIT | 随机/TPE 超参搜索、剪枝 | 待 Wave B 接入 `ml.rs` |
| scikit-learn | BSD-3-Clause | K 折/分层/时间序列 CV、指标 | `mlops.rs` 纯 Rust 实现 K 折、分层 K 折、时间序列 expanding folds 与均值/标准差/95% CI |
| Evidently | Apache-2.0 | 特征/预测漂移（PSI/KS/均值漂移） | `mlops.rs` decile PSI、两样本 KS、均值漂移与 drifted 判定 |
| MLRun | Apache-2.0 | 特征流水线、模型卡、运行元数据 | ModelCard 结构；自动预处理待 Wave B 接入 |

结论：只参考公开算法与元数据组织方式，不引入 Python 运行时、不复制源码；目前 `mlops.rs` 提供可测试的核心算法，API/UI 接线与超参搜索仍是待做项，不计为 Batch 4 完成。
