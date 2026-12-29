//! Real-data CSV import, schema checks, unit normalization and QC.
//!
//! The importer accepts field CSV exports (time + conventional water metrics)
//! and produces a reproducible quality report. Missing values stay missing;
//! nothing is imputed or zero-filled. The normalized CSV is persisted with the
//! dataset so calibration can replay the exact same rows.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const PARSER_VERSION: &str = "aquapilot-dq-1";

/// Public real-world case: UCI Water Treatment Plant (Poch 1993, CC BY 4.0,
/// DOI 10.24432/C5FS4C). 30 consecutive daily rows (source rows 253-282) with
/// complete flow/BOD/COD/SS/pH, used to exercise real-data import + QC and the
/// 30-day calibration window. Not BSM output and not a current plant record.
pub const PUBLIC_CASE_UCI_30D_CSV: &str =
    include_str!("../../../fixtures/public/uci-wastewater/uci-wastewater-30d.csv");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CsvImportRequest {
    pub name: String,
    pub csv: String,
    #[serde(default)]
    pub units: HashMap<String, String>,
    #[serde(default)]
    pub source_note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DatasetSchema {
    pub header: Vec<String>,
    pub columns: Vec<ColumnMapping>,
    pub ignored_columns: Vec<String>,
    pub canonical_units: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ColumnMapping {
    pub source: String,
    pub canonical: String,
    pub unit: String,
    pub factor_to_canonical: f64,
}

#[derive(Debug, Clone, Default)]
pub struct SampleRow {
    pub minute: f64,
    pub flow_m3_h: Option<f64>,
    pub cod: Option<f64>,
    pub bod5: Option<f64>,
    pub ss: Option<f64>,
    pub nh4_n: Option<f64>,
    pub tn: Option<f64>,
    pub tp: Option<f64>,
    pub po4_p: Option<f64>,
    pub do_mg_l: Option<f64>,
    pub temperature_c: Option<f64>,
    pub ph: Option<f64>,
    pub mlss: Option<f64>,
}

impl SampleRow {
    pub fn metric(&self, metric: &str) -> Option<f64> {
        match metric {
            "flow" => self.flow_m3_h,
            "cod" => self.cod,
            "bod" => self.bod5,
            "ss" => self.ss,
            "nh4_n" => self.nh4_n,
            "tn" => self.tn,
            "tp" => self.tp,
            "po4_p" => self.po4_p,
            "do" => self.do_mg_l,
            "temperature" => self.temperature_c,
            "ph" => self.ph,
            "mlss" => self.mlss,
            _ => None,
        }
    }
}

const CANONICAL_UNITS: &[(&str, &str)] = &[
    ("time", "minute"),
    ("flow", "m3/h"),
    ("cod", "mg/L"),
    ("bod", "mg/L"),
    ("ss", "mg/L"),
    ("nh4_n", "mg/L"),
    ("tn", "mg/L"),
    ("tp", "mg/L"),
    ("po4_p", "mg/L"),
    ("do", "mg/L"),
    ("temperature", "degC"),
    ("ph", "pH"),
    ("mlss", "mg/L"),
];

const PHYSICAL_RANGES: &[(&str, f64, f64)] = &[
    ("flow", 0.0, 100_000.0),
    ("cod", 0.0, 5_000.0),
    ("bod", 0.0, 2_000.0),
    ("ss", 0.0, 20_000.0),
    ("nh4_n", 0.0, 1_000.0),
    ("tn", 0.0, 1_000.0),
    ("tp", 0.0, 200.0),
    ("po4_p", 0.0, 200.0),
    ("do", 0.0, 20.0),
    ("temperature", -5.0, 45.0),
    ("ph", 0.0, 14.0),
    ("mlss", 0.0, 20_000.0),
];

/// Map a raw header to `(canonical, unit, factor)`.
fn resolve_header(raw: &str) -> Option<(&'static str, &'static str, f64)> {
    let key = raw
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '-', '/'], "_");
    let key = key.trim_matches('_').to_owned();
    let mapping: &[(&str, &str, &str, f64)] = &[
        ("time", "time", "minute", 1.0),
        ("time_min", "time", "minute", 1.0),
        ("minute", "time", "minute", 1.0),
        ("min", "time", "minute", 1.0),
        ("t_min", "time", "minute", 1.0),
        ("time_h", "time", "hour", 60.0),
        ("time_d", "time", "day", 1440.0),
        ("flow", "flow", "m3/h", 1.0),
        ("q", "flow", "m3/h", 1.0),
        ("flow_m3_h", "flow", "m3/h", 1.0),
        ("flow_m3_d", "flow", "m3/d", 1.0 / 24.0),
        ("flow_l_s", "flow", "L/s", 3.6),
        ("cod", "cod", "mg/L", 1.0),
        ("cod_mg_l", "cod", "mg/L", 1.0),
        ("cod_g_m3", "cod", "g/m3", 1.0),
        ("cod_g_l", "cod", "g/L", 1000.0),
        ("cod_ug_l", "cod", "ug/L", 0.001),
        ("bod", "bod", "mg/L", 1.0),
        ("bod5", "bod", "mg/L", 1.0),
        ("bod5_mg_l", "bod", "mg/L", 1.0),
        ("bod_mg_l", "bod", "mg/L", 1.0),
        ("bod5_g_m3", "bod", "g/m3", 1.0),
        ("bod_g_l", "bod", "g/L", 1000.0),
        ("bod5_ug_l", "bod", "ug/L", 0.001),
        ("ss", "ss", "mg/L", 1.0),
        ("tss", "ss", "mg/L", 1.0),
        ("ss_mg_l", "ss", "mg/L", 1.0),
        ("tss_mg_l", "ss", "mg/L", 1.0),
        ("ss_g_m3", "ss", "g/m3", 1.0),
        ("ss_g_l", "ss", "g/L", 1000.0),
        ("nh4_n", "nh4_n", "mg/L", 1.0),
        ("nh4n", "nh4_n", "mg/L", 1.0),
        ("nh4", "nh4_n", "mg/L", 1.0),
        ("nh4_n_mg_l", "nh4_n", "mg/L", 1.0),
        ("nh4_mg_l", "nh4_n", "mg/L", 1.0),
        ("nh4_n_g_m3", "nh4_n", "g/m3", 1.0),
        ("tn", "tn", "mg/L", 1.0),
        ("tn_mg_l", "tn", "mg/L", 1.0),
        ("tn_g_m3", "tn", "g/m3", 1.0),
        ("tp", "tp", "mg/L", 1.0),
        ("tp_mg_l", "tp", "mg/L", 1.0),
        ("tp_g_m3", "tp", "g/m3", 1.0),
        ("po4_p", "po4_p", "mg/L", 1.0),
        ("po4p", "po4_p", "mg/L", 1.0),
        ("po4", "po4_p", "mg/L", 1.0),
        ("po4_p_mg_l", "po4_p", "mg/L", 1.0),
        ("do", "do", "mg/L", 1.0),
        ("do_mg_l", "do", "mg/L", 1.0),
        ("do_g_m3", "do", "g/m3", 1.0),
        ("temperature", "temperature", "degC", 1.0),
        ("temp", "temperature", "degC", 1.0),
        ("temp_c", "temperature", "degC", 1.0),
        ("temperature_c", "temperature", "degC", 1.0),
        ("ph", "ph", "pH", 1.0),
        ("mlss", "mlss", "mg/L", 1.0),
        ("mlss_mg_l", "mlss", "mg/L", 1.0),
        ("mlss_g_m3", "mlss", "g/m3", 1.0),
    ];
    mapping
        .iter()
        .find(|(alias, _, _, _)| *alias == key)
        .map(|(_, canonical, unit, factor)| (*canonical, *unit, *factor))
}

