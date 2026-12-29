//! Ritz shape functions for one plate edge pair, and the integrals over
//! products of them that every plate matrix is made of.
//!
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/Boundary/Boundary.java
//! and Ansatz.java
//!
//! Two families. The polynomials of [`super::legendre`] are what a new
//! analysis uses. The other is the one eLamX always had: Bernoulli beam
//! vibration modes plus a constant c5 that lets them also describe a
//! rigid-body displacement,
//!
//!   X_i(x) = c1 sin(cv x/a) + c2 cos(cv x/a) + c3 sinh(cv x/a) + c4 cosh(cv x/a) + c5
//!
//! A file without a choice was written for these, and is calculated with them.
//!
//! The integrals are formed for the unit interval, by Gauss quadrature with
//! enough points to be exact to rounding; the accessors apply the power of the
//! length that each integrand's derivatives imply.

use super::beam_tables as tbl;
use super::legendre::PiecewiseLegendre;
use super::quadrature::{gauss_rule, legendre};
use serde::{Deserialize, Serialize};

/// The most terms per direction any analysis runs with. What a given family and
/// edge pair allows is [`Ansatz::max_terms`].
pub const MAX_TERMS: usize = 40;

/// Which functions the deflection is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(rename_all = "snake_case")]
pub enum Ansatz {
    /// Vibration modes of the Bernoulli beam with the same edges. The default
    /// where nothing is said, because that is what older files and requests
    /// were made for - not what a new analysis should start with.
    #[default]
    Beam,
    /// Piecewise Legendre polynomials.
    Legendre,
}

impl Ansatz {
    /// Terms a new analysis starts with.
    pub fn default_terms(self) -> usize {
        match self {
            Ansatz::Legendre => 12,
            Ansatz::Beam => 10,
        }
    }

    /// The most terms an input field should offer.
    pub fn max_input_terms(self) -> usize {
        match self {
            Ansatz::Legendre => 30,
            Ansatz::Beam => 20,
        }
    }

    /// The most terms that can be calculated. Beyond them there are no beam
    /// coefficients.
    pub fn max_terms(self, condition: BoundaryCondition) -> usize {
        if self == Ansatz::Beam && condition == BoundaryCondition::SimplyClamped {
            20
        } else {
            MAX_TERMS
        }
    }
}

/// How one edge is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Support {
    Free,
    Simple,
    Clamped,
}

impl Support {
    /// How many of displacement and slope are held at zero.
    pub fn fixed(self) -> usize {
        self as usize
    }
}


/// Edge condition of ONE pair of opposite plate edges. The two letters are the
/// two edges: S = simply supported, C = clamped, F = free.
///
/// The discriminants are eLamX2's combo-box indices (InputPanel.java's
/// `boundary_cond` array) so saved files and this enum agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum BoundaryCondition {
    #[serde(rename = "SS")]
    SimplySimply,
    #[serde(rename = "CC")]
    ClampedClamped,
    #[serde(rename = "CF")]
    ClampedFree,
    #[serde(rename = "FF")]
    FreeFree,
    #[serde(rename = "SC")]
    SimplyClamped,
    #[serde(rename = "SF")]
    SimplyFree,
}

impl BoundaryCondition {
    pub const ALL: [BoundaryCondition; 6] = [
        BoundaryCondition::SimplySimply,
        BoundaryCondition::ClampedClamped,
        BoundaryCondition::ClampedFree,
        BoundaryCondition::FreeFree,
        BoundaryCondition::SimplyClamped,
        BoundaryCondition::SimplyFree,
    ];

    pub fn code(&self) -> &'static str {
        match self {
            BoundaryCondition::SimplySimply => "SS",
            BoundaryCondition::ClampedClamped => "CC",
            BoundaryCondition::ClampedFree => "CF",
            BoundaryCondition::FreeFree => "FF",
            BoundaryCondition::SimplyClamped => "SC",
            BoundaryCondition::SimplyFree => "SF",
        }
    }

    /// The edges at x = 0 and x = a.
    pub(super) fn supports(self) -> (Support, Support) {
        use Support::*;
        match self {
            BoundaryCondition::SimplySimply => (Simple, Simple),
            BoundaryCondition::ClampedClamped => (Clamped, Clamped),
            BoundaryCondition::ClampedFree => (Clamped, Free),
            BoundaryCondition::FreeFree => (Free, Free),
            BoundaryCondition::SimplyClamped => (Simple, Clamped),
            BoundaryCondition::SimplyFree => (Simple, Free),
        }
    }
}

