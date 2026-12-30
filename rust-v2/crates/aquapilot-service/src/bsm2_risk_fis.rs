// Auto-generated Rust data from the published BSM2 fuzzy risk definitions.
use super::fuzzy::{FuzzyInput, FuzzyOutput, FuzzyRule, MamdaniFis, Membership};

pub fn fis_deficiency() -> MamdaniFis {
    MamdaniFis::new(
        vec![
            FuzzyInput { range: (0.0, 200.0), mfs: vec![
                Membership::Trap { a: -7.145, b: -7.145, c: 10.0, d: 20.0 },
                Membership::Tri { a: 10.0, b: 20.0, c: 33.33 },
                Membership::Trap { a: 20.0, b: 33.33, c: 201.3, d: 209.3 },
            ] },
        ],
        FuzzyOutput { range: (-0.2, 1.2), mfs: vec![
            Membership::Tri { a: -0.2, b: -2.776e-17, c: 0.2 },
            Membership::Tri { a: 0.2, b: 0.5, c: 0.8 },
            Membership::Tri { a: 0.8, b: 1.0, c: 1.2 },
        ] },
        vec![
            FuzzyRule { antecedent: vec![Some(2)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0)], consequent: 0, weight: 1.0 },
        ],
    )
}

pub fn fis_lowdobulking() -> MamdaniFis {
    MamdaniFis::new(
        vec![
            FuzzyInput { range: (0.0, 4.0), mfs: vec![
                Membership::Trap { a: -0.1429, b: -0.1429, c: 0.25, d: 0.5 },
                Membership::Tri { a: 0.25, b: 0.5, c: 0.75 },
                Membership::Tri { a: 0.5, b: 0.75, c: 1.0 },
                Membership::Trap { a: 0.75, b: 1.0, c: 4.027, d: 4.187 },
            ] },
            FuzzyInput { range: (0.0, 8.0), mfs: vec![
                Membership::Tri { a: 0.0, b: 1.0, c: 2.0 },
                Membership::Trap { a: 3.5, b: 5.0, c: 8.021, d: 8.261 },
                Membership::Trap { a: -0.4488, b: -0.1164, c: 0.0, d: 1.0 },
                Membership::Tri { a: 1.0, b: 2.0, c: 3.0 },
                Membership::Tri { a: 2.0, b: 3.5, c: 5.0 },
            ] },
        ],
        FuzzyOutput { range: (-0.2, 1.2), mfs: vec![
            Membership::Tri { a: -0.2, b: -2.776e-17, c: 0.2 },
            Membership::Tri { a: 0.2, b: 0.5, c: 0.8 },
            Membership::Tri { a: 0.8, b: 1.0, c: 1.2 },
        ] },
        vec![
            FuzzyRule { antecedent: vec![Some(3), Some(2)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), Some(0)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), Some(3)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), Some(4)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), Some(1)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(2)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(0)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(3)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(4)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(1)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(2)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(0)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(3)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(4)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(1)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(2)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(0)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(3)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(4)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(1)], consequent: 0, weight: 1.0 },
        ],
    )
}

pub fn fis_ftombulking_1() -> MamdaniFis {
    MamdaniFis::new(
        vec![
            FuzzyInput { range: (0.0, 130.0), mfs: vec![
                Membership::Trap { a: -4.645, b: -4.645, c: 2.0, d: 10.0 },
                Membership::Tri { a: 2.0, b: 10.0, c: 18.0 },
                Membership::Trap { a: 10.0, b: 18.0, c: 131.6, d: 143.0 },
            ] },
            FuzzyInput { range: (0.0, 20.0), mfs: vec![
                Membership::Trap { a: -7.2, b: -0.8, c: 1.0, d: 3.0 },
                Membership::Tri { a: 3.0, b: 6.0, c: 9.0 },
                Membership::Tri { a: 6.0, b: 9.0, c: 12.0 },
                Membership::Tri { a: 0.0, b: 3.0, c: 6.0 },
                Membership::Trap { a: 9.0, b: 12.0, c: 20.29, d: 23.4 },
            ] },
        ],
        FuzzyOutput { range: (-0.2, 1.2), mfs: vec![
            Membership::Tri { a: -0.2, b: 0.0, c: 0.2 },
            Membership::Tri { a: 0.2, b: 0.5, c: 0.8 },
            Membership::Tri { a: 0.8, b: 1.0, c: 1.2 },
        ] },
        vec![
            FuzzyRule { antecedent: vec![Some(0), Some(2)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(1)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(4)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(3)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(0)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), None], consequent: 0, weight: 1.0 },
        ],
    )
}

