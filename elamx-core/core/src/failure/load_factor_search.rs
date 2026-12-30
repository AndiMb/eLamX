//! The reserve factor of a load that acts on top of a constant one.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/LoadFactorSearch.java
//!
//! Finds the smallest `lambda >= 0` at which a criterion reaches a reserve
//! factor of 1 for the state `constant + lambda * variable`.
//!
//! The criteria are known here only through their reserve factor. The search
//! works on its reciprocal, the exposure, which stays finite where the failure
//! body is open. The path is sampled from 0 until the exposure reaches 1, and
//! the limit is then narrowed down. The step is a fraction of the load
//! increase at which a single component leads to failure. Added to that are
//! the places where a component changes sign, because the criteria have kinks
//! and jumps there, and the neighbourhood of every maximum below 1.
//!
//! For a convex failure body there is only one limit and the result is exact
//! up to rounding. Otherwise a failure region can be missed if it lies
//! entirely between two samples and no maximum announces it. Where the
//! criterion jumps across 1, the jump is the limit.

use super::{Criterion, CriterionError, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};

/// Steps per load increase at which the most sensitive component fails.
const STEPS: f64 = 16.0;
/// The search ends at this multiple of the load increase.
const LIMIT: f64 = 1.0e12;
/// Rounding of the laminate analysis, relative to the largest component.
const NOISE: f64 = 1.0e-13;
/// Distance of the samples on both sides of a change of sign.
const SIDE: f64 = 1.0e-9;

pub(super) struct LoadFactorSearch<'a, C: Criterion + ?Sized> {
    criterion: &'a C,
    material: &'a Material,
    parameters: &'a Parameters,
    context: Option<&'a LayerContext>,
    constant: StressStrainState,
    variable: StressStrainState,
}

/// A sample: load factor, the criterion's answer and the exposure.
#[derive(Clone, Copy)]
struct Point {
    factor: f64,
    verdict: Verdict,
    exposure: f64,
}

impl Point {
    fn limit(self) -> Verdict {
        Verdict { factor: self.factor, ..self.verdict }
    }
}

/// Components that are nothing but rounding are 0; left in, they would lead to
/// failure at some absurd load after all.
fn without_noise(values: [f64; 3]) -> [f64; 3] {
    let max = values.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    values.map(|v| if v.abs() < NOISE * max { 0.0 } else { v })
}

/// The reciprocal of the reserve factor; NaN stays NaN.
fn exposure(verdict: Verdict) -> f64 {
    if verdict.factor <= 0.0 {
        f64::INFINITY
    } else {
        1.0 / verdict.factor
    }
}

impl<'a, C: Criterion + ?Sized> LoadFactorSearch<'a, C> {
    pub(super) fn new(
        criterion: &'a C,
        material: &'a Material,
        parameters: &'a Parameters,
        context: Option<&'a LayerContext>,
        constant: &StressStrainState,
        variable: &StressStrainState,
    ) -> Self {
        LoadFactorSearch {
            criterion,
            material,
            parameters,
            context,
            constant: *constant,
            variable: StressStrainState {
                stress: without_noise(variable.stress),
                strain: without_noise(variable.strain),
            },
        }
    }

    /// The limit, its mode the one of the state there: 0 if the constant part
    /// fails by itself, infinite if no factor leads to failure.
    pub(super) fn find(&self) -> Result<Verdict, CriterionError> {
        let mut point = self.at(0.0)?;
        if point.exposure.is_nan() {
            return Ok(point.verdict);
        }
        if point.exposure >= 1.0 {
            return Ok(point.limit());
        }

        // The load increases at which the variable part alone leads to
        // failure, as a whole or a single component of it.
        let mut scales = [0.0; 8];
        for component in 0..3 {
            scales[2 * component] = self.scale(Some(component), 1.0)?;
            scales[2 * component + 1] = self.scale(Some(component), -1.0)?;
        }
        scales[6] = self.scale(None, 1.0)?;
        scales[7] = self.scale(None, -1.0)?;
        let unit = scales.iter().fold(f64::INFINITY, |m, s| m.min(*s));
        if unit == f64::INFINITY {
            return Ok(Verdict::UNDAMAGED);
        }

        // Where a component of the constant part is 0, the criterion may jump
        // at the smallest load already.
        let start = self.at(SIDE * unit)?;
        if start.exposure >= 1.0 {
            return Ok(Verdict { factor: 0.0, ..start.verdict });
        }

        let zeros = self.sign_changes();
        let mut end = zeros.last().copied().unwrap_or(0.0);
        for scale in scales {
            if scale < f64::INFINITY {
                end = end.max(scale);
            }
        }
        // The constant part can act against the variable one and so put
        // failure off.
        let opposing = exposure(self.evaluate(-1.0, 0.0)?);
        end = (10.0 * end * (1.0 + if opposing < f64::INFINITY { opposing } else { 0.0 })).min(LIMIT * unit);

        // The point before 0 only serves to see a maximum right after 0.
        let mut before = self.at(-unit / STEPS)?;
        let mut next_zero = 0;
        while point.factor < end {
            let step =
                unit.max(if point.factor < 32.0 * unit { point.factor } else { 4.0 * point.factor }) / STEPS;
            let mut factor = point.factor + step;
            while next_zero < zeros.len() && zeros[next_zero] <= point.factor {
                next_zero += 1;
            }
            if next_zero < zeros.len() && zeros[next_zero] < factor {
                factor = zeros[next_zero];
            }

            let after = self.at(factor)?;
            if after.exposure.is_nan() {
                return Ok(after.verdict);
            }
            if after.exposure >= 1.0 {
                return self.find_limit(point, after);
            }
            if let Some(peak) = self.find_peak(before, point, after)? {
                let low = if before.factor > 0.0 { before } else { self.at(0.0)? };
                return self.find_limit(low, peak);
            }
            before = point;
            point = after;
        }
        Ok(Verdict::UNDAMAGED)
    }