/// The beam modes of one edge pair.
struct BeamModes {
    c1: &'static [f64],
    c2: &'static [f64],
    c5: &'static [f64],
    cv: &'static [f64],
    ix: &'static [f64],
    /// `c3 sinh(t) + c4 cosh(t) = ca exp(t - cv) + cb exp(-t)`. For CC, CF and
    /// FF the hyperbolic functions almost cancel for large t, and their sum
    /// would be nothing but rounding error.
    ca: Vec<f64>,
    cb: Vec<f64>,
}

impl BeamModes {
    fn new(condition: BoundaryCondition) -> Self {
        macro_rules! tables {
            ($c1:ident, $c2:ident, $c3:ident, $c4:ident, $c5:ident, $cv:ident, $ix:ident) => {
                (&tbl::$c1[..], &tbl::$c2[..], &tbl::$c3[..], &tbl::$c4[..], &tbl::$c5[..], &tbl::$cv[..], &tbl::$ix[..])
            };
        }
        let (c1, c2, c3, c4, c5, cv, ix) = match condition {
            BoundaryCondition::SimplySimply => tables!(SS_C1, SS_C2, SS_C3, SS_C4, SS_C5, SS_CV, SS_IX),
            BoundaryCondition::ClampedClamped => tables!(CC_C1, CC_C2, CC_C3, CC_C4, CC_C5, CC_CV, CC_IX),
            BoundaryCondition::ClampedFree => tables!(CF_C1, CF_C2, CF_C3, CF_C4, CF_C5, CF_CV, CF_IX),
            BoundaryCondition::FreeFree => tables!(FF_C1, FF_C2, FF_C3, FF_C4, FF_C5, FF_CV, FF_IX),
            BoundaryCondition::SimplyClamped => tables!(SC_C1, SC_C2, SC_C3, SC_C4, SC_C5, SC_CV, SC_IX),
            BoundaryCondition::SimplyFree => tables!(SF_C1, SF_C2, SF_C3, SF_C4, SF_C5, SF_CV, SF_IX),
        };
        let cb: Vec<f64> = c3.iter().zip(c4).map(|(c3, c4)| (c4 - c3) / 2.0).collect();
        let ca = (0..cv.len())
            .map(|i| {
                if c3[i] * c4[i] >= 0.0 {
                    return (c3[i] + c4[i]) / 2.0 * cv[i].exp();
                }
                // Where c3 and c4 almost cancel, their 16 digits are not enough
                // for this coefficient. It follows from the integral over the
                // function, which was calculated with more.
                ((ix[i] - c5[i]) * cv[i] - c1[i] * (1.0 - cv[i].cos()) - c2[i] * cv[i].sin()) / (1.0 - (-cv[i]).exp())
                    - cb[i]
            })
            .collect();
        BeamModes { c1, c2, c5, cv, ix, ca, cb }
    }

    /// The derivative of order 0 to 2 of mode `i` at `s` (0 to 1).
    fn value(&self, i: usize, s: f64, derivative: usize) -> f64 {
        let cv = self.cv[i];
        let t = cv * s;
        let (sin, cos) = t.sin_cos();
        let growing = if self.ca[i] == 0.0 { 0.0 } else { self.ca[i] * (t - cv).exp() };
        let decaying = if self.cb[i] == 0.0 { 0.0 } else { self.cb[i] * (-t).exp() };
        match derivative {
            0 => self.c1[i] * sin + self.c2[i] * cos + growing + decaying + self.c5[i],
            1 => (self.c1[i] * cos - self.c2[i] * sin + growing - decaying) * cv,
            _ => (-self.c1[i] * sin - self.c2[i] * cos + growing + decaying) * cv * cv,
        }
    }
}

enum Functions {
    Beam(BeamModes),
    Legendre(PiecewiseLegendre),
}