pub fn fis_ftombulking_2() -> MamdaniFis {
    MamdaniFis::new(
        vec![
            FuzzyInput { range: (0.0, 1.5), mfs: vec![
                Membership::Trap { a: -0.0536, b: -0.05357, c: 0.25, d: 0.5 },
                Membership::Tri { a: 0.25, b: 0.5, c: 0.75 },
                Membership::Tri { a: 0.5, b: 0.75, c: 1.0 },
                Membership::Trap { a: 0.75, b: 1.0, c: 1.51, d: 1.57 },
            ] },
            FuzzyInput { range: (0.0, 20.0), mfs: vec![
                Membership::Trap { a: -7.2, b: -0.8, c: 1.0, d: 3.0 },
                Membership::Tri { a: 3.0, b: 6.0, c: 9.0 },
                Membership::Tri { a: 6.0, b: 9.0, c: 12.0 },
                Membership::Tri { a: 0.0, b: 3.0, c: 6.0 },
                Membership::Trap { a: 9.0, b: 12.0, c: 20.29, d: 23.4 },
            ] },
        ],
        FuzzyOutput { range: (-0.2, 1.2), mfs: vec![
            Membership::Tri { a: -0.2, b: -2.776e-17, c: 0.2 },
            Membership::Tri { a: 0.2, b: 0.5, c: 0.8 },
            Membership::Tri { a: 0.8, b: 1.0, c: 1.2 },
        ] },
        vec![
            FuzzyRule { antecedent: vec![Some(0), Some(2)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(4)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(1)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![None, None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(3)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(4)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(2)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(0)], consequent: 0, weight: 1.0 },
        ],
    )
}

pub fn fis_foaming1863_1() -> MamdaniFis {
    MamdaniFis::new(
        vec![
            FuzzyInput { range: (0.0, 1.5), mfs: vec![
                Membership::Trap { a: -0.0536, b: -0.05357, c: 0.25, d: 0.5 },
                Membership::Tri { a: 0.25, b: 0.5, c: 0.75 },
                Membership::Tri { a: 0.5, b: 0.75, c: 1.0 },
                Membership::Trap { a: 0.75, b: 1.0, c: 1.51, d: 1.57 },
            ] },
            FuzzyInput { range: (0.0, 1.5), mfs: vec![
                Membership::Tri { a: 0.15, b: 0.25, c: 0.35 },
                Membership::Trap { a: 0.3, b: 0.45, c: 1.55, d: 1.56 },
                Membership::Trap { a: -0.08415, b: -0.02183, c: 0.1, d: 0.2 },
            ] },
        ],
        FuzzyOutput { range: (-0.2, 1.2), mfs: vec![
            Membership::Tri { a: -0.2, b: -2.776e-17, c: 0.2 },
            Membership::Tri { a: 0.2, b: 0.5, c: 0.8 },
            Membership::Tri { a: 0.8, b: 1.0, c: 1.2 },
        ] },
        vec![
            FuzzyRule { antecedent: vec![Some(3), Some(1)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(1)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(0)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(2)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), Some(2)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), Some(0)], consequent: 1, weight: 1.0 },
        ],
    )
}

pub fn fis_foaming1863_2() -> MamdaniFis {
    MamdaniFis::new(
        vec![
            FuzzyInput { range: (0.0, 20.0), mfs: vec![
                Membership::Trap { a: -0.7147, b: -0.7143, c: 1.0, d: 3.0 },
                Membership::Tri { a: 3.0, b: 6.0, c: 9.0 },
                Membership::Tri { a: 6.0, b: 9.0, c: 12.0 },
                Membership::Trap { a: 9.0, b: 12.0, c: 20.13, d: 20.93 },
                Membership::Tri { a: 0.0, b: 3.0, c: 6.0 },
            ] },
            FuzzyInput { range: (0.0, 1.5), mfs: vec![
                Membership::Tri { a: 0.15, b: 0.25, c: 0.35 },
                Membership::Trap { a: 0.3, b: 0.45, c: 1.55, d: 1.56 },
                Membership::Trap { a: -0.08415, b: -0.02183, c: 0.1, d: 0.2 },
            ] },
        ],
        FuzzyOutput { range: (-0.2, 1.2), mfs: vec![
            Membership::Tri { a: -0.2, b: -2.776e-17, c: 0.2 },
            Membership::Tri { a: 0.2, b: 0.5, c: 0.8 },
            Membership::Tri { a: 0.8, b: 1.0, c: 1.2 },
        ] },
        vec![
            FuzzyRule { antecedent: vec![Some(0), Some(1)], consequent: 2, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(4), Some(1)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(0)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(2)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(4), Some(0)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), None], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(3), None], consequent: 0, weight: 1.0 },
        ],
    )
}

pub fn fis_rising() -> MamdaniFis {
    MamdaniFis::new(
        vec![
            FuzzyInput { range: (0.0, 40.0), mfs: vec![
                Membership::Trap { a: -1.429, b: -1.429, c: 2.0, d: 5.0 },
                Membership::Tri { a: 2.0, b: 5.0, c: 8.0 },
                Membership::Trap { a: 5.0, b: 8.0, c: 40.27, d: 41.87 },
            ] },
            FuzzyInput { range: (0.0, 2.2), mfs: vec![
                Membership::Trap { a: 0.056, b: 0.066, c: 2.205, d: 2.272 },
                Membership::Trap { a: -0.135, b: -0.0437, c: 0.046, d: 0.056 },
                Membership::Tri { a: 0.046, b: 0.056, c: 0.066 },
            ] },
        ],
        FuzzyOutput { range: (-0.2, 1.2), mfs: vec![
            Membership::Tri { a: -0.2, b: -2.78e-17, c: 0.2 },
            Membership::Tri { a: 0.2, b: 0.5, c: 0.8 },
            Membership::Tri { a: 0.8, b: 1.0, c: 1.2 },
        ] },
        vec![
            FuzzyRule { antecedent: vec![Some(2), Some(0)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(0)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(2)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(1), Some(1)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(0)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(1)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(0), Some(2)], consequent: 0, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(2)], consequent: 1, weight: 1.0 },
            FuzzyRule { antecedent: vec![Some(2), Some(1)], consequent: 2, weight: 1.0 },
        ],
    )
}