fn unit_factor(canonical: &str, unit: &str) -> Result<f64, String> {
    let normalized = unit.trim().to_ascii_lowercase().replace([' ', '_'], "");
    let factor = match canonical {
        "time" => match normalized.as_str() {
            "minute" | "min" => 1.0,
            "hour" | "h" => 60.0,
            "day" | "d" => 1440.0,
            _ => return Err(format!("unsupported time unit `{unit}` (use min/h/d)")),
        },
        "flow" => match normalized.as_str() {
            "m3/h" | "m3h-1" => 1.0,
            "m3/d" | "m3d-1" => 1.0 / 24.0,
            "l/s" | "ls-1" => 3.6,
            _ => return Err(format!("unsupported flow unit `{unit}` (use m3/h, m3/d, L/s)")),
        },
        "temperature" => match normalized.as_str() {
            "degc" | "c" | "°c" => 1.0,
            _ => return Err(format!("unsupported temperature unit `{unit}` (use degC)")),
        },
        "ph" => match normalized.as_str() {
            "ph" => 1.0,
            _ => return Err(format!("unsupported pH unit `{unit}`")),
        },
        _ => match normalized.as_str() {
            "mg/l" | "mgl-1" => 1.0,
            "g/m3" | "gm-3" | "gm3" => 1.0,
            "g/l" | "gl-1" => 1000.0,
            "ug/l" | "µg/l" | "ugl-1" => 0.001,
            _ => {
                return Err(format!(
                    "unsupported concentration unit `{unit}` for {canonical} (use mg/L, g/m3, g/L, ug/L)"
                ))
            }
        },
    };
    Ok(factor)
}

