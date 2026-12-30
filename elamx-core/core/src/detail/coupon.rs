//! Evaluation of a series of tests under a normal distribution by CMH-17
//! volume 1: mean, scatter, A- and B-basis and the test of Anderson and
//! Darling. And how such a value gets into a material.
//! Reference: eLamX2/CouponTests/src/de/elamx/coupontests/*.java and
//! CouponTests_UI/.../{TakeOver,MaterialOrigin}.java

use super::{DetailError, DetailNote};
use crate::export::java_double;
use crate::model::{Material, StrengthOrigin, R13, R23, R33T};
use serde::{Deserialize, Serialize};

pub const MIN_COUNT: usize = 3;
/// Below this the scatter is so uncertain that A- and B-basis come with a
/// warning.
pub const MIN_BASIS_COUNT: usize = 6;
/// The usual minimum for a B-basis.
pub const RECOMMENDED_COUNT: usize = 18;
/// Below this the test hardly ever rejects.
const MIN_TEST_COUNT: usize = 8;
const SIGNIFICANCE: f64 = 0.05;

/// 90 % of the population are above the B-basis, 99 % above the A-basis.
const B_QUANTILE: f64 = 1.2815515655446004;
const A_QUANTILE: f64 = 2.3263478740408408;
const CONFIDENCE: f64 = 0.95;

/// What a number is typed with, by the language of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum DecimalSign {
    Comma,
    Point,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CouponInput {
    /// The list as typed or pasted, see [`parse`].
    pub values: String,
    /// Only MPa, GPa, ksi and psi can be taken over into a material.
    pub unit: String,
    /// Raise the coefficient of variation to at least 6 %.
    pub modified_cv: bool,
    /// The decimal sign of whoever typed the list. Not known of a list from a
    /// file that says it could not be read: then neither sign is taken for
    /// granted.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub decimal: Option<DecimalSign>,
}

