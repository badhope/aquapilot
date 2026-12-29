# AquaPilot 开源对标笔记索引

总计划见 [`../OPEN-SOURCE-BENCHMARK-PLAN.md`](../OPEN-SOURCE-BENCHMARK-PLAN.md)。

参考仓不进入本仓库：只读浅克隆放在仓库外 `../aquapilot-refs/<repo>`。本目录只放原创分析、映射表、差距清单和验收记录，不复制上游代码。

| 参考项目 | 仓库 / commit | LICENSE | 批次 | 状态 | 笔记 |
|---|---|---|---|---|---|
| QSDsan | `github.com/QSD-Group/QSDsan` · `fbf33d4` | NCSA（宽松） | Batch 1 工艺/基准 | ✅ 本轮完成（v0.2.39） | [`qsdsan.md`](qsdsan.md) |
| EXPOsan | `github.com/QSD-Group/EXPOsan` · `df66d18` | NCSA（已核对） | Batch 1 工艺/基准 | ◐ BSM1 约定已对照；BSM2 装配排队 | 待建 |
| WaterTAP | 待克隆 | 待核对 | Batch 1 | 排队 | 待建 |
| wwtmodels/BSM | 待克隆 | 待核对 | Batch 1 | 排队 | 待建 |
| BSM2-Python | 待定位/克隆 | 待核对 | Batch 1 | 排队 | 待建 |
| diffsol / SUNDIALS / procr | 待克隆/评估 | 待核对 | Batch 2 数值 | 排队 | 待建 |
| do-mpc / acados / IDAES / pyPESTO | 待克隆 | 待核对 | Batch 3 控制/估计 | 排队 | 待建 |
| MLflow / DVC / Optuna / Evidently / MLRun | 待克隆 | 待核对 | Batch 4 ML | 排队 | 待建 |
| Dagster / Prefect / Kestra 等 | 待按需克隆 | 待核对 | Batch 5 DAG | 排队 | 待建 |
| FUXA / BaSyx / Ditto / DWSIM | 待克隆 | 待核对（DWSIM GPL-3 只看设计） | Batch 6 工业/孪生 | 排队 | 待建 |

## 命名映射约定

每条映射写成：`参考项目术语/字段/函数` → `AquaPilot 术语/文件::函数`，并注明单位、默认值、边界条件差异。新增映射先写进对应 `<project>.md`，再改代码。

## 非采纳原则

- 不引入 Python/Java 运行时到 AquaPilot 主链路；参考项目只做 oracle、离线验证或设计参考。
- 不复制 GPL/AGPL/商业版代码；只吸收公式、接口约定与交互设计，并按 AquaPilot 架构重写。
- 不因为“参考项目有”就堆功能；只有能落到真实模型、真实数据或真实用户流程的能力才进入实现队列。