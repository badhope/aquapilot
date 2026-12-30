//! Small deterministic Mamdani fuzzy inference engine for the official BSM2
//! settling-risk rules (min implication, max aggregation, centroid
//! defuzzification). Rules are stored as Rust data; no MATLAB runtime is used.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Membership {
    Tri { a: f64, b: f64, c: f64 },
    Trap { a: f64, b: f64, c: f64, d: f64 },
}

impl Membership {
    pub fn degree(&self, x: f64) -> f64 {
        match *self {
            Membership::Tri { a, b, c } => {
                let left = if b > a {
                    ((x - a) / (b - a)).clamp(0.0, 1.0)
                } else if x >= b {
                    1.0
                } else {
                    0.0
                };
                let right = if c > b {
                    ((c - x) / (c - b)).clamp(0.0, 1.0)
                } else if x <= b {
                    1.0
                } else {
                    0.0
                };
                left.min(right)
            }
            Membership::Trap { a, b, c, d } => {
                let left = if b > a {
                    ((x - a) / (b - a)).clamp(0.0, 1.0)
                } else if x >= a {
                    1.0
                } else {
                    0.0
                };
                let right = if d > c {
                    ((d - x) / (d - c)).clamp(0.0, 1.0)
                } else if x <= d {
                    1.0
                } else {
                    0.0
                };
                left.min(1.0).min(right)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FuzzyInput {
    pub range: (f64, f64),
    pub mfs: Vec<Membership>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FuzzyOutput {
    pub range: (f64, f64),
    pub mfs: Vec<Membership>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FuzzyRule {
    /// Index into each input's MF list; `None` is a don't-care antecedent.
    pub antecedent: Vec<Option<usize>>,
    /// Index into the output MF list.
    pub consequent: usize,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MamdaniFis {
    pub inputs: Vec<FuzzyInput>,
    pub output: FuzzyOutput,
    pub rules: Vec<FuzzyRule>,
    pub resolution: usize,
}

impl MamdaniFis {
    pub fn new(inputs: Vec<FuzzyInput>, output: FuzzyOutput, rules: Vec<FuzzyRule>) -> Self {
        Self {
            inputs,
            output,
            rules,
            resolution: 2001,
        }
    }

    /// Evaluate the FIS with min AND, min implication, max aggregation and
    /// centroid defuzzification over a uniform output grid.
    pub fn evaluate(&self, inputs: &[f64]) -> f64 {
        if self.inputs.is_empty() || inputs.len() < self.inputs.len() || self.rules.is_empty() {
            return 0.0;
        }
        let mut strengths = vec![0.0_f64; self.rules.len()];
        for (rule_index, rule) in self.rules.iter().enumerate() {
            if rule.antecedent.len() != self.inputs.len() {
                continue;
            }
            let mut firing = 1.0_f64;
            for (input_index, antecedent) in rule.antecedent.iter().enumerate() {
                let Some(mf_index) = antecedent else { continue };
                let Some(mf) = self.inputs[input_index].mfs.get(*mf_index) else {
                    firing = 0.0;
                    break;
                };
                firing = firing.min(mf.degree(inputs[input_index]));
            }
            strengths[rule_index] = (firing * rule.weight).clamp(0.0, 1.0);
        }
        let (lo, hi) = self.output.range;
        if hi <= lo || self.output.mfs.is_empty() {
            return 0.0;
        }
        let n = self.resolution.max(2);
        let step = (hi - lo) / (n - 1) as f64;
        let mut numerator = 0.0_f64;
        let mut denominator = 0.0_f64;
        for grid_index in 0..n {
            let x = lo + step * grid_index as f64;
            let mut aggregated = 0.0_f64;
            for (rule_index, rule) in self.rules.iter().enumerate() {
                let Some(out_mf) = self.output.mfs.get(rule.consequent) else {
                    continue;
                };
                let clipped = strengths[rule_index].min(out_mf.degree(x));
                aggregated = aggregated.max(clipped);
            }
            numerator += x * aggregated;
            denominator += aggregated;
        }
        if denominator <= 1.0e-15 {
            0.0
        } else {
            numerator / denominator
        }
    }
}

/// Exponential smoothing used by the BSM2 risk module (`smoothing_data.m`):
/// `y_i = alpha*y_{i-1} + (1-alpha)*x_i`, `alpha = 1 - dt/T` (clamped < 1).
pub fn exponential_smooth(values: &[f64], sample_time_d: f64, time_constant_d: f64) -> Vec<f64> {
    if values.is_empty() {
        return Vec::new();
    }
    if time_constant_d <= 0.0 || sample_time_d <= 0.0 {
        return values.to_vec();
    }
    let alpha = (1.0 - sample_time_d / time_constant_d).clamp(0.0, 0.999_999);
    let mut out = Vec::with_capacity(values.len());
    out.push(values[0]);
    for &value in &values[1..] {
        let previous = *out.last().unwrap_or(&values[0]);
        out.push(alpha * previous + (1.0 - alpha) * value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deficiency_fis() -> MamdaniFis {
        MamdaniFis::new(
            vec![FuzzyInput {
                range: (0.0, 200.0),
                mfs: vec![
                    Membership::Trap {
                        a: -7.145,
                        b: -7.145,
                        c: 10.0,
                        d: 20.0,
                    },
                    Membership::Tri {
                        a: 10.0,
                        b: 20.0,
                        c: 33.33,
                    },
                    Membership::Trap {
                        a: 20.0,
                        b: 33.33,
                        c: 201.3,
                        d: 209.3,
                    },
                ],
            }],
            FuzzyOutput {
                range: (-0.2, 1.2),
                mfs: vec![
                    Membership::Tri {
                        a: -0.2,
                        b: 0.0,
                        c: 0.2,
                    },
                    Membership::Tri {
                        a: 0.2,
                        b: 0.5,
                        c: 0.8,
                    },
                    Membership::Tri {
                        a: 0.8,
                        b: 1.0,
                        c: 1.2,
                    },
                ],
            },
            vec![
                FuzzyRule {
                    antecedent: vec![Some(2)],
                    consequent: 2,
                    weight: 1.0,
                },
                FuzzyRule {
                    antecedent: vec![Some(1)],
                    consequent: 0,
                    weight: 1.0,
                },
                FuzzyRule {
                    antecedent: vec![Some(0)],
                    consequent: 0,
                    weight: 1.0,
                },
            ],
        )
    }

    fn python_oracle_deficiency(x: f64) -> f64 {
        // Independent Python implementation with the same 2001-point centroid
        // grid (generated outside Rust).
        fn tri(a: f64, b: f64, c: f64, x: f64) -> f64 {
            (f64::min((x - a) / (b - a), (c - x) / (c - b))).clamp(0.0, 1.0)
        }
        fn trap(a: f64, b: f64, c: f64, d: f64, x: f64) -> f64 {
            let left = if b > a {
                ((x - a) / (b - a)).clamp(0.0, 1.0)
            } else if x >= a {
                1.0
            } else {
                0.0
            };
            let right = if d > c {
                ((d - x) / (d - c)).clamp(0.0, 1.0)
            } else if x <= d {
                1.0
            } else {
                0.0
            };
            left.min(right)
        }
        let m = [
            trap(-7.145, -7.145, 10.0, 20.0, x),
            tri(10.0, 20.0, 33.33, x),
            trap(20.0, 33.33, 201.3, 209.3, x),
        ];
        let firing = [m[2], m[1], m[0]];
        let out_low = |z: f64| tri(-0.2, 0.0, 0.2, z);
        let out_high = |z: f64| tri(0.8, 1.0, 1.2, z);
        let (lo, hi) = (-0.2, 1.2);
        let mut num = 0.0;
        let mut den = 0.0;
        for i in 0..2001 {
            let z = lo + (hi - lo) * i as f64 / 2000.0;
            let agg = firing[0]
                .min(out_high(z))
                .max(firing[1].min(out_low(z)))
                .max(firing[2].min(out_low(z)));
            num += z * agg;
            den += agg;
        }
        num / den
    }

    #[test]
    fn deficiency_fis_matches_independent_python_oracle() {
        let fis = deficiency_fis();
        for x in [5.0, 12.5, 20.0, 28.0, 40.0, 100.0] {
            let actual = fis.evaluate(&[x]);
            let expected = python_oracle_deficiency(x);
            assert!(
                (actual - expected).abs() < 1e-9,
                "x={x} actual={actual} expected={expected}"
            );
        }
    }

    #[test]
    fn membership_functions_cover_supported_shapes() {
        let tri = Membership::Tri {
            a: 0.0,
            b: 2.0,
            c: 4.0,
        };
        assert_eq!(tri.degree(-1.0), 0.0);
        assert_eq!(tri.degree(2.0), 1.0);
        assert!(tri.degree(1.0) > 0.49 && tri.degree(1.0) < 0.51);
        let trap = Membership::Trap {
            a: 0.0,
            b: 1.0,
            c: 3.0,
            d: 4.0,
        };
        assert_eq!(trap.degree(2.0), 1.0);
        assert_eq!(trap.degree(-0.1), 0.0);
        assert_eq!(trap.degree(4.1), 0.0);
        let step = Membership::Trap {
            a: 5.0,
            b: 5.0,
            c: 10.0,
            d: 10.0,
        };
        assert_eq!(step.degree(4.9), 0.0);
        assert_eq!(step.degree(7.0), 1.0);
        assert_eq!(step.degree(10.1), 0.0);
    }

    #[test]
    fn empty_or_out_of_range_rules_return_zero() {
        let fis = MamdaniFis::new(
            vec![],
            FuzzyOutput {
                range: (0.0, 1.0),
                mfs: vec![],
            },
            vec![],
        );
        assert_eq!(fis.evaluate(&[1.0]), 0.0);
        let fis2 = deficiency_fis();
        assert_eq!(fis2.evaluate(&[1000.0]), 0.0);
    }

    #[test]
    fn exponential_smoothing_matches_recurrence() {
        let out = exponential_smooth(&[0.0, 1.0, 1.0], 0.25, 1.0);
        assert_eq!(out[0], 0.0);
        assert!((out[1] - 0.25).abs() < 1e-12);
        assert!((out[2] - (0.75 * 0.25 + 0.25)).abs() < 1e-12);
        assert_eq!(exponential_smooth(&[], 0.25, 3.0).len(), 0);
    }
}