/// Render RFC 4180 CSV text with a stable LF terminator (used by all export
/// endpoints). Values are escaped by the `csv` crate instead of local string
/// concatenation.
pub(crate) fn csv_text(header: &[&str], rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(Vec::new());
    writer
        .write_record(header)
        .expect("writing CSV header to memory cannot fail");
    for row in rows {
        writer
            .write_record(row)
            .expect("writing CSV row to memory cannot fail");
    }
    let bytes = writer
        .into_inner()
        .expect("flushing in-memory CSV cannot fail");
    String::from_utf8(bytes).expect("CSV writer emits UTF-8")
}

/// Read a CSV payload into trimmed records using the `csv` crate. Comment
/// lines start with `#` in column 0 (per RFC-style comment handling in the
/// `csv` crate); blank/whitespace-only lines are skipped, and quoted fields
/// may contain embedded newlines without being split into separate rows.
fn csv_records(csv: &str) -> Result<Vec<csv::StringRecord>, csv::Error> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .comment(Some(b'#'))
        .from_reader(csv.as_bytes());
    let mut records = Vec::new();
    for record in reader.records() {
        let record = record?;
        // A blank or whitespace-only line is parsed as a single empty field.
        // Keep multi-column rows whose cells are all empty so schema/QC sees
        // the malformed data row instead of dropping it silently.
        if record.len() == 1 && record[0].is_empty() {
            continue;
        }
        records.push(record);
    }
    Ok(records)
}

#[derive(Debug, Clone)]
pub struct DatasetParse {
    pub schema: DatasetSchema,
    pub qc: Value,
    pub normalized_csv: String,
    pub row_count: usize,
}

struct IssueCollector {
    counts: BTreeMap<&'static str, usize>,
    examples: Vec<Value>,
}

impl IssueCollector {
    fn new() -> Self {
        Self {
            counts: BTreeMap::new(),
            examples: Vec::new(),
        }
    }

    fn add(
        &mut self,
        kind: &'static str,
        row: Option<usize>,
        column: &str,
        value: &str,
        message: &str,
    ) {
        *self.counts.entry(kind).or_insert(0) += 1;
        if self.examples.len() < 40 {
            self.examples.push(json!({
                "kind": kind,
                "row": row,
                "column": column,
                "value": value,
                "message": message,
            }));
        }
    }

    fn count(&self, kind: &str) -> usize {
        self.counts.get(kind).copied().unwrap_or(0)
    }
}