    fn evaluate(&self, constant_factor: f64, variable_factor: f64) -> Result<Verdict, CriterionError> {
        let combine = |c: &[f64; 3], v: &[f64; 3]| {
            std::array::from_fn(|i| constant_factor * c[i] + variable_factor * v[i])
        };
        let state = StressStrainState {
            stress: combine(&self.constant.stress, &self.variable.stress),
            strain: combine(&self.constant.strain, &self.variable.strain),
        };
        self.criterion.evaluate_stable(self.material, self.parameters, self.context, &state)
    }

    fn at(&self, factor: f64) -> Result<Point, CriterionError> {
        let verdict = self.evaluate(1.0, factor)?;
        Ok(Point { factor, verdict, exposure: exposure(verdict) })
    }

    /// Reserve factor of the variable part without the constant one, of all
    /// components or a single one. Infinite where it is no use as a measure.
    fn scale(&self, component: Option<usize>, sign: f64) -> Result<f64, CriterionError> {
        let pick = |values: &[f64; 3]| {
            std::array::from_fn(|i| if component.is_none_or(|c| c == i) { sign * values[i] } else { 0.0 })
        };
        let state =
            StressStrainState { stress: pick(&self.variable.stress), strain: pick(&self.variable.strain) };
        let factor =
            self.criterion.evaluate_stable(self.material, self.parameters, self.context, &state)?.factor;
        Ok(if factor > 0.0 { factor } else { f64::INFINITY })
    }

    /// The factors at which a stress or strain changes sign, with their
    /// neighbours, in ascending order.
    fn sign_changes(&self) -> Vec<f64> {
        let constant = self.constant.stress.iter().chain(&self.constant.strain);
        let variable = self.variable.stress.iter().chain(&self.variable.strain);
        let mut zeros = Vec::with_capacity(18);
        for (c, v) in constant.zip(variable) {
            let zero = -c / v;
            if zero > 0.0 && zero < f64::INFINITY {
                zeros.extend([zero * (1.0 - SIDE), zero, zero * (1.0 + SIDE)]);
            }
        }
        zeros.sort_by(f64::total_cmp);
        zeros
    }

    /// Whether the exposure reaches 1 after all between three samples with a
    /// maximum in the middle (golden section): a place with at least 1.
    fn find_peak(&self, before: Point, middle: Point, after: Point) -> Result<Option<Point>, CriterionError> {
        if !(middle.exposure >= before.exposure && middle.exposure >= after.exposure) {
            return Ok(None);
        }
        // The maximum cannot be higher than this if the course is concave here.
        let left = middle.factor - before.factor;
        let right = after.factor - middle.factor;
        let bound = middle.exposure
            + ((middle.exposure - after.exposure) / right * left)
                .max((middle.exposure - before.exposure) / left * right);
        if bound < 1.0 {
            return Ok(None);
        }
        let golden = (5.0_f64.sqrt() - 1.0) / 2.0;
        let mut low = before.factor.max(0.0);
        let mut high = after.factor;
        let mut first = self.at(high - golden * (high - low))?;
        let mut second = self.at(low + golden * (high - low))?;
        for _ in 0..40 {
            if first.exposure >= 1.0 {
                return Ok(Some(first));
            }
            if second.exposure >= 1.0 {
                return Ok(Some(second));
            }
            if first.exposure >= second.exposure {
                high = second.factor;
                second = first;
                first = self.at(high - golden * (high - low))?;
            } else {
                low = first.factor;
                first = second;
                second = self.at(low + golden * (high - low))?;
            }
        }
        Ok(None)
    }

