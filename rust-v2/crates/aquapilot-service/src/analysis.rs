//! Result analytics for the service layer.
//!
//! The model crates own physics; this module owns the *decision* view: effluent
//! limits, alarms, a transparent scorecard, daily/weekly averages and data-quality
//! evidence. It never mutates the model result, and every number here is derived
//! from the stored samples or the stored mass-balance object.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::data::csv_text;
use crate::runner::Sample;
use crate::store::ExperimentRecord;

const EFFLUENT_LIMITS: &[(&str, &str, f64)] = &[
    ("cod", "COD", 50.0),
    ("bod", "BOD5", 10.0),
    ("ss", "SS", 10.0),
    ("nh4_n", "NH4-N", 5.0),
    ("tn", "TN", 15.0),
    ("tp", "TP", 0.5),
];

pub const BOD5_METHOD: &str =
    "model-derived carbonaceous BOD5 proxy (BSM definition: 0.25*(S_S+X_S+(1-f_P)*(X_BH+X_BA)); ASM2d adapted, nitrification inhibited); not a laboratory measurement";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LimitCheck {
    pub metric: String,
    pub label: String,
    pub value: Option<f64>,
    pub limit: f64,
    pub unit: String,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Alarm {
    pub code: String,
    pub severity: String,
    pub scope: String,
    pub message: String,
    pub metric: Option<String>,
    pub value: Option<f64>,
    pub limit: Option<f64>,
    /// Concrete observations behind the alarm, not a restatement of the code.
    #[serde(default)]
    pub evidence: Vec<String>,
    /// Plausible causes grounded in the model boundary; never presented as certainty.
    #[serde(default)]
    pub possible_causes: Vec<String>,
    /// Cheap checks or operating moves that can falsify each cause.
    #[serde(default)]
    pub recommended_actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scorecard {
    pub grade: String,
    pub score: f64,
    pub passed: usize,
    pub total: usize,
    pub limits: Vec<LimitCheck>,
    pub mass_balance_closed: Option<bool>,
    pub max_balance_residual_pct: Option<f64>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PeriodSummary {
    pub index: usize,
    pub period: String,
    pub start_minute: f64,
    pub end_minute: f64,
    pub sample_count: usize,
    pub cod_mean: f64,
    pub bod_mean: Option<f64>,
    pub ss_mean: f64,
    pub nh4_n_mean: f64,
    pub tn_mean: f64,
    pub tp_mean: f64,
    pub po4_p_mean: Option<f64>,
    pub do_min: f64,
    pub do_mean: f64,
    pub flow_mean: f64,
    pub energy_kw_mean: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DataQuality {
    pub sample_count: usize,
    pub finite_sample_count: usize,
    pub duplicate_minutes: usize,
    pub missing_optional_fields: Vec<String>,
    /// True when every sample carries a finite BOD5 value; false means the
    /// field is explicitly absent for this model, never zero-filled.
    pub bod5_explicit: bool,
    /// Formula/basis when present; `null` when BOD5 is absent.
    pub bod5_method: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReactorInventory {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub volume_m3: f64,
    pub cod_kg: f64,
    pub nitrogen_kg: f64,
    pub phosphorus_kg: f64,
    pub mlss_kg: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Inventory {
    pub time_min: f64,
    pub total_cod_kg: f64,
    pub total_nitrogen_kg: f64,
    pub total_phosphorus_kg: f64,
    pub total_mlss_kg: Option<f64>,
    pub reactors: Vec<ReactorInventory>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExperimentAnalysis {
    pub applicability: String,
    pub scorecard: Scorecard,
    pub alarms: Vec<Alarm>,
    pub data_quality: DataQuality,
    pub daily: Vec<PeriodSummary>,
    pub weekly: Vec<PeriodSummary>,
    pub inventory: Option<Inventory>,
    pub method: String,
}

/// Analyse one stored experiment. Returns `None` when the stored result or
/// samples cannot be decoded or contain no samples; callers must surface that
/// as an unavailable analysis instead of fabricating a passing score.
pub fn analyze(record: &ExperimentRecord) -> Option<ExperimentAnalysis> {
    let result: Value = record
        .result_json
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())?;
    if !result.is_object() {
        return None;
    }
    let samples: Vec<Sample> = record
        .samples_json
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())?;
    if samples.is_empty() {
        return None;
    }
    Some(analyze_parts(&record.model, &result, &samples))
}

pub fn analyze_parts(model: &str, result: &Value, samples: &[Sample]) -> ExperimentAnalysis {
    let process_model = matches!(model, "adm1" | "sludge-line");
    let final_sample = samples.last();
    let mut alarms = Vec::new();
    let mut limits = Vec::new();

    let check_metrics: &[(&str, &str, f64)] = match model {
        "asm2d" | "asm2d-parallel" | "asm2d-adm1-loop" => &[
            ("cod", "COD", 50.0),
            ("bod", "BOD5", 10.0),
            ("ss", "SS", 10.0),
            ("nh4_n", "NH4-N", 5.0),
            ("tn", "TN", 15.0),
            ("tp", "TP", 0.5),
            ("po4_p", "PO4-P", 0.5),
        ],
        // ASM1 does not model phosphorus. Scoring TP=0 would be a fake pass.
        "asm1" => &[
            ("cod", "COD", 50.0),
            ("bod", "BOD5", 10.0),
            ("ss", "SS", 10.0),
            ("nh4_n", "NH4-N", 5.0),
            ("tn", "TN", 15.0),
        ],
        _ => EFFLUENT_LIMITS,
    };

    if !process_model {
        for (metric, label, limit) in check_metrics {
            let value = final_sample.and_then(|sample| metric_value(sample, metric));
            let passed = value.is_some_and(|value| value <= *limit);
            if let Some(value) = value {
                if !passed {
                    let minute = final_sample.map_or(0.0, |sample| sample.minute);
                    let (possible_causes, recommended_actions) = effluent_advice(metric, model);
                    alarms.push(Alarm {
                        code: format!("EFFLUENT_{}_HIGH", metric.to_ascii_uppercase()),
                        severity: "high".to_owned(),
                        scope: "effluent".to_owned(),
                        message: format!("{label} {value:.3} exceeds {limit:.1} mg/L"),
                        metric: Some((*metric).to_owned()),
                        value: Some(value),
                        limit: Some(*limit),
                        evidence: vec![format!(
                            "末次采样 minute={minute:.0}：{label}={value:.4} mg/L；限值 {limit:.1} mg/L。"
                        )],
                        possible_causes,
                        recommended_actions,
                    });
                }
            }
            limits.push(LimitCheck {
                metric: (*metric).to_owned(),
                label: (*label).to_owned(),
                value,
                limit: *limit,
                unit: "mg/L".to_owned(),
                passed,
            });
        }
    }

    let do_samples: Vec<&Sample> = samples
        .iter()
        .filter(|sample| sample.minute > 60.0 && sample.do_mg_l.is_finite())
        .collect();
    if let Some((minute, min_do)) = do_samples
        .iter()
        .map(|sample| (sample.minute, sample.do_mg_l))
        .min_by(|left, right| left.1.total_cmp(&right.1))
    {
        if min_do < 1.0 {
            alarms.push(Alarm {
                code: "LOW_DO".to_owned(),
                severity: if min_do < 0.5 { "high" } else { "medium" }.to_owned(),
                scope: "series".to_owned(),
                message: format!("minimum dissolved oxygen {min_do:.2} mg/L is below 1.0 mg/L"),
                metric: Some("do_mg_l".to_owned()),
                value: Some(min_do),
                limit: Some(1.0),
                evidence: vec![format!(
                    "第 {minute:.0} 分钟 DO={min_do:.2} mg/L；下限 1.0 mg/L；只统计 60 min 后的样本。"
                )],
                possible_causes: vec![
                    "曝气 KLa 或风机能力不足".to_owned(),
                    "进水/回流流量超过当前供氧能力".to_owned(),
                    "DO 设定点过低或控制响应滞后".to_owned(),
                    "高负荷或高温抬高了耗氧速率".to_owned(),
                ],
                recommended_actions: vec![
                    "提高好氧池 KLa 或 DO 设定点，先做 1 d 短实验观察最低 DO".to_owned(),
                    "核对进水流量、回流比与曝气设备状态，排除执行机构饱和".to_owned(),
                    "若拓扑中没有好氧池，确认缺氧/厌氧单元是否被误设".to_owned(),
                ],
            });
        }
    }

    let balance = balance_view(result);
    if let Some(balance) = &balance {
        if let Some(closed) = balance.closed {
            if !closed {
                let max_residual = balance.max_residual_pct;
                let residual_text = max_residual
                    .map(|value| format!("{value:.2}%"))
                    .unwrap_or_else(|| "未提供".to_owned());
                alarms.push(Alarm {
                    code: "MASS_BALANCE_OPEN".to_owned(),
                    severity: "medium".to_owned(),
                    scope: "plant".to_owned(),
                    message: format!(
                        "plant COD/N/P mass balance is not closed (max residual {residual_text})"
                    ),
                    metric: Some("mass_balance".to_owned()),
                    value: max_residual,
                    limit: Some(5.0),
                    evidence: vec![format!(
                        "全厂 COD/N/P 账本报告 closed=false；最大绝对残差 {residual_text}；闭合阈值 5.00%。"
                    )],
                    possible_causes: vec![
                        "拓扑边界不完整：缺少二沉池、污泥线或弃流路径".to_owned(),
                        "未建模的化学沉淀、吸附或过滤路径被当成消失".to_owned(),
                        "自由拓扑存在未连接的支路，或有流量未进入账本".to_owned(),
                        "积分步长或采样间隔较粗，残差尚未收敛".to_owned(),
                    ],
                    recommended_actions: vec![
                        "先核对拓扑是否覆盖所有进出水与污泥流，再判断是否需要调参".to_owned(),
                        "查看 whole_balance 中 COD/N/P 哪一本账残差最大".to_owned(),
                        "把时间步长减半复跑同一工况，观察残差是否下降".to_owned(),
                        "若残差来自已知未建模边界，应在报告中标注，不能强行改成闭合".to_owned(),
                    ],
                });
            }
        }
    }

    let quality = data_quality(samples);
    if samples.is_empty() {
        alarms.push(Alarm {
            code: "NO_SAMPLES".to_owned(),
            severity: "medium".to_owned(),
            scope: "data".to_owned(),
            message: "succeeded experiment contains no samples".to_owned(),
            metric: None,
            value: None,
            limit: None,
            evidence: vec!["实验状态为 succeeded，但结果中的 samples 数组为空。".to_owned()],
            possible_causes: vec![
                "采样间隔大于模拟时长，队列中没有任何采样点".to_owned(),
                "worker 写回结果时丢失了采样数组".to_owned(),
                "取消/恢复边界导致结果只保留了终态".to_owned(),
            ],
            recommended_actions: vec![
                "检查实验的 sample_interval_min 与 duration_min 配置".to_owned(),
                "用 1 d、60 min 采样间隔重跑最小实验，确认采样链路".to_owned(),
                "若结果确实只有终态，应把评分降级为不可解释而不是补 0".to_owned(),
            ],
        });
    } else if samples.len() < 2 {
        alarms.push(Alarm {
            code: "SPARSE_SAMPLES".to_owned(),
            severity: "low".to_owned(),
            scope: "data".to_owned(),
            message: "only one sample is available; daily/weekly summaries are not meaningful"
                .to_owned(),
            metric: Some("sample_count".to_owned()),
            value: Some(samples.len() as f64),
            limit: Some(2.0),
            evidence: vec![format!(
                "只有 {} 个采样点，无法形成日/周均值序列。",
                samples.len()
            )],
            possible_causes: vec![
                "采样间隔大于或等于模拟时长".to_owned(),
                "模拟提前终止，只写回了最后一个采样点".to_owned(),
            ],
            recommended_actions: vec![
                "把 sampling_interval_min 调小到模拟时长的 1/24 以下".to_owned(),
                "重跑并确认 samples 至少包含起点与终点两个点".to_owned(),
            ],
        });
    }
    if quality.finite_sample_count < quality.sample_count {
        alarms.push(Alarm {
            code: "NONFINITE_SAMPLE".to_owned(),
            severity: "high".to_owned(),
            scope: "data".to_owned(),
            message: format!(
                "{} of {} samples contain non-finite values",
                quality.sample_count - quality.finite_sample_count,
                quality.sample_count
            ),
            metric: Some("finite_sample_count".to_owned()),
            value: Some(quality.finite_sample_count as f64),
            limit: Some(quality.sample_count as f64),
            evidence: vec![format!(
                "{} / {} 个采样点包含 NaN 或 Inf；这些点不参与评分。",
                quality.sample_count - quality.finite_sample_count,
                quality.sample_count
            )],
            possible_causes: vec![
                "数值积分发散：步长过大、池容过小或 KLa 过高".to_owned(),
                "拓扑存在零流量/负流量连接，导致除零".to_owned(),
                "初始浓度或进水参数超出模型适用范围".to_owned(),
            ],
            recommended_actions: vec![
                "先用 /topologies/validate 编译拓扑，排除结构错误".to_owned(),
                "把步长减半、检查最小池容和连接流量后重跑".to_owned(),
                "检查进水 COD/NH4/SS 是否出现负值或极端值".to_owned(),
            ],
        });
    }

    let passed = limits.iter().filter(|limit| limit.passed).count();
    let total = limits.len();
    let score = if total == 0 {
        0.0
    } else {
        (passed as f64 / total as f64 * 100.0 * 10.0).round() / 10.0
    };
    let grade = if process_model {
        "N/A".to_owned()
    } else if total > 0 && passed == total {
        "A".to_owned()
    } else if total > 0 && passed as f64 / total as f64 >= 0.8 {
        "B".to_owned()
    } else if total > 0 && passed as f64 / total as f64 >= 0.6 {
        "C".to_owned()
    } else {
        "D".to_owned()
    };
    let scorecard = Scorecard {
        grade,
        score,
        passed,
        total,
        limits,
        mass_balance_closed: balance.as_ref().and_then(|balance| balance.closed),
        max_balance_residual_pct: balance
            .as_ref()
            .and_then(|balance| balance.max_residual_pct),
        note: if process_model {
            "Process-only model: no effluent compliance score; data quality and process alarms still apply."
                .to_owned()
        } else {
            "Effluent score = passed limits / checked limits. Missing indicators stay visible, are not treated as passed, and reduce the score; inspect data_quality before using the grade."
                .to_owned()
        },
    };

    ExperimentAnalysis {
        applicability: if process_model {
            "process_only".to_owned()
        } else {
            "effluent_compliance".to_owned()
        },
        scorecard,
        alarms,
        data_quality: quality,
        daily: aggregate(samples, 1440.0, "day"),
        weekly: aggregate(samples, 10080.0, "week"),
        inventory: inventory(result),
        method: "derived from stored samples and mass_balance; no hidden recomputation".to_owned(),
    }
}

fn inventory(result: &Value) -> Option<Inventory> {
    let (reactors, time_min) =
        if let Some(reactors) = result.get("reactors").and_then(Value::as_array) {
            (
                reactors.clone(),
                result
                    .get("time_min")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
            )
        } else if let Some(asm2d) = result.get("asm2d") {
            (
                asm2d.get("reactors").and_then(Value::as_array)?.clone(),
                asm2d.get("time_min").and_then(Value::as_f64).unwrap_or(0.0),
            )
        } else {
            let trains = result.get("trains").and_then(Value::as_array)?;
            let mut combined = Vec::new();
            for (index, train) in trains.iter().enumerate() {
                if let Some(reactors) = train.get("reactors").and_then(Value::as_array) {
                    for reactor in reactors {
                        let mut reactor = reactor.clone();
                        let id = reactor
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("reactor");
                        reactor["id"] = json!(format!("t{}-{id}", index + 1));
                        combined.push(reactor);
                    }
                }
            }
            (
                combined,
                result
                    .get("time_min")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
            )
        };
    if reactors.is_empty() {
        return None;
    }
    let mut items = Vec::with_capacity(reactors.len());
    let mut total_cod = 0.0;
    let mut total_n = 0.0;
    let mut total_p = 0.0;
    let mut total_mlss = 0.0;
    let mut has_mlss = true;
    for reactor in reactors {
        let volume = reactor.get("volume_m3").and_then(Value::as_f64)?;
        let cod = reactor.get("cod").and_then(Value::as_f64).unwrap_or(0.0);
        let nitrogen = reactor
            .get("tn")
            .and_then(Value::as_f64)
            .or_else(|| {
                let nh = reactor.get("nh4_n").and_then(Value::as_f64)?;
                let no = reactor.get("no3_n").and_then(Value::as_f64)?;
                Some(nh + no)
            })
            .unwrap_or(0.0);
        let phosphorus = reactor.get("tp").and_then(Value::as_f64).unwrap_or(0.0);
        let mlss = reactor
            .get("mlss")
            .or_else(|| reactor.get("ss"))
            .and_then(Value::as_f64);
        let cod_kg = cod * volume / 1000.0;
        let nitrogen_kg = nitrogen * volume / 1000.0;
        let phosphorus_kg = phosphorus * volume / 1000.0;
        total_cod += cod_kg;
        total_n += nitrogen_kg;
        total_p += phosphorus_kg;
        if let Some(mlss) = mlss {
            total_mlss += mlss * volume / 1000.0;
        } else {
            has_mlss = false;
        }
        items.push(ReactorInventory {
            id: reactor
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("reactor")
                .to_owned(),
            name: reactor
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("reactor")
                .to_owned(),
            kind: reactor
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("reactor")
                .to_owned(),
            volume_m3: volume,
            cod_kg,
            nitrogen_kg,
            phosphorus_kg,
            mlss_kg: mlss.map(|mlss| mlss * volume / 1000.0),
        });
    }
    Some(Inventory {
        time_min,
        total_cod_kg: total_cod,
        total_nitrogen_kg: total_n,
        total_phosphorus_kg: total_p,
        total_mlss_kg: has_mlss.then_some(total_mlss),
        reactors: items,
        note: "Reactor inventory is C*V/1000 for each reported reactor; it excludes clarifier/tertiary solids and is not a plant-wide inventory proof.".to_owned(),
    })
}

fn effluent_advice(metric: &str, model: &str) -> (Vec<String>, Vec<String>) {
    if model == "asm1" && matches!(metric, "tp" | "po4_p") {
        return (
            vec!["ASM1 不建模磷；该指标不应出现在 ASM1 评分中。".to_owned()],
            vec!["确认模型选择与评分指标一致，不要用 ASM2d 限值套 ASM1。".to_owned()],
        );
    }
    match metric {
        "bod" => (
            vec![
                "可生化有机物负荷高：进水 BOD 超过当前好氧池处理能力".to_owned(),
                "好氧池 HRT 不足、KLa/DO 偏低，异养菌降解不充分".to_owned(),
                "自由拓扑缺少二沉池，生物量随出水流失".to_owned(),
            ],
            vec![
                "核对进水 BOD 与流量，先做 1 d 短实验确认是否随负荷下降".to_owned(),
                "检查好氧池池容、曝气 KLa 与 DO 设定".to_owned(),
                "确认拓扑里有二沉池或等效固液分离单元".to_owned(),
            ],
        ),
        "cod" => (
            vec![
                "进水 COD 负荷或流量超过当前池容/曝气能力".to_owned(),
                "好氧池 HRT 过短、KLa 不足或 DO 长期偏低".to_owned(),
                "自由拓扑没有二沉池，生物量随出水流失".to_owned(),
            ],
            vec![
                "核对进水 COD 与流量，先做 1 d 短实验确认是否随负荷下降".to_owned(),
                "检查好氧池池容、KLa、DO 设定与回流比".to_owned(),
                "确认拓扑里有二沉池或等效固液分离单元".to_owned(),
            ],
        ),
        "ss" => (
            vec![
                "自由拓扑缺少二沉池或过滤单元，悬浮固体直接穿透".to_owned(),
                "污泥回流不足或排泥过量，生物量无法维持".to_owned(),
                "进水 SS 过高或池体混合过强".to_owned(),
            ],
            vec![
                "先确认拓扑中二沉池/过滤单元是否存在并连接".to_owned(),
                "检查 RAS 回流比、污泥浓度与排泥设置".to_owned(),
                "若模型边界没有沉淀单元，应在报告中说明，不能把 SS 解释成处理失败".to_owned(),
            ],
        ),
        "nh4_n" => (
            vec![
                "硝化细菌不足：SRT 太短或好氧池容不够".to_owned(),
                "DO 偏低或 KLa 不足，硝化速率受限".to_owned(),
                "进水 NH4-N 冲击或温度过低".to_owned(),
            ],
            vec![
                "检查好氧池 DO、KLa 与水力停留时间".to_owned(),
                "确认污泥龄/排泥量没有把硝化菌洗出".to_owned(),
                "用冬季 12°C 工况复跑，区分温度抑制与负荷冲击".to_owned(),
            ],
        ),
        "tn" => (
            vec![
                "缺氧段不足或内回流比过低，反硝化不充分".to_owned(),
                "进水碳源不足，反硝化没有电子供体".to_owned(),
                "好氧段过度曝气把内回流 DO 带高".to_owned(),
            ],
            vec![
                "检查缺氧池池容、内回流比与进水分配".to_owned(),
                "核对进水 COD/TN 比，必要时评估外加碳源".to_owned(),
                "降低内回流夹带的 DO，观察 TN 是否下降".to_owned(),
            ],
        ),
        "tp" | "po4_p" => (
            vec![
                "生物除磷不足：厌氧段缺失、VFA 不足或 SRT 不匹配".to_owned(),
                "化学除磷剂量不足或 PAC 投加点不合理".to_owned(),
                "二沉池/污泥回流异常导致磷释放或穿透".to_owned(),
            ],
            vec![
                "先确认厌氧段与回流路径存在，且没有把 DO/NO3 带入厌氧区".to_owned(),
                "核对 PAC 剂量与投加点，做 0/20/40 mg/L 小矩阵".to_owned(),
                "检查剩余污泥排放是否正常，避免磷在系统内循环".to_owned(),
            ],
        ),
        _ => (
            vec!["该指标超出当前模型边界或工况设计范围。".to_owned()],
            vec!["先确认模型能力与指标口径，再调整工艺参数。".to_owned()],
        ),
    }
}

struct BalanceView {
    closed: Option<bool>,
    max_residual_pct: Option<f64>,
}

fn balance_view(result: &Value) -> Option<BalanceView> {
    let balance = result
        .get("whole_balance")
        .or_else(|| result.get("mass_balance"))
        .or_else(|| {
            result
                .get("asm2d")
                .and_then(|plant| plant.get("mass_balance"))
        })?;
    let mut closed = None;
    let mut residual_max: Option<f64> = None;
    for key in ["cod", "nitrogen", "phosphorus"] {
        let Some(ledger) = balance.get(key) else {
            continue;
        };
        if let Some(value) = ledger.get("closed").and_then(Value::as_bool) {
            closed = Some(closed.unwrap_or(true) && value);
        }
        let residual = ledger
            .get("residual_fraction")
            .and_then(Value::as_f64)
            .or_else(|| ledger.get("residual").and_then(Value::as_f64));
        if let Some(residual) = residual {
            let pct = residual.abs() * 100.0;
            residual_max = Some(residual_max.map_or(pct, |current| current.max(pct)));
        }
    }
    Some(BalanceView {
        closed,
        max_residual_pct: residual_max,
    })
}

fn metric_value(sample: &Sample, metric: &str) -> Option<f64> {
    match metric {
        "cod" => finite_non_negative(sample.cod),
        "bod" => sample.bod.and_then(finite_non_negative),
        "ss" => finite_non_negative(sample.ss),
        "nh4_n" => finite_non_negative(sample.nh4_n),
        "tn" => finite_non_negative(sample.tn),
        "tp" => finite_non_negative(sample.tp),
        "po4_p" => sample.po4_p.and_then(finite_non_negative),
        "do_mg_l" => finite_non_negative(sample.do_mg_l),
        _ => None,
    }
}

fn finite_non_negative(value: f64) -> Option<f64> {
    if value.is_finite() && value >= 0.0 {
        Some(value)
    } else {
        None
    }
}

fn data_quality(samples: &[Sample]) -> DataQuality {
    let mut duplicate_minutes = 0usize;
    let mut seen = std::collections::BTreeSet::new();
    for sample in samples {
        if !seen.insert((sample.minute * 1_000.0).round() as i64) {
            duplicate_minutes += 1;
        }
    }
    let finite_sample_count = samples
        .iter()
        .filter(|sample| {
            sample.cod.is_finite()
                && sample.ss.is_finite()
                && sample.nh4_n.is_finite()
                && sample.tn.is_finite()
                && sample.tp.is_finite()
                && sample.do_mg_l.is_finite()
                && sample.flow_m3_h.is_finite()
        })
        .count();
    let mut missing = Vec::new();
    let bod5_explicit = samples.iter().all(|sample| {
        sample
            .bod
            .is_some_and(|value| value.is_finite() && value >= 0.0)
    });
    if samples.iter().all(|sample| sample.bod.is_none()) {
        missing.push("bod".to_owned());
    }
    if samples.iter().all(|sample| sample.ph.is_none()) {
        missing.push("ph".to_owned());
    }
    if samples.iter().all(|sample| sample.mlss.is_none()) {
        missing.push("mlss".to_owned());
    }
    if samples.iter().all(|sample| sample.po4_p.is_none()) {
        missing.push("po4_p".to_owned());
    }
    DataQuality {
        sample_count: samples.len(),
        finite_sample_count,
        duplicate_minutes,
        missing_optional_fields: missing,
        bod5_explicit,
        bod5_method: bod5_explicit.then(|| BOD5_METHOD.to_owned()),
        note: "Missing optional fields are not treated as zero; duplicate minute keys are counted on read. BOD5 is a model-derived CBOD5 proxy when present and explicitly absent otherwise.".to_owned(),
    }
}

fn aggregate(samples: &[Sample], period_min: f64, prefix: &str) -> Vec<PeriodSummary> {
    if samples.is_empty() || !period_min.is_finite() || period_min <= 0.0 {
        return Vec::new();
    }
    let mut buckets: std::collections::BTreeMap<i64, Vec<&Sample>> =
        std::collections::BTreeMap::new();
    for sample in samples {
        // A sample exactly on a period boundary belongs to the period that
        // just ended, not to a new one-sample partial bucket.
        let index = if sample.minute > 0.0 && (sample.minute % period_min).abs() < 1.0e-9 {
            ((sample.minute - 1.0e-9) / period_min).floor() as i64
        } else {
            (sample.minute / period_min).floor() as i64
        };
        buckets.entry(index).or_default().push(sample);
    }
    buckets
        .into_iter()
        .map(|(index, rows)| {
            let mean = |value: fn(&Sample) -> f64| {
                // NaN/Inf samples are counted by data_quality; they must not
                // poison a period mean for every other finite sample.
                let values: Vec<f64> = rows
                    .iter()
                    .map(|sample| value(sample))
                    .filter(|v| v.is_finite())
                    .collect();
                if values.is_empty() {
                    f64::NAN
                } else {
                    values.iter().sum::<f64>() / values.len() as f64
                }
            };
            let mean_opt = |value: fn(&Sample) -> Option<f64>| {
                let values: Vec<f64> = rows
                    .iter()
                    .filter_map(|sample| value(sample))
                    .filter(|v| v.is_finite())
                    .collect();
                if values.is_empty() {
                    None
                } else {
                    Some(values.iter().sum::<f64>() / values.len() as f64)
                }
            };
            PeriodSummary {
                index: (index + 1) as usize,
                period: format!("{prefix}-{}", index + 1),
                start_minute: index as f64 * period_min,
                end_minute: (index + 1) as f64 * period_min,
                sample_count: rows.len(),
                cod_mean: mean(|sample| sample.cod),
                bod_mean: mean_opt(|sample| sample.bod),
                ss_mean: mean(|sample| sample.ss),
                nh4_n_mean: mean(|sample| sample.nh4_n),
                tn_mean: mean(|sample| sample.tn),
                tp_mean: mean(|sample| sample.tp),
                po4_p_mean: mean_opt(|sample| sample.po4_p),
                do_min: rows
                    .iter()
                    .map(|sample| sample.do_mg_l)
                    .filter(|value| value.is_finite())
                    .reduce(f64::min)
                    .unwrap_or(f64::NAN),
                do_mean: mean(|sample| sample.do_mg_l),
                flow_mean: mean(|sample| sample.flow_m3_h),
                energy_kw_mean: mean_opt(|sample| sample.energy_kw),
            }
        })
        .collect()
}

pub fn daily_csv(analysis: &ExperimentAnalysis) -> String {
    period_csv(&analysis.daily)
}

pub fn weekly_csv(analysis: &ExperimentAnalysis) -> String {
    period_csv(&analysis.weekly)
}

fn period_number(value: f64) -> String {
    if value.is_finite() {
        value.to_string()
    } else {
        String::new()
    }
}

fn period_csv(periods: &[PeriodSummary]) -> String {
    let header = [
        "period",
        "start_minute",
        "end_minute",
        "samples",
        "cod_mean",
        "bod_mean",
        "ss_mean",
        "nh4_n_mean",
        "tn_mean",
        "tp_mean",
        "po4_p_mean",
        "do_min",
        "do_mean",
        "flow_mean",
        "energy_kw_mean",
    ];
    csv_text(
        &header,
        periods.iter().map(|period| {
            vec![
                period.period.clone(),
                period.start_minute.to_string(),
                period.end_minute.to_string(),
                period.sample_count.to_string(),
                period_number(period.cod_mean),
                period.bod_mean.map_or_else(String::new, period_number),
                period_number(period.ss_mean),
                period_number(period.nh4_n_mean),
                period_number(period.tn_mean),
                period_number(period.tp_mean),
                period.po4_p_mean.map_or_else(String::new, period_number),
                period_number(period.do_min),
                period_number(period.do_mean),
                period_number(period.flow_mean),
                period
                    .energy_kw_mean
                    .map_or_else(String::new, period_number),
            ]
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(minute: f64) -> Sample {
        Sample {
            minute,
            flow_m3_h: 1000.0,
            cod: 32.0,
            bod: Some(6.0),
            ss: 1.0,
            nh4_n: 0.7,
            tn: 9.2,
            tp: 0.15,
            po4_p: Some(0.05),
            ph: None,
            temperature_c: Some(20.0),
            do_mg_l: 2.0,
            mlss: None,
            srt_d: None,
            energy_kw: None,
            score: None,
            blanket_depth_m: None,
        }
    }

    fn record(result_json: Option<&str>, samples_json: Option<&str>) -> ExperimentRecord {
        ExperimentRecord {
            id: "exp".to_owned(),
            name: "analysis".to_owned(),
            status: "succeeded".to_owned(),
            model: "asm2d".to_owned(),
            progress: 1.0,
            cancel_requested: false,
            created_at: 0,
            updated_at: 0,
            request_json: "{}".to_owned(),
            error: None,
            result_json: result_json.map(str::to_owned),
            samples_json: samples_json.map(str::to_owned),
            idempotency_key_hash: None,
            request_hash: None,
        }
    }

    #[test]
    fn analyze_fails_closed_for_missing_or_non_object_result_or_samples() {
        let one_sample = serde_json::to_string(&[sample(60.0)]).expect("sample json");
        assert!(analyze(&record(None, Some(&one_sample))).is_none());
        assert!(analyze(&record(Some("null"), Some(&one_sample))).is_none());
        assert!(analyze(&record(Some("[]"), Some(&one_sample))).is_none());
        assert!(analyze(&record(Some("{}"), None)).is_none());
        assert!(analyze(&record(Some("{}"), Some("[]"))).is_none());
        assert!(analyze(&record(Some("{}"), Some("not json"))).is_none());
        assert!(analyze(&record(Some("{}"), Some(&one_sample))).is_some());
    }

    #[test]
    fn scorecard_marks_short_term_open_balance_without_hiding_it() {
        let result = serde_json::json!({
            "whole_balance": {
                "cod": {"residual": 0.021, "closed": true},
                "nitrogen": {"residual": 0.30, "closed": false},
                "phosphorus": {"residual": 0.46, "closed": false}
            }
        });
        let analysis = analyze_parts("asm2d", &result, &[sample(60.0), sample(120.0)]);
        assert_eq!(analysis.scorecard.grade, "A");
        assert_eq!(analysis.scorecard.max_balance_residual_pct, Some(46.0));
        assert!(analysis
            .alarms
            .iter()
            .any(|alarm| alarm.code == "MASS_BALANCE_OPEN"));
        assert!(!analysis
            .alarms
            .iter()
            .any(|alarm| alarm.code == "SPARSE_SAMPLES"));
    }

    #[test]
    fn failed_limit_creates_alarm_and_lowers_grade() {
        let mut high = sample(60.0);
        high.cod = 80.0;
        let analysis = analyze_parts("asm2d", &serde_json::Value::Null, &[sample(0.0), high]);
        assert_eq!(analysis.scorecard.grade, "B");
        let alarm = analysis
            .alarms
            .iter()
            .find(|alarm| alarm.code == "EFFLUENT_COD_HIGH")
            .expect("COD alarm");
        assert!(!alarm.evidence.is_empty());
        assert!(!alarm.possible_causes.is_empty());
        assert!(!alarm.recommended_actions.is_empty());
        assert!(alarm.evidence[0].contains("80.0000"));
        assert_eq!(analysis.data_quality.sample_count, 2);
    }

    #[test]
    fn mass_balance_alarm_explains_residual_and_actions() {
        let result = serde_json::json!({
            "whole_balance": {
                "cod": {"residual_fraction": 0.031, "closed": true},
                "nitrogen": {"residual_fraction": 0.112, "closed": false},
                "phosphorus": {"residual_fraction": 0.0655, "closed": false}
            }
        });
        let analysis = analyze_parts("asm2d", &result, &[sample(60.0), sample(120.0)]);
        let alarm = analysis
            .alarms
            .iter()
            .find(|alarm| alarm.code == "MASS_BALANCE_OPEN")
            .expect("balance alarm");
        assert!((alarm.value.unwrap_or_default() - 11.2).abs() < 1.0e-9);
        assert!(alarm.evidence[0].contains("11.20%"));
        assert!(alarm
            .recommended_actions
            .iter()
            .any(|action| action.contains("拓扑")));
    }

    #[test]
    fn daily_and_weekly_buckets_are_deterministic() {
        let analysis = analyze_parts(
            "asm2d",
            &serde_json::Value::Null,
            &[sample(60.0), sample(1500.0), sample(2000.0)],
        );
        assert_eq!(analysis.daily.len(), 2);
        assert_eq!(analysis.weekly.len(), 1);
        assert_eq!(analysis.daily[0].period, "day-1");
        assert!(daily_csv(&analysis).contains("day-1"));
        assert!(weekly_csv(&analysis).contains("week-1"));
    }

    #[test]
    fn period_means_ignore_non_finite_samples() {
        let mut bad = sample(60.0);
        bad.cod = f64::NAN;
        bad.ss = f64::INFINITY;
        let analysis = analyze_parts("asm2d", &serde_json::Value::Null, &[bad, sample(90.0)]);
        assert!(analysis.daily[0].cod_mean.is_finite());
        assert!(analysis.daily[0].ss_mean.is_finite());
        assert!((analysis.daily[0].cod_mean - 32.0).abs() < 1.0e-9);
        assert!((analysis.daily[0].ss_mean - 1.0).abs() < 1.0e-9);
        let csv = daily_csv(&analysis);
        assert!(!csv.contains("NaN"));
        assert!(!csv.contains("inf"));

        let mut only_bad = sample(60.0);
        only_bad.cod = f64::NAN;
        let analysis = analyze_parts("asm2d", &serde_json::Value::Null, &[only_bad]);
        assert!(!analysis.daily[0].cod_mean.is_finite());
        let csv = daily_csv(&analysis);
        assert!(!csv.contains("NaN"));
    }

    #[test]
    fn inventory_is_derived_from_reactor_state_and_volume() {
        let result = serde_json::json!({
            "time_min": 43200.0,
            "reactors": [
                {"id":"anaerobic","name":"厌氧池","kind":"anaerobic","volume_m3":3000.0,"cod":5000.0,"tn":200.0,"tp":50.0,"mlss":3000.0},
                {"id":"aerobic-1","name":"好氧池 1","kind":"aerobic","volume_m3":5750.0,"cod":2000.0,"nh4_n":2.0,"no3_n":8.0,"tp":10.0,"mlss":2500.0}
            ]
        });
        let analysis = analyze_parts("asm2d", &result, &[sample(60.0)]);
        let inventory = analysis.inventory.expect("inventory");
        assert_eq!(inventory.reactors.len(), 2);
        assert!((inventory.total_cod_kg - 26_500.0).abs() < 1.0e-9);
        assert!((inventory.total_nitrogen_kg - 657.5).abs() < 1.0e-9);
        assert!((inventory.total_phosphorus_kg - 207.5).abs() < 1.0e-9);
        assert!(inventory.note.contains("excludes clarifier"));
    }

    #[test]
    fn negative_concentration_is_not_a_pass() {
        let mut negative = sample(60.0);
        negative.cod = -1.0;
        let analysis = analyze_parts("asm2d", &serde_json::Value::Null, &[negative]);
        assert!(!analysis.scorecard.limits[0].passed);
        assert!(analysis.scorecard.limits[0].value.is_none());
    }

    #[test]
    fn asm1_does_not_score_unmodelled_phosphorus() {
        let analysis = analyze_parts("asm1", &serde_json::Value::Null, &[sample(60.0)]);
        assert_eq!(analysis.scorecard.total, 5);
        assert!(analysis
            .scorecard
            .limits
            .iter()
            .any(|limit| limit.metric == "bod"));
        assert!(!analysis
            .scorecard
            .limits
            .iter()
            .any(|limit| limit.metric == "tp"));
    }

    #[test]
    fn process_models_are_not_given_an_effluent_grade() {
        let analysis = analyze_parts("adm1", &serde_json::Value::Null, &[sample(1440.0)]);
        assert_eq!(analysis.applicability, "process_only");
        assert_eq!(analysis.scorecard.grade, "N/A");
    }
}

#[cfg(test)]
mod bod_advice_tests {
    use super::*;

    #[test]
    fn bod_alarm_gets_bod_specific_advice_not_phosphorus_advice() {
        let (causes, actions) = effluent_advice("bod", "asm1");
        assert!(causes.iter().any(|item| item.contains("BOD")));
        assert!(causes.iter().all(|item| !item.contains("磷")));
        assert!(actions.iter().all(|item| !item.contains("磷")));
        let (causes, actions) = effluent_advice("bod", "asm2d");
        assert!(causes.iter().any(|item| item.contains("BOD")));
        assert!(actions.iter().any(|item| item.contains("BOD")));
        let (causes, _) = effluent_advice("tp", "asm1");
        assert!(causes.iter().any(|item| item.contains("不建模磷")));
    }
}