/// Parse and QC a CSV payload. Schema errors are returned as `Err`; dirty data
/// is reported in the quality report instead of silently discarded.
pub fn parse_dataset(
    csv: &str,
    unit_overrides: &HashMap<String, String>,
) -> Result<DatasetParse, String> {
    let csv = csv.trim_start_matches('\u{feff}');
    let records = csv_records(csv).map_err(|error| format!("invalid CSV: {error}"))?;
    let mut records = records.into_iter();
    let header_record = records
        .next()
        .ok_or_else(|| "CSV is empty: expected a header row and data rows".to_owned())?;
    let header: Vec<String> = header_record.iter().map(str::to_owned).collect();
    if header.len() < 2 {
        return Err(
            "CSV header must contain at least a time column and one water metric".to_owned(),
        );
    }

    let mut columns = Vec::new();
    let mut ignored_columns = Vec::new();
    let mut canonical_index: HashMap<String, usize> = HashMap::new();
    for (index, raw) in header.iter().enumerate() {
        let Some((canonical, default_unit, default_factor)) = resolve_header(raw) else {
            ignored_columns.push(raw.clone());
            continue;
        };
        if canonical_index.contains_key(canonical) {
            return Err(format!(
                "duplicate canonical column `{canonical}` in header (check aliases: {raw})"
            ));
        }
        let mut unit = default_unit.to_owned();
        let mut factor = default_factor;
        if let Some(override_unit) = unit_overrides
            .get(canonical)
            .or_else(|| unit_overrides.get(raw.as_str()))
        {
            unit = override_unit.clone();
            factor = unit_factor(canonical, override_unit)?;
        }
        canonical_index.insert(canonical.to_owned(), index);
        columns.push(ColumnMapping {
            source: raw.clone(),
            canonical: canonical.to_owned(),
            unit,
            factor_to_canonical: factor,
        });
    }
    if !canonical_index.contains_key("time") {
        return Err(
            "CSV header is missing a time column (time, time_min, minute, time_h or time_d)"
                .to_owned(),
        );
    }
    let metric_columns: Vec<&str> = columns
        .iter()
        .filter(|column| column.canonical != "time")
        .map(|column| column.canonical.as_str())
        .collect();
    if metric_columns.is_empty() {
        return Err(
            "CSV header has no recognized water metrics (cod, bod/bod5, ss, nh4_n, tn, tp, po4_p, do, flow, temperature, ph, mlss)"
                .to_owned(),
        );
    }
    if !metric_columns
        .iter()
        .any(|metric| matches!(*metric, "cod" | "bod" | "ss" | "nh4_n" | "tn"))
    {
        return Err(
            "CSV must include at least one core water metric (cod, bod/bod5, ss, nh4_n or tn)"
                .to_owned(),
        );
    }

    let mut issues = IssueCollector::new();
    let mut rows_total = 0usize;
    let mut rows_skipped = 0usize;
    let mut parsed_rows: Vec<(f64, BTreeMap<String, f64>)> = Vec::new();
    let mut metric_rows: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut missing_counts: BTreeMap<String, usize> = BTreeMap::new();
    for metric in &metric_columns {
        metric_rows.insert((*metric).to_owned(), Vec::new());
        missing_counts.insert((*metric).to_owned(), 0);
    }

    for (line_index, record) in records.enumerate() {
        let row_no = line_index + 2; // header is line 1 after blank/comment filtering
        rows_total += 1;
        let fields: Vec<String> = record.iter().map(str::to_owned).collect();
        if fields.len() != header.len() {
            issues.add(
                "schema",
                Some(row_no),
                "",
                &fields.len().to_string(),
                &format!(
                    "row has {} fields, header has {}",
                    fields.len(),
                    header.len()
                ),
            );
            rows_skipped += 1;
            continue;
        }
        let time_index = canonical_index["time"];
        let raw_time = fields[time_index].trim();
        let Ok(time_value) = raw_time.parse::<f64>() else {
            issues.add(
                "invalid_time",
                Some(row_no),
                "time",
                raw_time,
                "time is missing or not numeric",
            );
            rows_skipped += 1;
            continue;
        };
        if !time_value.is_finite() {
            issues.add(
                "invalid_time",
                Some(row_no),
                "time",
                raw_time,
                "time is not finite",
            );
            rows_skipped += 1;
            continue;
        }
        let factor_for = |canonical: &str| -> f64 {
            columns
                .iter()
                .find(|column| column.canonical == canonical)
                .map_or(1.0, |column| column.factor_to_canonical)
        };
        let minute = time_value * factor_for("time");
        let mut row = BTreeMap::new();
        let mut any_metric = false;
        for column in columns.iter().filter(|column| column.canonical != "time") {
            let index = canonical_index[&column.canonical];
            let raw = fields[index].trim();
            if raw.is_empty() || raw.eq_ignore_ascii_case("na") || raw.eq_ignore_ascii_case("n/a") {
                *missing_counts.entry(column.canonical.clone()).or_insert(0) += 1;
                continue;
            }
            let Ok(value) = raw.parse::<f64>() else {
                issues.add(
                    "non_numeric",
                    Some(row_no),
                    &column.source,
                    raw,
                    "value is not numeric; treated as missing",
                );
                *missing_counts.entry(column.canonical.clone()).or_insert(0) += 1;
                continue;
            };
            if !value.is_finite() {
                issues.add(
                    "non_finite",
                    Some(row_no),
                    &column.source,
                    raw,
                    "value is not finite; treated as missing",
                );
                *missing_counts.entry(column.canonical.clone()).or_insert(0) += 1;
                continue;
            }
            let normalized = value * column.factor_to_canonical;
            if let Some((_, min, max)) = PHYSICAL_RANGES
                .iter()
                .find(|(metric, _, _)| *metric == column.canonical)
            {
                if normalized < *min || normalized > *max {
                    issues.add(
                        "out_of_range",
                        Some(row_no),
                        &column.canonical,
                        &format!("{normalized:.6}"),
                        &format!(
                            "outside physical range [{min}, {max}] {}; treated as missing",
                            column.unit
                        ),
                    );
                    *missing_counts.entry(column.canonical.clone()).or_insert(0) += 1;
                    continue;
                }
            }
            row.insert(column.canonical.clone(), normalized);
            any_metric = true;
        }
        if !any_metric {
            issues.add(
                "empty_row",
                Some(row_no),
                "",
                "",
                "row has a valid time but no valid metric values; skipped",
            );
            rows_skipped += 1;
            continue;
        }
        parsed_rows.push((minute, row));
    }

    if rows_total == 0 {
        return Err("CSV has a header but no data rows".to_owned());
    }

    // Stable sort then de-duplicate minute keys; the later row wins.
    parsed_rows.sort_by(|left, right| {
        left.0
            .partial_cmp(&right.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut unique_rows: Vec<(f64, BTreeMap<String, f64>)> = Vec::new();
    for (minute, row) in parsed_rows {
        if let Some(last) = unique_rows.last_mut() {
            if (last.0 - minute).abs() < 1.0e-9 {
                issues.add(
                    "duplicate_time",
                    None,
                    "time",
                    &format!("{minute:.3}"),
                    "duplicate minute key; later row overwrote the earlier duplicate",
                );
                last.1 = row;
                continue;
            }
        }
        unique_rows.push((minute, row));
    }
    let rows_valid = unique_rows.len();

    // Sampling interval and gaps.
    let mut diffs: Vec<f64> = unique_rows
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .filter(|diff| *diff > 0.0)
        .collect();
    let median_step = if diffs.is_empty() {
        None
    } else {
        diffs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some(diffs[diffs.len() / 2])
    };
    if let Some(step) = median_step {
        for pair in unique_rows.windows(2) {
            let gap = pair[1].0 - pair[0].0;
            if gap > step * 2.5 + 1.0e-9 {
                issues.add(
                    "gap",
                    None,
                    "time",
                    &format!("{:.3}->{:.3}", pair[0].0, pair[1].0),
                    &format!("gap {gap:.3} min exceeds 2.5x median interval {step:.3} min"),
                );
            }
        }
    }

    // Per-metric statistics, spikes and stuck runs.
    for metric in &metric_columns {
        let mut values = Vec::new();
        let mut previous: Option<f64> = None;
        let mut last_constant: Option<f64> = None;
        let mut run_len = 0usize;
        let mut stuck_reported = false;
        let mut missing_run = 0usize;
        let mut no_update_reported = false;
        for (minute, row) in &unique_rows {
            let Some(value) = row.get(*metric).copied() else {
                missing_run += 1;
                last_constant = None;
                run_len = 0;
                if missing_run >= 3 && !no_update_reported {
                    issues.add(
                        "no_update",
                        None,
                        metric,
                        &format!("{minute:.3}"),
                        &format!(
                            "metric missing for {missing_run}+ consecutive rows (no-update/offline); left missing"
                        ),
                    );
                    no_update_reported = true;
                }
                continue;
            };
            missing_run = 0;
            no_update_reported = false;
            values.push(value);
            if let Some(prev) = previous {
                let threshold = 3.0 * prev.abs().max(1.0);
                if (value - prev).abs() > threshold {
                    issues.add(
                        "spike",
                        None,
                        metric,
                        &format!("{minute:.3}:{value:.4}"),
                        &format!(
                            "single-step jump from {prev:.4} to {value:.4} exceeds 3x previous magnitude; flagged, not altered"
                        ),
                    );
                }
            }
            previous = Some(value);
            if last_constant.is_some_and(|last| (last - value).abs() <= 1.0e-12) {
                run_len += 1;
            } else {
                last_constant = Some(value);
                run_len = 1;
                stuck_reported = false;
            }
            if run_len >= 5 && !stuck_reported {
                issues.add(
                    "stuck_value",
                    None,
                    metric,
                    &format!("{minute:.3}:{value:.4}"),
                    &format!("same value repeated {run_len}+ consecutive samples"),
                );
                stuck_reported = true;
            }
        }
        metric_rows.insert((*metric).to_owned(), values);
    }

    let mut metrics_json = serde_json::Map::new();
    for (metric, values) in &metric_rows {
        let count = values.len();
        let missing = missing_counts.get(metric).copied().unwrap_or(0);
        let mean = if count == 0 {
            None
        } else {
            Some(values.iter().sum::<f64>() / count as f64)
        };
        let min = values.iter().fold(None, |acc: Option<f64>, value| {
            Some(acc.map_or(*value, |current| current.min(*value)))
        });
        let max = values.iter().fold(None, |acc: Option<f64>, value| {
            Some(acc.map_or(*value, |current| current.max(*value)))
        });
        // QC statistics are computed on canonicalized values, so the unit
        // shown alongside them must be the canonical unit (e.g. flow is
        // m3/h even when the source column was flow_m3_d).
        let unit = CANONICAL_UNITS
            .iter()
            .find(|(name, _)| name == metric)
            .map_or("", |(_, canonical)| *canonical);
        metrics_json.insert(
            (*metric).to_owned(),
            json!({
                "unit": unit,
                "count": count,
                "missing": missing,
                "min": min,
                "max": max,
                "mean": mean,
            }),
        );
    }

    let total_cells = rows_total * metric_columns.len().max(1);
    let missing_total: usize = missing_counts.values().sum();
    let invalid_ratio = if rows_total == 0 {
        0.0
    } else {
        rows_skipped as f64 / rows_total as f64
    };
    let missing_ratio = missing_total as f64 / total_cells.max(1) as f64;
    let mut score = 100.0_f64;
    score -= (invalid_ratio * 40.0).min(40.0);
    score -= (missing_ratio * 20.0).min(20.0);
    score -= (issues.count("duplicate_time") as f64 * 2.0).min(10.0);
    score -= (issues.count("gap") as f64 * 2.0).min(10.0);
    score -= (issues.count("out_of_range") as f64 * 4.0).min(20.0);
    score -= (issues.count("non_numeric") as f64 * 4.0).min(20.0);
    score -= (issues.count("spike") as f64 * 1.0).min(10.0);
    score -= (issues.count("stuck_value") as f64 * 3.0).min(9.0);
    score -= (issues.count("no_update") as f64 * 2.0).min(10.0);
    let score = (score.clamp(0.0, 100.0) * 10.0).round() / 10.0;
    let usable = rows_valid >= 8 && score >= 50.0;

    let mut issue_list = Vec::new();
    for (kind, count) in &issues.counts {
        let severity = match *kind {
            "schema" | "invalid_time" | "empty_row" | "non_finite" => "error",
            "out_of_range" | "duplicate_time" | "gap" | "non_numeric" | "no_update" => "warning",
            _ => "info",
        };
        issue_list.push(json!({
            "kind": kind,
            "count": count,
            "severity": severity,
        }));
    }

    let schema = DatasetSchema {
        header: header.clone(),
        columns: columns.clone(),
        ignored_columns,
        canonical_units: CANONICAL_UNITS
            .iter()
            .map(|(name, unit)| ((*name).to_owned(), (*unit).to_owned()))
            .collect(),
    };

    let missing_by_metric: BTreeMap<String, usize> = missing_counts
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(metric, count)| (metric.clone(), *count))
        .collect();
    let qc = json!({
        "parser_version": PARSER_VERSION,
        "rows_total": rows_total,
        "rows_valid": rows_valid,
        "rows_skipped": rows_skipped,
        "unique_timestamps": rows_valid,
        "duplicate_timestamps": issues.count("duplicate_time"),
        "median_interval_min": median_step,
        "score": score,
        "usable": usable,
        "issues": issue_list,
        "issue_examples": issues.examples,
        "missing_by_metric": missing_by_metric,
        "metrics": Value::Object(metrics_json),
        "range_checks": PHYSICAL_RANGES.iter().map(|(metric, min, max)| json!({"metric": metric, "min": min, "max": max})).collect::<Vec<_>>(),
        "note": "QC flags dirty data but never imputes or zero-fills; rows with invalid time are skipped, duplicate minute keys keep the later row, out-of-range/non-numeric cells become missing. Units are normalized before statistics.",
    });

    // Normalized CSV in canonical column order; missing cells are empty.
    let ordered_metrics: Vec<&str> = CANONICAL_UNITS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| *name != "time" && metric_columns.contains(name))
        .collect();
    let mut header_fields = vec!["minute".to_owned()];
    header_fields.extend(ordered_metrics.iter().map(|metric| (*metric).to_owned()));
    let mut normalized_rows = Vec::with_capacity(unique_rows.len());
    for (minute, row) in &unique_rows {
        let mut fields = vec![minute.to_string()];
        for metric in &ordered_metrics {
            fields.push(row.get(*metric).map(f64::to_string).unwrap_or_default());
        }
        normalized_rows.push(fields);
    }
    let header_refs: Vec<&str> = header_fields.iter().map(String::as_str).collect();
    let normalized_csv = csv_text(&header_refs, normalized_rows);

    Ok(DatasetParse {
        schema,
        qc,
        normalized_csv,
        row_count: rows_valid,
    })
}

/// Parse the normalized CSV persisted with a dataset (canonical header names).
pub fn parse_normalized(csv: &str) -> Result<Vec<SampleRow>, String> {
    let records = csv_records(csv).map_err(|error| format!("invalid normalized CSV: {error}"))?;
    let mut records = records.into_iter();
    let header_record = records
        .next()
        .ok_or_else(|| "normalized CSV is empty".to_owned())?;
    let header: Vec<String> = header_record.iter().map(str::to_owned).collect();
    let mut samples = Vec::new();
    for record in records {
        if record.len() != header.len() {
            continue;
        }
        let mut row = SampleRow::default();
        let mut has_time = false;
        for (name, raw) in header.iter().zip(record.iter()) {
            let Ok(value) = raw.parse::<f64>() else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            match name.as_str() {
                "minute" => {
                    row.minute = value;
                    has_time = true;
                }
                "flow" | "flow_m3_h" => row.flow_m3_h = Some(value),
                "cod" => row.cod = Some(value),
                "bod" | "bod5" | "bod5_mg_l" => row.bod5 = Some(value),
                "ss" => row.ss = Some(value),
                "nh4_n" => row.nh4_n = Some(value),
                "tn" => row.tn = Some(value),
                "tp" => row.tp = Some(value),
                "po4_p" => row.po4_p = Some(value),
                "do" | "do_mg_l" => row.do_mg_l = Some(value),
                "temperature" | "temperature_c" => row.temperature_c = Some(value),
                "ph" => row.ph = Some(value),
                "mlss" => row.mlss = Some(value),
                _ => {}
            }
        }
        if has_time {
            samples.push(row);
        }
    }
    Ok(samples)
}

/// Real public UCI Water Treatment Plant 30-day slice (CC BY 4.0).
pub fn public_case_csv() -> &'static str {
    PUBLIC_CASE_UCI_30D_CSV
}