/// Shape functions and integrals for one edge pair of length `a`.
pub struct Boundary {
    a: f64,
    terms: usize,
    functions: Functions,
    parities: Vec<i8>,
    ix: Vec<f64>,
    integrals: Integrals,
}

/// The integrals over the unit interval, `terms` rows of `terms`: row i,
/// column p for the product of a derivative of X_i with one of X_p.
#[derive(Default)]
struct Integrals {
    ixx: Vec<f64>,
    ixdx: Vec<f64>,
    ixdx2: Vec<f64>,
    idxdx: Vec<f64>,
    idxdx2: Vec<f64>,
    idx2dx2: Vec<f64>,
}

/// One product of derivatives: the matrix `x[i * terms + p]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    /// X_i X_p
    XX,
    /// X_i X_p'
    XDx,
    /// X_i X_p''
    XDx2,
    /// X_i' X_p'
    DxDx,
    /// X_i' X_p''
    DxDx2,
    /// X_i'' X_p''
    Dx2Dx2,
}

impl Boundary {
    /// Beam modes. `terms` must not exceed [`Ansatz::max_terms`].
    pub fn new(condition: BoundaryCondition, length: f64, terms: usize) -> Self {
        let modes = BeamModes::new(condition);
        // Both kinds of functions oscillate or decay with cv, so a product
        // with at most 2 cv - over half the interval's length per unit.
        let (points, weights) = gauss_rule((modes.cv[terms - 1] / 2.0) as usize + 26);
        let mut samples = Samples::new(terms, points.len());
        for i in 0..terms {
            for (q, x) in points.iter().enumerate() {
                for d in 0..3 {
                    samples.at(i, d)[q] = modes.value(i, 0.5 * (x + 1.0), d);
                }
            }
        }
        // The modes of equally held ends are even and odd in turn. Free ends
        // have two functions among them that are no modes, and one is neither.
        let alternating = matches!(condition, BoundaryCondition::SimplySimply | BoundaryCondition::ClampedClamped);
        let parities: Vec<i8> =
            (0..terms).map(|i| if !alternating { 0 } else if i % 2 == 0 { 1 } else { -1 }).collect();
        let mut integrals = Integrals::zeros(terms);
        let active: Vec<usize> = (0..terms).collect();
        integrals.add(&samples, &active, &weights, 0.5, &parities);
        integrals.finish();
        Boundary {
            a: length,
            terms,
            parities,
            ix: modes.ix[..terms].to_vec(),
            integrals,
            functions: Functions::Beam(modes),
        }
    }

    /// Polynomials on the sections given by `interior` - see
    /// [`super::legendre`].
    pub(super) fn legendre(
        condition: BoundaryCondition,
        length: f64,
        terms: usize,
        interior: &[f64],
        edge_sections: bool,
    ) -> Self {
        let functions = PiecewiseLegendre::new(condition, terms, interior, edge_sections);
        let max_degree = functions.functions.iter().flatten().map(|piece| piece.degree + 2).max().unwrap_or(0).max(3);
        let (points, weights) = gauss_rule(max_degree + 1);
        let polynomials: Vec<Vec<f64>> = points
            .iter()
            .map(|x| {
                let mut p = vec![0.0; max_degree + 1];
                legendre(*x, &mut p);
                p
            })
            .collect();
        let mut ix = vec![0.0; terms];
        let mut integrals = Integrals::zeros(terms);
        let mut samples = Samples::new(terms, points.len());
        for section in 0..functions.limits.len() - 1 {
            let h = 0.5 * (functions.limits[section + 1] - functions.limits[section]);
            let mut active = Vec::with_capacity(terms);
            for (i, pieces) in functions.functions.iter().enumerate() {
                let mut found = false;
                for piece in pieces.iter().filter(|piece| piece.section == section) {
                    for d in 0..3 {
                        let row = samples.at(active.len(), d);
                        for (q, x) in points.iter().enumerate() {
                            let value = piece.evaluate(*x, &polynomials[q], d) / h.powi(d as i32);
                            row[q] = if found { row[q] + value } else { value };
                        }
                    }
                    found = true;
                }
                if found {
                    active.push(i);
                }
            }
            for (s, &i) in active.iter().enumerate() {
                ix[i] += h * samples.at(s, 0).iter().zip(&weights).map(|(f, w)| f * w).sum::<f64>();
            }
            integrals.add(&samples, &active, &weights, h, &functions.parities);
        }
        integrals.finish();
        Boundary {
            a: length,
            terms,
            parities: functions.parities.clone(),
            ix,
            integrals,
            functions: Functions::Legendre(functions),
        }
    }