impl Default for CouponInput {
    fn default() -> Self {
        CouponInput { values: String::new(), unit: "MPa".to_string(), modified_cv: false, decimal: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CouponResult {
    pub values: Vec<f64>,
    pub mean: f64,
    /// Standard deviation and coefficient of variation as measured.
    pub deviation: f64,
    pub cv: f64,
    /// Those A- and B-basis are calculated with.
    pub used_deviation: f64,
    pub used_cv: f64,
    pub k_b: f64,
    pub k_a: f64,
    /// `None` if all values are equal: that is due to rounded inputs, not to
    /// the material.
    pub b_basis: Option<f64>,
    pub a_basis: Option<f64>,
    /// Anderson and Darling's statistic, `None` for equal values.
    pub statistic: Option<f64>,
    pub corrected: Option<f64>,
    /// Observed significance level of the test for a normal distribution,
    /// `None` where the test is not defined.
    pub significance: Option<f64>,
    pub notes: Vec<DetailNote>,
}

/// Reads a list, one pasted from a table too. The decimal sign is a comma or a
/// point; spaces, tabs, line breaks and semicolons separate, a comma only if a
/// space follows. `1.000` can also be a thousand where the comma is the decimal
/// sign, so it is only read if another value of the list uses the point
/// unambiguously.
pub fn parse(text: &str, decimal: Option<DecimalSign>) -> Result<Vec<f64>, DetailError> {
    let space = |c: char| matches!(c, ' ' | '\t'..='\r');
    let mut values = Vec::new();
    // Per sign: the first value it is in doubt in, and whether another settles it.
    let mut signs = [(DecimalSign::Comma, ',', None, false), (DecimalSign::Point, '.', None, false)];
    for piece in text.split(space) {
        // A comma at the end of a line or before a space.
        let piece = piece.strip_suffix(',').unwrap_or(piece);
        for part in piece.split([';', '\u{a0}']).filter(|part| !part.is_empty()) {
            // Two separators in a number (1.234,5 or 137.4,139.5) are not
            // unambiguous.
            let number = is_number(part).then(|| part.replace(',', ".").parse::<f64>().ok()).flatten();
            let number = number.ok_or_else(|| DetailError::NotANumber { text: part.to_string() })?;
            if !(number > 0.0 && number.is_finite()) {
                return Err(DetailError::NotPositive { text: part.to_string() });
            }
            values.push(number);
            for (own, sign, doubtful, settled) in &mut signs {
                if Some(*own) == decimal || !part.contains(*sign) {
                    continue;
                }
                if may_group(part) {
                    doubtful.get_or_insert(part);
                } else {
                    *settled = true;
                }
            }
        }
    }
    match signs.into_iter().find_map(|(_, _, doubtful, settled)| doubtful.filter(|_| !settled)) {
        Some(text) => Err(DetailError::Ambiguous { text: text.to_string() }),
        None => Ok(values),
    }
}

/// Whether the sign in this number could also separate thousands.
fn may_group(number: &str) -> bool {
    let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    unsigned.split_once([',', '.']).is_some_and(|(whole, rest)| {
        (1..=3).contains(&whole.len()) && !whole.starts_with('0') && digits(whole) && rest.len() == 3 && digits(rest)
    })
}

fn is_number(text: &str) -> bool {
    let unsigned = |text: &str| text.strip_prefix(['+', '-']).unwrap_or(text).to_string();
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (unsigned(mantissa), Some(unsigned(exponent))),
        None => (unsigned(text), None),
    };
    let (whole, fraction) = mantissa.split_once([',', '.']).unwrap_or((&mantissa, ""));
    digits(whole)
        && digits(fraction)
        && !(whole.is_empty() && fraction.is_empty())
        && exponent.is_none_or(|e| !e.is_empty() && digits(&e))
}

/// The list as the project file has it, where a point is always the decimal
/// sign, and whether it is as typed because it cannot be read. Without that
/// mark `4.800` would silently become 4.8 on loading.
pub fn to_file(input: &CouponInput) -> (String, bool) {
    match parse(&input.values, input.decimal) {
        Ok(values) => (values.into_iter().map(java_double).collect::<Vec<_>>().join(" "), false),
        Err(_) => (input.values.trim().to_string(), true),
    }
}

/// A list of the project file for the input field, with the same values. A zero
/// more (`137.4120`) says in any language that the point does not separate
/// thousands, also once the list was edited. One that cannot be read stays.
pub fn from_file(text: &str) -> String {
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.is_empty() || parts.iter().any(|part| !is_number(part) || !part.starts_with(|c: char| c.is_ascii_digit()) || part.contains(',')) {
        return text.to_string();
    }
    parts.iter().map(|part| if may_group(part) { format!("{part}0") } else { part.to_string() }).collect::<Vec<_>>().join(" ")
}

pub fn evaluate(input: &CouponInput) -> Result<CouponResult, DetailError> {
    let values = parse(&input.values, input.decimal)?;
    let count = values.len();
    if count < MIN_COUNT {
        return Err(DetailError::TooFew { minimum: MIN_COUNT });
    }
    let n = count as f64;
    let mut sorted = values.clone();
    sorted.sort_by(f64::total_cmp);
    let equal = sorted[0] == sorted[count - 1];
    let mean: f64 = values.iter().map(|value| value / n).sum();
    let squares: f64 = values.iter().map(|value| (value - mean) * (value - mean)).sum();
    // Of equal values the rounding error of the mean is no scatter.
    let deviation = if equal { 0.0 } else { (squares / (n - 1.0)).sqrt() };
    if !(mean.is_finite() && deviation.is_finite()) || !equal && deviation == 0.0 {
        return Err(DetailError::Magnitude);
    }
    let cv = deviation / mean;
    let used_cv = if input.modified_cv { modified_cv(cv) } else { cv };
    let used_deviation = if input.modified_cv { used_cv * mean } else { deviation };
    let (k_b, k_a) = (tolerance_factor(count, B_QUANTILE), tolerance_factor(count, A_QUANTILE));
    let basis = |k: f64| (used_deviation > 0.0).then_some(mean - k * used_deviation);
    let (b_basis, a_basis) = (basis(k_b), basis(k_a));

    let statistic = (!equal).then(|| anderson_darling(&sorted, mean, deviation));
    let corrected = statistic.map(|a| (1.0 + 4.0 / n - 25.0 / (n * n)) * a);
    // Below four values the correction is negative, the test not defined.
    let significance =
        corrected.filter(|a| *a > 0.0).map(|a| 1.0 / (1.0 + (-0.48 + 0.78 * a.ln() + 4.58 * a).exp()));

    let mut notes = Vec::new();
    if count < MIN_BASIS_COUNT {
        notes.push(DetailNote::VeryFewValues { count });
    } else if count < RECOMMENDED_COUNT {
        notes.push(DetailNote::FewValues { count, recommended: RECOMMENDED_COUNT });
    }
    if equal {
        notes.push(if input.modified_cv { DetailNote::EqualValuesModified } else { DetailNote::EqualValues });
    }
    if significance.is_some_and(|s| s < SIGNIFICANCE) {
        notes.push(DetailNote::NotNormal);
    } else if count < MIN_TEST_COUNT && !equal {
        notes.push(DetailNote::WeakTest { recommended: MIN_TEST_COUNT });
    }
    if [b_basis, a_basis].iter().flatten().any(|value| *value <= 0.0) {
        notes.push(DetailNote::BasisNotPositive);
    }
    notes.push(DetailNote::OneBatch);
    Ok(CouponResult {
        values,
        mean,
        deviation,
        cv,
        used_deviation,
        used_cv,
        k_b,
        k_a,
        b_basis,
        a_basis,
        statistic,
        corrected,
        significance,
        notes,
    })
}

/// Never below the measured one.
pub(super) fn modified_cv(cv: f64) -> f64 {
    if cv < 0.04 {
        0.06
    } else if cv < 0.08 {
        0.5 * cv + 0.04
    } else {
        cv
    }
}

fn anderson_darling(sorted: &[f64], mean: f64, deviation: f64) -> f64 {
    let n = sorted.len();
    let term = |i: usize| {
        let below = cumulative((sorted[i] - mean) / deviation);
        let above = cumulative((mean - sorted[n - 1 - i]) / deviation);
        (2 * i + 1) as f64 * (below.ln() + above.ln())
    };
    -(n as f64) - (0..n).map(term).sum::<f64>() / n as f64
}

/// Distribution function of the standard normal distribution, with full
/// relative accuracy far outside as well.
pub(super) fn cumulative(x: f64) -> f64 {
    let density = (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt();
    let size = x.abs();
    if size < 3.0 {
        // All terms of this series have the same sign.
        let (mut term, mut sum, mut i) = (size, size, 3.0);
        while term > 1.0e-17 * sum {
            term *= size * size / i;
            sum += term;
            i += 2.0;
        }
        return if x < 0.0 { 0.5 - density * sum } else { 0.5 + density * sum };
    }
    // A continued fraction for the tail.
    let fraction = (1..=40).rev().fold(size, |fraction, i| size + f64::from(i) / fraction);
    if x < 0.0 { density / fraction } else { 1.0 - density / fraction }
}

/// The factor k of the one-sided tolerance limit x̄ − k·s of a normal
/// distribution with 95 % confidence, from the noncentral t distribution
/// without an approximation. `n` is at least 3.
pub(super) fn tolerance_factor(n: usize, quantile: f64) -> f64 {
    const STEPS: usize = 2000;
    // The distribution of u = s/σ with n − 1 degrees of freedom. Related to
    // its own sum it needs no gamma function.
    let degrees = (n - 1) as f64;
    let spread = 12.0 / (2.0 * degrees).sqrt();
    let from = (1.0 - spread).max(0.0);
    let step = (1.0 + spread - from) / STEPS as f64;
    let point = |i: usize| {
        let u = from + i as f64 * step;
        let simpson = if i == 0 || i == STEPS { 1.0 } else if i.is_multiple_of(2) { 2.0 } else { 4.0 };
        let weight = simpson * ((degrees - 1.0) * u.ln() - 0.5 * degrees * (u * u - 1.0)).exp();
        (u, if u == 0.0 { 0.0 } else { weight })
    };
    let points: Vec<(f64, f64)> = (0..=STEPS).map(point).collect();
    let wanted = CONFIDENCE * points.iter().map(|(_, weight)| weight).sum::<f64>();
    let root = (n as f64).sqrt();
    // Probability that x̄ − k·s is below the quantile.
    let reached = |k: f64| {
        let sum: f64 = points.iter().map(|(u, weight)| weight * cumulative(root * (k * u - quantile))).sum();
        sum >= wanted
    };
    let (mut low, mut high) = (0.0, 2.0 * quantile);
    while !reached(high) {
        low = high;
        high *= 2.0;
    }
    while high - low > 1.0e-13 * high {
        let middle = 0.5 * (low + high);
        if reached(middle) { high = middle } else { low = middle }
    }
    // The upper bound is on the safe side.
    high
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum StrengthBasis {
    Mean,
    B,
    A,
}

impl StrengthBasis {
    fn key(self) -> &'static str {
        match self {
            StrengthBasis::Mean => "mean",
            StrengthBasis::B => "B",
            StrengthBasis::A => "A",
        }
    }
}

/// How a value of the tests becomes a strength.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct TakeOver {
    /// `r_par_ten`, `r_par_com`, `r_nor_ten`, `r_nor_com`, `r_shear`, `r13`,
    /// `r23` or `r33t`.
    pub strength: String,
    pub basis: StrengthBasis,
    /// Knock-down, greater than 0 and at most 1.
    pub factor: f64,
    /// Name of the series, for the origin.
    pub test_name: String,
    /// Id and name of the new material. The name should say which strength is
    /// reduced and by how much.
    pub id: String,
    pub name: String,
}

/// MPa per unit.
fn unit_factor(unit: &str) -> Option<f64> {
    match unit {
        "MPa" => Some(1.0),
        "GPa" => Some(1000.0),
        "ksi" => Some(6.894757293168361),
        "psi" => Some(0.006894757293168361),
        _ => None,
    }
}

/// The copy of `material` with the tested strength. It replaces the strength
/// instead of reducing the one there is: so the factor counts once, even if
/// the material was reduced before.
pub fn take_over(input: &CouponInput, material: &Material, take: &TakeOver) -> Result<Material, DetailError> {
    let result = evaluate(input)?;
    let to_mpa = unit_factor(&input.unit).ok_or_else(|| DetailError::Unit { unit: input.unit.clone() })?;
    super::allowed("factor", take.factor, take.factor > 0.0 && take.factor <= 1.0)?;
    let value = match take.basis {
        StrengthBasis::Mean => Some(result.mean),
        StrengthBasis::B => result.b_basis,
        StrengthBasis::A => result.a_basis,
    };
    let value = value.ok_or(DetailError::NoBasis)?;
    if !(value > 0.0) {
        return Err(DetailError::BasisNotPositive);
    }
    let strength = value * to_mpa * take.factor;
    let mut copy = material.clone();
    match take.strength.as_str() {
        "r_par_ten" => copy.r_par_ten = strength,
        "r_par_com" => copy.set_r_par_com(strength),
        "r_nor_ten" => copy.r_nor_ten = strength,
        "r_nor_com" => copy.set_r_nor_com(strength),
        "r_shear" => copy.set_r_shear(strength),
        "r13" => _ = copy.additional_values.insert(R13.to_string(), strength),
        "r23" => _ = copy.additional_values.insert(R23.to_string(), strength),
        "r33t" => _ = copy.additional_values.insert(R33T.to_string(), strength),
        _ => return Err(DetailError::Value { field: "strength".to_string() }),
    }
    copy.id = take.id.clone();
    copy.name = take.name.clone();
    // In the words of eLamX, which reads them.
    let factor = java_double(take.factor);
    let source = format!(
        "{}, {} {} {} x {factor}, n = {}{}",
        take.test_name,
        take.basis.key(),
        six_digits(value),
        input.unit,
        result.values.len(),
        if input.modified_cv { ", modified CV" } else { "" },
    );
    let basis = if take.factor == 1.0 { take.basis.key().to_string() } else { format!("{} x {factor}", take.basis.key()) };
    copy.origins = material.valid_origins().filter(|origin| origin.strength != take.strength).cloned().collect();
    copy.origins.push(StrengthOrigin {
        strength: take.strength.clone(),
        value: strength,
        // A semicolon separates the strengths in the file.
        source: source.replace(';', ","),
        basis,
    });
    Ok(copy)
}

/// Java's `%.6g`
fn six_digits(value: f64) -> String {
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if (-4..6).contains(&exponent) {
        format!("{value:.*}", (5 - exponent) as usize)
    } else {
        format!("{mantissa}e{}{:02}", if exponent < 0 { '-' } else { '+' }, exponent.abs())
    }
}