/// Sample CSV used by the UI/demo: clearly synthetic, with deliberately dirty
/// rows so the QC report is visible without pretending to be a real plant.
pub fn synthetic_sample_csv() -> &'static str {
    "time_min,flow_m3_h,cod_mg_l,bod5_mg_l,ss_mg_l,nh4_n_mg_l,tn_mg_l,tp_mg_l,do_mg_l,temperature_c\n\
     0,1000,420,180,210,32,44,4.1,1.8,18.0\n\
     60,1005,415,176,205,31.5,43.5,4.0,1.9,18.0\n\
     120,1010,425,182,212,32.2,44.3,4.2,1.7,18.1\n\
     180,1008,418,178,208,31.8,43.9,4.0,1.8,18.0\n\
     240,1003,410,174,200,31.0,43.0,3.9,2.0,18.0\n\
     300,1004,412,175,202,31.2,43.2,4.0,1.9,18.0\n\
     360,,414,176,204,31.1,43.1,4.0,1.8,18.0\n\
     360,1006,416,177,206,31.3,43.3,4.0,1.8,18.0\n\
     420,1012,9999,175,201,31.0,43.0,4.0,1.8,18.0\n\
     480,1002,411,173,199,30.9,42.8,3.9,1.9,18.0\n\
     540,1005,413,175,203,31.1,43.1,4.0,1.8,18.0\n\
     600,1006,414,175,204,31.2,43.2,4.0,1.8,18.0\n\
     1200,1004,412,174,201,31.0,43.0,4.0,1.9,18.0\n\
     1260,1007,415,176,205,31.3,43.3,4.0,1.8,18.0\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_normalizes_units_and_flags_dirty_rows() {
        let csv = "time_h,flow_m3_d,cod_g_l,bod5_mg_l,nh4_n_mg_l\n\
                   0,24000,0.420,180,32\n\
                   0.5,24000,0.415,176,31.5\n\
                   1.0,24000,0.425,182,32.2\n\
                   1.5,24000,0.999999,178,31.8\n\
                   1.5,24000,0.999999,178,31.8\n\
                   2.0,24000,0.410,174,31.0\n\
                   2.5,24000,0.412,175,31.2\n\
                   3.0,24000,0.414,176,31.1\n\
                   3.5,24000,0.416,177,31.3\n\
                   4.0,24000,0.411,173,30.9\n";
        let parsed = parse_dataset(csv, &HashMap::new()).expect("parse");
        assert_eq!(parsed.row_count, 9);
        let qc = &parsed.qc;
        assert_eq!(qc["rows_total"], 10);
        assert_eq!(qc["duplicate_timestamps"], 1);
        assert!(qc["metrics"]["cod"]["mean"].as_f64().unwrap() > 400.0);
        assert!(parsed
            .normalized_csv
            .starts_with("minute,flow,cod,bod,nh4_n"));
        let rows = parse_normalized(&parsed.normalized_csv).expect("normalized");
        assert_eq!(rows.len(), 9);
        assert_eq!(rows[1].minute, 30.0);
        assert!((rows[1].flow_m3_h.unwrap() - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn import_rejects_missing_time_and_bad_schema() {
        let error = parse_dataset("cod_mg_l,nh4_n_mg_l\n100,20\n", &HashMap::new())
            .expect_err("missing time must fail");
        assert!(error.contains("time"));
        let error = parse_dataset("time_min,cod_mg_l\n0,100,extra\n", &HashMap::new())
            .expect("dirty rows are QC, schema mismatch stays reportable");
        assert_eq!(error.qc["rows_skipped"], 1);
    }

    #[test]
    fn synthetic_sample_is_clearly_dirty_and_has_bod5() {
        let parsed = parse_dataset(synthetic_sample_csv(), &HashMap::new()).expect("sample");
        assert!(parsed.qc["duplicate_timestamps"].as_u64().unwrap() >= 1);
        assert!(parsed.qc["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|issue| issue["kind"] == "out_of_range"));
        assert!(parsed.qc["metrics"]["bod"]["mean"].as_f64().unwrap() > 0.0);
        assert!(parsed.normalized_csv.contains("bod"));
    }

    #[test]
    fn unit_override_is_applied() {
        let mut units = HashMap::new();
        units.insert("flow".to_owned(), "m3/d".to_owned());
        let parsed =
            parse_dataset("time_min,flow,cod\n0,24000,400\n1,24000,400\n", &units).expect("parse");
        let rows = parse_normalized(&parsed.normalized_csv).expect("normalized");
        assert!((rows[0].flow_m3_h.unwrap() - 1000.0).abs() < 1e-9);
        assert_eq!(parsed.qc["metrics"]["flow"]["unit"], "m3/h");
    }
    #[test]
    fn public_uci_case_is_real_30_day_complete_csv() {
        let parsed = parse_dataset(public_case_csv(), &HashMap::new()).expect("public uci case");
        let qc = &parsed.qc;
        assert_eq!(parsed.row_count, 30);
        assert_eq!(qc["rows_total"], 30);
        assert_eq!(qc["rows_valid"], 30);
        assert_eq!(qc["rows_skipped"], 0);
        assert_eq!(qc["duplicate_timestamps"], 0);
        assert_eq!(qc["usable"], true);
        assert!(qc["issues"].as_array().expect("issues").is_empty(), "{qc}");
        let mean = |metric: &str| qc["metrics"][metric]["mean"].as_f64().unwrap();
        assert!((mean("cod") - 83.8667).abs() < 0.01);
        assert!((mean("bod") - 15.4).abs() < 0.01);
        assert!((mean("ss") - 18.5333).abs() < 0.01);
        assert!((mean("flow") - 40012.3333 / 24.0).abs() < 0.01);
        assert_eq!(qc["metrics"]["ph"]["min"].as_f64().unwrap(), 7.5);
        assert_eq!(qc["metrics"]["flow"]["unit"], "m3/h");
        // Time grid is 1 day apart and maps time_d to minutes.
        let rows = parse_normalized(&parsed.normalized_csv).expect("normalized");
        assert_eq!(rows.len(), 30);
        assert!((rows[1].minute - rows[0].minute - 1440.0).abs() < 1e-9);
        assert!(rows[0].bod5.unwrap() > 0.0);
    }

    #[test]
    fn consecutive_missing_values_are_flagged_as_no_update_without_imputation() {
        let csv = "time_min,cod_mg_l,nh4_n_mg_l\n\
                   0,400,30\n\
                   15,401,31\n\
                   30,399,\n\
                   45,402,\n\
                   60,398,\n\
                   75,403,\n\
                   90,400,29\n";
        let parsed = parse_dataset(csv, &HashMap::new()).expect("parse");
        let issues = parsed.qc["issues"].as_array().expect("issues");
        assert!(issues
            .iter()
            .any(|issue| issue["kind"] == "no_update" && issue["count"] == 1));
        let rows = parse_normalized(&parsed.normalized_csv).expect("normalized");
        assert_eq!(rows.len(), 7);
        assert!(rows[2].nh4_n.is_none());
        assert!(rows[3].nh4_n.is_none());
        assert!(rows[4].nh4_n.is_none());
        // Missing cells stay empty in the normalized CSV, never zero-filled.
        assert!(parsed.normalized_csv.contains("30,399,\n"));
    }
    #[test]
    fn csv_crate_handles_quoted_fields_crlf_and_escaped_quotes() {
        let csv = "\u{feff}time_min,\"cod_mg_l\",note\r\n0,\"410\",\"clean \"\"sample\"\"\"\r\n1,415,\"second, sample\"\r\n2,420,ok\r\n";
        let parsed = parse_dataset(csv, &HashMap::new()).expect("quoted CSV");
        assert_eq!(parsed.row_count, 3);
        assert_eq!(parsed.qc["rows_skipped"], 0);
        assert_eq!(parsed.schema.ignored_columns, vec!["note"]);
        let back = parse_normalized(&parsed.normalized_csv).expect("normalized CSV");
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].cod, Some(410.0));
        assert_eq!(back[2].cod, Some(420.0));
    }
    #[test]
    fn csv_crate_keeps_embedded_newlines_in_quoted_fields() {
        let csv = "time_min,cod_mg_l,note\n0,400,\"line one\nline two\"\n# full-line comment\n\n1,401,\"ok, with comma\"\n";
        let records = csv_records(csv).expect("records");
        assert_eq!(records.len(), 3, "{records:?}");
        assert_eq!(&records[1][2], "line one\nline two");
        let parsed = parse_dataset(csv, &HashMap::new()).expect("quoted multiline CSV");
        assert_eq!(parsed.row_count, 2);
        assert_eq!(parsed.qc["rows_skipped"], 0);
        let rows = parse_normalized(&parsed.normalized_csv).expect("normalized");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].cod, Some(400.0));
        assert_eq!(rows[1].cod, Some(401.0));
    }
    #[test]
    fn csv_text_quotes_commas_and_quotes_per_rfc4180() {
        let text = csv_text(&["a", "b"], [vec!["x,y".to_owned(), "q\"z".to_owned()]]);
        assert_eq!(text, "a,b\n\"x,y\",\"q\"\"z\"\n");
    }
}