    pub fn length(&self) -> f64 {
        self.a
    }

    pub fn terms(&self) -> usize {
        self.terms
    }

    /// Symmetry of function `i` about the middle: 1 even, -1 odd, 0 neither or
    /// not known.
    pub fn parity(&self, i: usize) -> i8 {
        self.parities[i]
    }

    fn value(&self, i: usize, x: f64, derivative: usize) -> f64 {
        let s = x / self.a;
        match &self.functions {
            Functions::Beam(modes) => modes.value(i, s, derivative),
            Functions::Legendre(functions) => functions.value(i, s, derivative),
        }
    }

    /// Shape function X_i(x).
    pub fn wx(&self, i: usize, x: f64) -> f64 {
        self.value(i, x, 0)
    }

    /// First derivative dX_i/dx.
    pub fn wdx(&self, i: usize, x: f64) -> f64 {
        self.value(i, x, 1) / self.a
    }

    /// Second derivative d2X_i/dx2. This is what the plate curvatures are built
    /// from, and through them every layer strain, layer stress and reserve
    /// factor the deformation module reports. On the limit of two polynomial
    /// sections, where it may jump, the value of the left one.
    pub fn wdx2(&self, i: usize, x: f64) -> f64 {
        self.value(i, x, 2) / (self.a * self.a)
    }

    /// Integral over the full edge of X_i.
    pub fn ix(&self, i: usize) -> f64 {
        self.ix[i] * self.a
    }

    /// The matrix of one product of derivatives, `terms` x `terms`, row i and
    /// column p, for the actual length.
    pub fn integrals(&self, product: Product) -> Vec<f64> {
        let (values, power) = match product {
            Product::XX => (&self.integrals.ixx, 1),
            Product::XDx => (&self.integrals.ixdx, 0),
            Product::XDx2 => (&self.integrals.ixdx2, -1),
            Product::DxDx => (&self.integrals.idxdx, -1),
            Product::DxDx2 => (&self.integrals.idxdx2, -2),
            Product::Dx2Dx2 => (&self.integrals.idx2dx2, -3),
        };
        let factor = self.a.powi(power);
        values.iter().map(|v| v * factor).collect()
    }
}

/// Function values at the quadrature points: `[function][derivative][point]`.
struct Samples {
    points: usize,
    data: Vec<f64>,
}

impl Samples {
    fn new(functions: usize, points: usize) -> Self {
        Samples { points, data: vec![0.0; 3 * functions * points] }
    }

    fn at(&mut self, i: usize, derivative: usize) -> &mut [f64] {
        let from = (3 * i + derivative) * self.points;
        &mut self.data[from..from + self.points]
    }

    fn get(&self, i: usize, derivative: usize) -> &[f64] {
        let from = (3 * i + derivative) * self.points;
        &self.data[from..from + self.points]
    }
}

impl Integrals {
    fn zeros(terms: usize) -> Self {
        let zeros = || vec![0.0; terms * terms];
        Integrals { ixx: zeros(), ixdx: zeros(), ixdx2: zeros(), idxdx: zeros(), idxdx2: zeros(), idx2dx2: zeros() }
    }

