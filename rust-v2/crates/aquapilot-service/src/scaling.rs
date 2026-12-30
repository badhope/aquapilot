//! Jacobian / Fisher-information scaling diagnostics inspired by WaterTAP's
//! `scale_system` / `CustomScalerBase` workflow: row + column equilibration
//! (max-abs scaling) and singular-value condition numbers before/after scaling.
//! Deterministic and dependency-light (nalgebra SVD, already in service).

use nalgebra::DMatrix;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ScalingDiagnostic {
    pub rows: usize,
    pub columns: usize,
    pub raw_condition_number: f64,
    pub scaled_condition_number: f64,
    pub improvement_factor: Option<f64>,
    pub rank: usize,
    pub row_scales: Vec<f64>,
    pub column_scales: Vec<f64>,
}

fn condition_and_rank(matrix: &DMatrix<f64>) -> (f64, usize) {
    if matrix.nrows() == 0 || matrix.ncols() == 0 {
        return (f64::INFINITY, 0);
    }
    let svd = matrix.clone().svd(false, false);
    let singular: Vec<f64> = svd.singular_values.iter().copied().collect();
    let max = singular.first().copied().unwrap_or(0.0).max(0.0);
    let min = singular.last().copied().unwrap_or(0.0).max(0.0);
    let rank = singular
        .iter()
        .filter(|&&value| value > (max * 1.0e-10).max(1.0e-12))
        .count();
    let cond = if min > 1.0e-12 && max > 0.0 {
        max / min
    } else {
        f64::INFINITY
    };
    (cond, rank)
}

/// Diagnose a matrix (typically a residual Jacobian or Fisher information
/// matrix) with max-abs row scaling followed by max-abs column scaling.
/// Returns raw/scaled condition numbers, rank and the applied scales.
pub fn diagnose_matrix_scaling(matrix: &[Vec<f64>]) -> Result<ScalingDiagnostic, String> {
    let rows = matrix.len();
    if rows == 0 {
        return Err("cannot diagnose an empty matrix".to_owned());
    }
    let columns = matrix[0].len();
    if columns == 0 {
        return Err("cannot diagnose a matrix with zero columns".to_owned());
    }
    if matrix.iter().any(|row| row.len() != columns) {
        return Err("ragged matrix rows".to_owned());
    }
    if matrix.iter().flatten().any(|v| !v.is_finite()) {
        return Err("matrix contains non-finite values".to_owned());
    }
    let raw = DMatrix::from_row_slice(rows, columns, &matrix.concat());
    let (raw_condition_number, raw_rank) = condition_and_rank(&raw);

    // Row equilibration: divide each row by its max absolute entry.
    let mut row_scales = vec![1.0_f64; rows];
    let mut row_scaled = vec![vec![0.0_f64; columns]; rows];
    for i in 0..rows {
        let max_abs = matrix[i].iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
        let scale = if max_abs > 1.0e-15 { max_abs } else { 1.0 };
        row_scales[i] = scale;
        for j in 0..columns {
            row_scaled[i][j] = matrix[i][j] / scale;
        }
    }
    // Column equilibration on the row-scaled matrix.
    let mut column_scales = vec![1.0_f64; columns];
    let mut scaled_data = vec![vec![0.0_f64; columns]; rows];
    for j in 0..columns {
        let max_abs = row_scaled
            .iter()
            .map(|row| row[j].abs())
            .fold(0.0_f64, f64::max);
        let scale = if max_abs > 1.0e-15 { max_abs } else { 1.0 };
        column_scales[j] = scale;
        for i in 0..rows {
            scaled_data[i][j] = row_scaled[i][j] / scale;
        }
    }
    let scaled = DMatrix::from_row_slice(rows, columns, &scaled_data.concat());
    let (scaled_condition_number, scaled_rank) = condition_and_rank(&scaled);
    let improvement_factor = if raw_condition_number.is_finite()
        && scaled_condition_number.is_finite()
        && scaled_condition_number > 0.0
    {
        Some(raw_condition_number / scaled_condition_number)
    } else {
        None
    };
    Ok(ScalingDiagnostic {
        rows,
        columns,
        raw_condition_number,
        scaled_condition_number,
        improvement_factor,
        rank: scaled_rank.min(raw_rank),
        row_scales,
        column_scales,
    })
}

/// Residual/Jacobian nominal-value scaling helper: returns the scaling factor
/// for one variable from its magnitude (`1 / max(|x|, eps)`).
pub fn nominal_scale_factor(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < 1.0e-12 {
        1.0
    } else {
        1.0 / value.abs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_matrix_has_unit_condition_number() {
        let d = diagnose_matrix_scaling(&[vec![1.0, 0.0], vec![0.0, 1.0]]).unwrap();
        assert_eq!(d.rows, 2);
        assert_eq!(d.columns, 2);
        assert_eq!(d.rank, 2);
        assert!((d.raw_condition_number - 1.0).abs() < 1e-9);
        assert!((d.scaled_condition_number - 1.0).abs() < 1e-9);
        assert!((d.improvement_factor.unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn diagonal_scale_is_equilibrated_to_unit_condition() {
        let d = diagnose_matrix_scaling(&[vec![1.0, 0.0], vec![0.0, 1000.0]]).unwrap();
        assert!(
            (d.raw_condition_number - 1000.0).abs() < 1e-6,
            "{}",
            d.raw_condition_number
        );
        assert!(
            (d.scaled_condition_number - 1.0).abs() < 1e-9,
            "{}",
            d.scaled_condition_number
        );
        assert!((d.improvement_factor.unwrap() - 1000.0).abs() < 1e-5);
        assert!((d.row_scales[1] - 1000.0).abs() < 1e-12);
        assert!((d.column_scales[1] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn non_square_matrix_scales_rows_and_columns() {
        // Rows have different magnitudes; scaled condition must be <= raw.
        let d = diagnose_matrix_scaling(&[
            vec![1.0, 2.0, 3.0],
            vec![100.0, 400.0, 900.0],
            vec![0.01, 0.03, 0.02],
        ])
        .unwrap();
        assert_eq!(d.rows, 3);
        assert_eq!(d.columns, 3);
        assert!(d.scaled_condition_number <= d.raw_condition_number + 1e-9);
        assert!(d.improvement_factor.unwrap_or(0.0) >= 1.0 - 1e-9);
        assert!(d.row_scales.iter().all(|s| *s > 0.0));
        assert!(d.column_scales.iter().all(|s| *s > 0.0));
    }

    #[test]
    fn invalid_matrices_are_rejected() {
        assert!(diagnose_matrix_scaling(&[]).is_err());
        assert!(diagnose_matrix_scaling(&[vec![]]).is_err());
        assert!(diagnose_matrix_scaling(&[vec![1.0, 2.0], vec![3.0]]).is_err());
        assert!(diagnose_matrix_scaling(&[vec![f64::NAN]]).is_err());
        assert_eq!(nominal_scale_factor(0.0), 1.0);
        assert!((nominal_scale_factor(4.0) - 0.25).abs() < 1e-12);
    }
}
