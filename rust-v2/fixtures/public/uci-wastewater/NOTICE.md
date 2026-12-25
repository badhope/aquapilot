# UCI Water Treatment Plant 真实公开数据集（CC BY 4.0）

本目录保存 UCI Machine Learning Repository 的 **Water Treatment Plant** 数据集原始文件与两份规范化派生 CSV，用于 AquaPilot 真实公开数据导入、数据体检与标定管线验收。它不是 AquaPilot 生成的数据，也不冒充某座具体水厂 2026 年的运行记录。

## 来源与许可

- 数据集：Water Treatment Plant（UCI Machine Learning Repository, ID 106）
- 页面：https://archive.ics.uci.edu/dataset/106/water+
- DOI：https://doi.org/10.24432/C5FS4C
- 作者/贡献者：Manel Poch（Unitat d'Enginyeria Quimica, Universitat Autonoma de Barcelona）；捐赠者 Javier Bejar、Ulises Cortes（UPC）
- 原始数据下载：https://archive.ics.uci.edu/ml/machine-learning-databases/water-treatment/water-treatment.data
- 属性说明下载：https://archive.ics.uci.edu/ml/machine-learning-databases/water-treatment/water-treatment.names
- 许可：Creative Commons Attribution 4.0 International（CC BY 4.0）https://creativecommons.org/licenses/by/4.0/legalcode
- 检索/下载日期：2026-12-25（Asia/Shanghai）
- 原始描述：西班牙巴塞罗那某城市污水处理厂 1990–1991 年的 527 条日均传感器记录（38 个数值属性 + 日期字段），目标为识别工艺运行状态/故障；原数据含 `?` 缺失值与明显异常/故障工况，**不是** BSM1/BSM2 模拟输出，也不是实验室复核数据。

引用（APA）：

> Poch, M. (1993). Water Treatment Plant [Dataset]. UCI Machine Learning Repository. https://doi.org/10.24432/C5FS4C

## 文件

| 文件 | 说明 | 大小 | SHA-256 |
| --- | --- | ---: | --- |
| `water-treatment.data` | UCI 原始逗号分隔数据，未修改 | 92,549 B | `af2e632b370646ea9763b11aed54b30423f0c3b8a7fb1b7d23e1c922098a7a8a` |
| `water-treatment.names` | UCI 原始属性说明，未修改 | 12,262 B | `bb932169a9680170fbba91b805e6fd5afd538af805cb29bbfdb3b1c308e962bb` |
| `uci-wastewater-daily.csv` | 527 行规范化派生表（全量，LF） | 17,185 B | `eec28c9c8eb51a7d978b289758aef5eb5f4f6c49e47979732d4dd45b972c2ea8` |
| `uci-wastewater-30d.csv` | 原始第 254–283 条（0-based 行 253–282）的 30 天连续样本；5 列均无 `?`，供 30 天标定窗口验收（LF） | 1,014 B | `b4dafa313987547603f2d997b2776e5a819d43b93e582068bcd798c32b13ac76` |

## 派生规则（可复现）

原始列位置：日期列 `D-d/m/yy` 在 index 0；属性按 `.names` 的 1-based 编号对应 CSV 第 1..38 列（即 Python 0-based index 1..38）。

- `time_d`：按**原始行序**给第 i 行赋 `i` 天（全量 0..526；30 天切片 0..29，并重置为 0..29）。原始数据的日期字符串并非严格单调（例如 30 天切片首尾为 `D-6/11/90` 与 `D-9/10/90`），因此不把原日期强行当时间轴；`source_date` 原样保留供追溯。
- `flow_m3_d` ← 属性 1 `Q-E`（进厂流量，原始单位 m³/d）。
- `cod` ← 属性 25 `DQO-S`（出水化学需氧量，mg/L）。
- `bod` ← 属性 24 `DBO-S`（出水生化需氧量，mg/L；不是 BSM 代理值）。
- `ss` ← 属性 26 `SS-S`（出水悬浮固体，mg/L）。
- `ph` ← 属性 23 `PH-S`（出水 pH）。
- 原始 `?` 一律写为空字段；不插值、不补零。原始 38 个属性完整保留在 `water-treatment.data`，派生表只取上述 5 个水质/水力列 + 行号 + 原始日期字符串。
- 30 天切片选取的是行序中连续 30 行、`Q-E`/`PH-S`/`DBO-S`/`DQO-S`/`SS-S` 全部有值的窗口（原始行 253–282，1990 年记录），未做任何平滑或清洗。

## 30 天切片描述统计（派生单位）

| 列 | 最小值 | 最大值 | 均值 |
| --- | ---: | ---: | ---: |
| `flow_m3_d` | 25687 | 54578 | 40012.33 |
| `cod`（出水） | 23 | 158 | 83.87 |
| `bod`（出水） | 7 | 33 | 15.40 |
| `ss`（出水） | 9 | 32 | 18.53 |
| `ph`（出水） | 7.5 | 8.0 | 7.78 |

## 使用边界

- 该数据集是 1990–1991 年一座城市污水厂的历史日均值，只有 BOD/COD/SS/pH/流量等属性，**没有 NH4-N/TN/TP/DO/MLSS/温度**，也没有反应池容积/回流比/曝气量等工艺配置。
- AquaPilot 的 BSM1 标定器用它做的是“真实数据接入 → QC → 漂移触发 → 候选参数/可辨识性报告”的管线验收；BSM1 内置进水与这座厂的真实进水/工艺不相同，结果不能当成该厂校准结论，`simulation_only=true` 与非生产标志始终有效。
- 原始数据存在缺失、异常与故障时段（例如原始 pH/出水指标记录中可见异常值）；这正是数据体检与故障识别需要保留的真实特征，不人为清理。