    /// Adds the integrals over one section of half length `h`. `active` names
    /// the function behind each row of samples.
    fn add(&mut self, samples: &Samples, active: &[usize], weights: &[f64], h: f64, parities: &[i8]) {
        use crate::mathtools::dense::dot;
        let terms = parities.len();
        let mut weighted = [vec![0.0; weights.len()], vec![0.0; weights.len()], vec![0.0; weights.len()]];
        for (s, &i) in active.iter().enumerate() {
            for (d, row) in weighted.iter_mut().enumerate() {
                for ((g, f), w) in row.iter_mut().zip(samples.get(s, d)).zip(weights) {
                    *g = h * w * f;
                }
            }
            for (t, &p) in active.iter().enumerate() {
                let at = i * terms + p;
                // Even times odd integrates to zero, and each derivative turns
                // one into the other.
                let product = parities[i] * parities[p];
                if product >= 0 {
                    self.ixdx2[at] += dot(&weighted[0], samples.get(t, 2));
                    if p <= i {
                        self.ixx[at] += dot(&weighted[0], samples.get(t, 0));
                        self.idxdx[at] += dot(&weighted[1], samples.get(t, 1));
                        self.idx2dx2[at] += dot(&weighted[2], samples.get(t, 2));
                    }
                }
                if product <= 0 {
                    self.ixdx[at] += dot(&weighted[0], samples.get(t, 1));
                    self.idxdx2[at] += dot(&weighted[1], samples.get(t, 2));
                }
            }
        }
    }