    /// Narrows down the limit between a place without and one with failure:
    /// the Illinois method, every third step halved so that it gets across
    /// jumps and kinks.
    fn find_limit(&self, mut low: Point, mut high: Point) -> Result<Verdict, CriterionError> {
        let mut f_low = low.exposure - 1.0;
        let mut f_high = high.exposure - 1.0;
        let mut side = 0;
        let mut i = 1;
        while high.exposure != 1.0 && high.factor - low.factor > 1.0e-15 * high.factor {
            let middle = 0.5 * (low.factor + high.factor);
            let mut factor = if i % 3 == 0 {
                middle
            } else {
                (low.factor * f_high - high.factor * f_low) / (f_high - f_low)
            };
            if !(factor > low.factor && factor < high.factor) {
                factor = middle;
            }
            if factor <= low.factor || factor >= high.factor {
                break;
            }
            let point = self.at(factor)?;
            if (point.exposure - 1.0).abs() < 1.0e-15 {
                return Ok(point.limit());
            }
            if point.exposure >= 1.0 {
                high = point;
                f_high = point.exposure - 1.0;
                if side > 0 {
                    f_low *= 0.5;
                }
                side = 1;
            } else {
                low = point;
                f_low = point.exposure - 1.0;
                if side < 0 {
                    f_high *= 0.5;
                }
                side = -1;
            }
            i += 1;
        }
        Ok(high.limit())
    }
}

#[cfg(test)]
mod tests {
    use crate::failure::{default_criterion_registry, FailureType, HASHIN_ID, MAX_STRESS_ID, PUCK_ID, TSAI_WU_ID};
    use crate::model::{Material, StressStrainState};

    fn material() -> Material {
        let mut m = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 50.0;
        m.set_r_nor_com(150.0);
        m.set_r_shear(70.0);
        m.additional_values = crate::failure::default_additional_values();
        m
    }

    fn at(stress: [f64; 3]) -> StressStrainState {
        StressStrainState { stress, strain: [0.0; 3] }
    }

    fn factor(id: &str, constant: [f64; 3], variable: [f64; 3]) -> f64 {
        default_criterion_registry()[id]
            .load_factor(&material(), None, &at(constant), &at(variable))
            .unwrap()
            .minimal_reserve_factor
    }

    /// Where the answer can be written down.
    #[test]
    fn max_stress_by_hand() {
        // 20 are used up, 30 are left, in steps of 10.
        assert!((factor(MAX_STRESS_ID, [0.0, 20.0, 0.0], [0.0, 10.0, 0.0]) - 3.0).abs() < 1e-13);
        // Compression first has to undo the tension.
        assert!((factor(MAX_STRESS_ID, [0.0, 20.0, 0.0], [0.0, -10.0, 0.0]) - 17.0).abs() < 1e-12);
        // The constant part fails by itself.
        assert_eq!(factor(MAX_STRESS_ID, [0.0, 60.0, 0.0], [0.0, 10.0, 0.0]), 0.0);
        // Nothing varies.
        assert_eq!(factor(MAX_STRESS_ID, [0.0, 20.0, 0.0], [0.0; 3]), f64::INFINITY);
    }

    #[test]
    fn without_a_constant_part_it_is_the_ordinary_reserve_factor() {
        let registry = default_criterion_registry();
        let m = material();
        for id in [MAX_STRESS_ID, PUCK_ID, TSAI_WU_ID, HASHIN_ID] {
            for stress in [[800.0, -30.0, 25.0], [-300.0, 10.0, 5.0], [10.0, -90.0, 40.0]] {
                let direct = registry[id].reserve_factor(&m, None, &at(stress)).unwrap();
                let searched = registry[id].load_factor(&m, None, &at([0.0; 3]), &at(stress)).unwrap();
                let (a, b) = (direct.minimal_reserve_factor, searched.minimal_reserve_factor);
                assert!((a - b).abs() < 1e-12 * a, "{id} {stress:?}: {a} {b}");
                assert_eq!(direct.failure_type, searched.failure_type);
            }
        }
    }

    #[test]
    fn a_missing_strength_is_reported() {
        let mut m = material();
        m.r_nor_ten = 0.0;
        let rf = default_criterion_registry()[MAX_STRESS_ID]
            .load_factor(&m, None, &at([1.0; 3]), &at([1.0; 3]))
            .unwrap();
        assert!(rf.minimal_reserve_factor.is_nan() && rf.note.is_some());
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }
}