    /// Fills the upper halves and turns rounding errors into zeros. Most of the
    /// integrals ARE zero, because the functions are orthogonal, and with real
    /// zeros the solver can skip many steps.
    fn finish(&mut self) {
        let terms = (self.ixx.len() as f64).sqrt() as usize;
        let norms: Vec<Vec<f64>> = [&self.ixx, &self.idxdx, &self.idx2dx2]
            .iter()
            .map(|m| (0..terms).map(|i| m[i * terms + i].sqrt()).collect())
            .collect();
        for (matrix, left, right) in [
            (&mut self.ixx, 0, 0),
            (&mut self.ixdx, 0, 1),
            (&mut self.ixdx2, 0, 2),
            (&mut self.idxdx, 1, 1),
            (&mut self.idxdx2, 1, 2),
            (&mut self.idx2dx2, 2, 2),
        ] {
            for i in 0..terms {
                for p in 0..terms {
                    if matrix[i * terms + p].abs() < 1.0e-14 * norms[left][i] * norms[right][p] {
                        matrix[i * terms + p] = 0.0;
                    }
                }
            }
        }
        for matrix in [&mut self.ixx, &mut self.idxdx, &mut self.idx2dx2] {
            for i in 0..terms {
                for p in 0..i {
                    matrix[p * terms + i] = matrix[i * terms + p];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::boundary_tables as java;
    use super::*;

    const PI: f64 = std::f64::consts::PI;

    /// Where cv/a is the natural size of a derivative.
    fn wave_number(b: &Boundary, i: usize) -> f64 {
        match &b.functions {
            Functions::Beam(modes) => modes.cv[i] / b.a,
            Functions::Legendre(_) => unreachable!("only for beam modes"),
        }
    }

    fn amplitude(b: &Boundary, i: usize) -> f64 {
        (0..=37).map(|s| b.wx(i, b.a * s as f64 / 37.0).abs()).fold(1e-12f64, f64::max)
    }

    /// Every integral of the original's tables, which were calculated with a
    /// hundred digits, against the quadrature.
    #[test]
    fn the_quadrature_agrees_with_the_tables_of_the_original() {
        use BoundaryCondition::*;
        type Table = [[f64; 20]; 20];
        let tables: [(BoundaryCondition, [&Table; 6]); 6] = [
            (SimplySimply, [&java::SS_IXX, &java::SS_IXDX, &java::SS_IXDX2, &java::SS_IDXDX, &java::SS_IDXDX2, &java::SS_IDX2DX2]),
            (ClampedClamped, [&java::CC_IXX, &java::CC_IXDX, &java::CC_IXDX2, &java::CC_IDXDX, &java::CC_IDXDX2, &java::CC_IDX2DX2]),
            (ClampedFree, [&java::CF_IXX, &java::CF_IXDX, &java::CF_IXDX2, &java::CF_IDXDX, &java::CF_IDXDX2, &java::CF_IDX2DX2]),
            (FreeFree, [&java::FF_IXX, &java::FF_IXDX, &java::FF_IXDX2, &java::FF_IDXDX, &java::FF_IDXDX2, &java::FF_IDX2DX2]),
            (SimplyClamped, [&java::SC_IXX, &java::SC_IXDX, &java::SC_IXDX2, &java::SC_IDXDX, &java::SC_IDXDX2, &java::SC_IDX2DX2]),
            (SimplyFree, [&java::SF_IXX, &java::SF_IXDX, &java::SF_IXDX2, &java::SF_IDXDX, &java::SF_IDXDX2, &java::SF_IDX2DX2]),
        ];
        let products = [Product::XX, Product::XDx, Product::XDx2, Product::DxDx, Product::DxDx2, Product::Dx2Dx2];
        for (condition, expected) in tables {
            let b = Boundary::new(condition, 1.0, 20);
            let norm = |table: &Table, i: usize| table[i][i].sqrt();
            let sizes = [expected[0], expected[3], expected[5]];
            for (product, table) in products.iter().zip(expected) {
                let (left, right) = match product {
                    Product::XX => (0, 0),
                    Product::XDx => (0, 1),
                    Product::XDx2 => (0, 2),
                    Product::DxDx => (1, 1),
                    Product::DxDx2 => (1, 2),
                    Product::Dx2Dx2 => (2, 2),
                };
                let got = b.integrals(*product);
                for i in 0..20 {
                    for p in 0..20 {
                        let size = norm(sizes[left], i) * norm(sizes[right], p);
                        let difference = (got[i * 20 + p] - table[i][p]).abs();
                        assert!(
                            difference <= 1e-13 * size,
                            "{} {product:?}[{i}][{p}]: {} vs {}",
                            condition.code(),
                            got[i * 20 + p],
                            table[i][p]
                        );
                    }
                }
            }
        }
    }

    /// Every supported edge must show zero displacement, a clamped one zero
    /// slope as well - for all forty terms. The hyperbolic form of the modes
    /// lost this from about the tenth term on.
    #[test]
    fn functions_honour_their_edges_at_every_term() {
        let a = 1.7;
        for bc in BoundaryCondition::ALL {
            let code = bc.code().as_bytes();
            let terms = Ansatz::Beam.max_terms(bc);
            let beam = Boundary::new(bc, a, terms);
            for i in 0..terms {
                let k = wave_number(&beam, i);
                for (edge, x) in [(code[0], 0.0), (code[1], a)] {
                    let context = format!("{} at {x}, term {i}", bc.code());
                    if edge != b'F' {
                        assert!(beam.wx(i, x).abs() < 1e-12, "{context}: w");
                    }
                    if edge == b'C' {
                        assert!(beam.wdx(i, x).abs() < 1e-12 * k, "{context}: slope");
                    }
                    if edge == b'S' {
                        assert!(beam.wdx2(i, x).abs() < 1e-11 * k * k, "{context}: curvature");
                    }
                }
            }
            for sections in [&[][..], &[0.3], &[0.25, 0.75]] {
                let b = Boundary::legendre(bc, a, 40, sections, false);
                for i in 0..40 {
                    let size = amplitude(&b, i);
                    for (edge, x) in [(code[0], 0.0), (code[1], a)] {
                        if edge != b'F' {
                            assert!(b.wx(i, x).abs() < 1e-12 * size, "{} {sections:?} w({x}) {i}", bc.code());
                        }
                        if edge == b'C' {
                            assert!(b.wdx(i, x).abs() < 1e-10 * size, "{} {sections:?} w'({x}) {i}", bc.code());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn simply_supported_beam_modes_are_sine_half_waves() {
        let a = 2.0;
        let b = Boundary::new(BoundaryCondition::SimplySimply, a, 20);
        for i in 0..20 {
            let k = (i + 1) as f64 * PI / a;
            for step in 0..=10 {
                let x = a * step as f64 / 10.0;
                assert!((b.wx(i, x) - (k * x).sin()).abs() < 1e-12);
                assert!((b.wdx(i, x) - k * (k * x).cos()).abs() < 1e-10);
                assert!((b.wdx2(i, x) + k * k * (k * x).sin()).abs() < 1e-9);
            }
        }
    }

    /// The derivatives must belong to the same function `wx` evaluates, for
    /// both families, across the limits of sections as well.
    #[test]
    fn derivatives_agree_with_difference_quotients() {
        let a = 1.3;
        let h = 1e-4 * a;
        for bc in BoundaryCondition::ALL {
            for b in [
                Boundary::new(bc, a, 10),
                Boundary::legendre(bc, a, 10, &[], false),
                Boundary::legendre(bc, a, 14, &[0.31, 0.62], false),
                Boundary::legendre(bc, a, 14, &[0.02, 0.98], true),
            ] {
                for i in 0..b.terms() {
                    let size = amplitude(&b, i) * (40.0 / a);
                    for step in 1..10 {
                        let x = a * step as f64 / 10.0;
                        let d1 = (b.wx(i, x + h) - b.wx(i, x - h)) / (2.0 * h);
                        let d2 = (b.wdx(i, x + h) - b.wdx(i, x - h)) / (2.0 * h);
                        assert!((b.wdx(i, x) - d1).abs() < 1e-4 * size, "{} wdx term {i} at {x}", bc.code());
                        assert!((b.wdx2(i, x) - d2).abs() < 1e-4 * size * (40.0 / a), "{} wdx2 term {i} at {x}", bc.code());
                    }
                }
            }
        }
    }

    /// The integrals of the polynomials against a plain sum over many points.
    #[test]
    fn integrals_of_the_polynomials_match_a_fine_sum() {
        let a = 1.6;
        let steps = 4000;
        for bc in BoundaryCondition::ALL {
            let b = Boundary::legendre(bc, a, 12, &[0.25, 0.75], false);
            let ixx = b.integrals(Product::XX);
            let ixdx = b.integrals(Product::XDx);
            let idxdx = b.integrals(Product::DxDx);
            for i in 0..12 {
                for p in 0..12 {
                    let mut sums = [0.0; 3];
                    for step in 0..steps {
                        let x = a * (step as f64 + 0.5) / steps as f64;
                        let dx = a / steps as f64;
                        sums[0] += dx * b.wx(i, x) * b.wx(p, x);
                        sums[1] += dx * b.wx(i, x) * b.wdx(p, x);
                        sums[2] += dx * b.wdx(i, x) * b.wdx(p, x);
                    }
                    let size = |m: &[f64], i: usize| m[i * 12 + i].sqrt();
                    let at = i * 12 + p;
                    assert!((ixx[at] - sums[0]).abs() < 1e-4 * size(&ixx, i) * size(&ixx, p));
                    assert!((ixdx[at] - sums[1]).abs() < 1e-4 * size(&ixx, i) * size(&idxdx, p));
                    assert!((idxdx[at] - sums[2]).abs() < 1e-4 * size(&idxdx, i) * size(&idxdx, p));
                }
            }
        }
    }

    /// The parity each function claims is what the block solver relies on.
    #[test]
    fn parities_are_what_the_functions_do() {
        for bc in BoundaryCondition::ALL {
            for b in [
                Boundary::new(bc, 1.0, 20),
                Boundary::legendre(bc, 1.0, 15, &[], false),
                Boundary::legendre(bc, 1.0, 15, &[0.2, 0.8], true),
            ] {
                for i in 0..b.terms() {
                    let parity = f64::from(b.parity(i));
                    if parity != 0.0 {
                        for x in [0.03, 0.21, 0.4] {
                            let difference = b.wx(i, x) - parity * b.wx(i, 1.0 - x);
                            assert!(difference.abs() < 1e-11 * amplitude(&b, i), "{} term {i}", bc.code());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn integral_scaling_follows_edge_length() {
        let one = Boundary::new(BoundaryCondition::ClampedClamped, 1.0, 2);
        let two = Boundary::new(BoundaryCondition::ClampedClamped, 2.0, 2);
        for (product, at, factor) in [
            (Product::XX, 0, 2.0),
            (Product::XDx, 1, 1.0),
            (Product::XDx2, 0, 0.5),
            (Product::DxDx, 0, 0.5),
            (Product::DxDx2, 1, 0.25),
            (Product::Dx2Dx2, 0, 0.125),
        ] {
            let (x, y) = (one.integrals(product)[at], two.integrals(product)[at]);
            assert_ne!(x, 0.0);
            assert!((y / x - factor).abs() < 1e-12, "{product:?}");
        }
    }
}
