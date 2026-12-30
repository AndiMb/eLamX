//! Piecewise polynomials as shape functions.
//!
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/Boundary/Boundary_Legendre.java
//!
//! The second derivatives of most functions are Legendre polynomials P_k,
//! k >= 2,
//!
//! ```text
//! f = P_(k+2)/((2k+1)(2k+3)) - 2 P_k/((2k-1)(2k+3)) + P_(k-2)/((2k+1)(2k-1)),
//! ```
//!
//! so that f and f' vanish at both ends. Cubics beside them satisfy only the
//! edge conditions for displacement and slope; the ones for moments and shear
//! forces follow from the minimum of the energy. The beam modes prescribe them
//! instead, and prescribe the wrong ones as soon as the plate has D16 or D26 -
//! which is why their series converges so slowly there.
//!
//! At a stiffener the plate's moment and shear force jump. The span can
//! therefore be cut into sections, across which displacement and slope are
//! continuous (Hermite polynomials) and higher derivatives are free.

use super::boundary::{BoundaryCondition, Support};
use super::quadrature::legendre;

const SYMMETRY_TOLERANCE: f64 = 1.0e-9;

/// One function's part in one section, with x from -1 to 1.
#[derive(Debug, Clone, Copy)]
pub(super) struct Piece {
    pub section: usize,
    /// Coefficients of a cubic in x.
    cubic: [f64; 4],
    /// Degree k of the polynomial above, 0 for none.
    pub degree: usize,
    factor: f64,
}

impl Piece {
    /// The part mirrored at the middle of the span.
    fn mirrored(&self, sections: usize, sign: f64) -> Piece {
        let c = self.cubic;
        Piece {
            section: sections - 1 - self.section,
            cubic: [sign * c[0], -sign * c[1], sign * c[2], -sign * c[3]],
            degree: self.degree,
            factor: if self.degree.is_multiple_of(2) { sign * self.factor } else { -sign * self.factor },
        }
    }

    /// The derivative of order 0 to 2 at x, from the Legendre polynomials `p`
    /// there up to degree `self.degree + 2`.
    pub fn evaluate(&self, x: f64, p: &[f64], derivative: usize) -> f64 {
        let c = &self.cubic;
        let value = match derivative {
            0 => c[0] + x * (c[1] + x * (c[2] + x * c[3])),
            1 => c[1] + x * (2.0 * c[2] + x * 3.0 * c[3]),
            _ => 2.0 * c[2] + 6.0 * c[3] * x,
        };
        if self.degree == 0 {
            return value;
        }
        let k = self.degree;
        let f = k as f64;
        value
            + self.factor
                * match derivative {
                    0 => {
                        p[k + 2] / ((2.0 * f + 1.0) * (2.0 * f + 3.0))
                            - 2.0 * p[k] / ((2.0 * f - 1.0) * (2.0 * f + 3.0))
                            + p[k - 2] / ((2.0 * f + 1.0) * (2.0 * f - 1.0))
                    }
                    1 => (p[k + 1] - p[k - 1]) / (2.0 * f + 1.0),
                    _ => p[k],
                }
    }
}

/// The functions of one direction, on the span 0 to 1.
#[derive(Debug, Clone)]
pub(super) struct PiecewiseLegendre {
    /// Section limits from 0 to 1.
    pub limits: Vec<f64>,
    pub functions: Vec<Vec<Piece>>,
    /// 1 even about the middle, -1 odd, 0 neither.
    pub parities: Vec<i8>,
}

/// Terms the transitions between sections and the edges need.
fn node_terms(condition: BoundaryCondition, sections: usize) -> usize {
    let (first, last) = condition.supports();
    2 * (sections + 1) - first.fixed() - last.fixed()
}

/// Number of terms from which on the sections are worth it: at least one
/// function per section beside those at the limits.
pub(super) fn min_terms(condition: BoundaryCondition, sections: usize) -> usize {
    node_terms(condition, sections) + sections
}

impl PiecewiseLegendre {
    /// `interior`: section limits inside the span, ascending, 0 to 1.
    /// `edge_sections`: the first and last section are narrow and get no
    /// higher polynomials. The caller has checked [`min_terms`].
    pub fn new(condition: BoundaryCondition, terms: usize, interior: &[f64], edge_sections: bool) -> Self {
        let ends = condition.supports();
        let sections = interior.len() + 1;
        assert!(sections == 1 || terms >= node_terms(condition, sections), "too few terms for the sections");
        let mut limits = vec![0.0];
        limits.extend_from_slice(interior);
        limits.push(1.0);
        let symmetric = ends.0 == ends.1
            && (0..=sections).all(|i| (limits[i] + limits[sections - i] - 1.0).abs() < SYMMETRY_TOLERANCE);
        if symmetric {
            for i in 0..=sections / 2 {
                limits[i] = 0.5 * (limits[i] + 1.0 - limits[sections - i]);
                limits[sections - i] = 1.0 - limits[i];
            }
        }

        let mut builder = Builder { limits, symmetric, functions: Vec::new(), parities: Vec::new() };
        if sections == 1 {
            builder.add_cubics(ends);
        } else {
            builder.add_nodes(ends);
        }
        let nodes = builder.functions.len();
        builder.add_bubbles(terms, edge_sections);
        // Even and odd functions come in pairs, one of them can be too many.
        builder.functions.truncate(terms);
        builder.parities.truncate(terms);
        if sections > 1 {
            // The functions at the limits couple with almost all others; at the
            // end they disturb the factorisation least.
            builder.functions.rotate_left(nodes);
            builder.parities.rotate_left(nodes);
        }
        PiecewiseLegendre { limits: builder.limits, functions: builder.functions, parities: builder.parities }
    }

    /// The derivative of order 0 to 2 of function `i` at `s` (0 to 1) with
    /// respect to s. On a limit the section to the left counts.
    pub fn value(&self, i: usize, s: f64, derivative: usize) -> f64 {
        let last = self.limits.len() - 2;
        let mut section = 0;
        while section < last && s > self.limits[section + 1] {
            section += 1;
        }
        let h = 0.5 * (self.limits[section + 1] - self.limits[section]);
        let x = (s - self.limits[section]) / h - 1.0;
        let mut p = [0.0; super::boundary::MAX_TERMS + 5];
        let mut value = 0.0;
        for piece in self.functions[i].iter().filter(|piece| piece.section == section) {
            legendre(x, &mut p[..piece.degree + 3]);
            value += piece.evaluate(x, &p, derivative);
        }
        value / h.powi(derivative as i32)
    }
}

struct Builder {
    limits: Vec<f64>,
    symmetric: bool,
    functions: Vec<Vec<Piece>>,
    parities: Vec<i8>,
}

impl Builder {
    fn sections(&self) -> usize {
        self.limits.len() - 1
    }

    /// One section: polynomials up to degree three, even and odd in turn.
    fn add_cubics(&mut self, ends: (Support, Support)) {
        use Support::*;
        let cubics: &[[f64; 4]] = match ends {
            (Simple, Simple) => &[[1.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, -1.0]],
            (Clamped, Clamped) => &[],
            (Clamped, Free) => &[[1.0, 2.0, 1.0, 0.0], [2.0, 3.0, 0.0, -1.0]],
            (Free, Free) => &[
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [-1.0 / 3.0, 0.0, 1.0, 0.0],
                [0.0, -0.6, 0.0, 1.0],
            ],
            (Simple, Clamped) => &[[1.0, -1.0, -1.0, 1.0]],
            _ => &[[1.0, 1.0, 0.0, 0.0], [1.0, 2.0, 1.0, 0.0], [1.0, 3.0, 3.0, 1.0]],
        };
        for (i, &cubic) in cubics.iter().enumerate() {
            self.functions.push(vec![Piece { section: 0, cubic, degree: 0, factor: 0.0 }]);
            self.parities.push(if ends.0 != ends.1 {
                0
            } else if i % 2 == 0 {
                1
            } else {
                -1
            });
        }
    }

    /// Several sections: displacement and slope at every limit, where free.
    fn add_nodes(&mut self, ends: (Support, Support)) {
        let sections = self.sections();
        for node in 0..=(if self.symmetric { sections / 2 } else { sections }) {
            let fixed = if node == 0 {
                ends.0.fixed()
            } else if node == sections {
                ends.1.fixed()
            } else {
                0
            };
            for kind in fixed..2 {
                let mut pieces = Vec::with_capacity(4);
                if node > 0 {
                    let h = 0.5 * (self.limits[node] - self.limits[node - 1]);
                    let cubic = if kind == 0 {
                        [0.5, 0.75, 0.0, -0.25]
                    } else {
                        [-0.25 * h, -0.25 * h, 0.25 * h, 0.25 * h]
                    };
                    pieces.push(Piece { section: node - 1, cubic, degree: 0, factor: 0.0 });
                }
                if node < sections {
                    let h = 0.5 * (self.limits[node + 1] - self.limits[node]);
                    let cubic = if kind == 0 {
                        [0.5, -0.75, 0.0, 0.25]
                    } else {
                        [0.25 * h, -0.25 * h, -0.25 * h, 0.25 * h]
                    };
                    pieces.push(Piece { section: node, cubic, degree: 0, factor: 0.0 });
                }
                self.add(pieces, 2 * node == sections, if kind == 0 { 1 } else { -1 });
            }
        }
    }

    /// Adds functions up to `terms`; the longest sections get the most.
    fn add_bubbles(&mut self, terms: usize, edge_sections: bool) {
        let sections = self.sections();
        let first = usize::from(edge_sections);
        let last = if self.symmetric { (sections - 1) / 2 } else { sections - 1 - first };
        let mut count = vec![0usize; sections];
        while self.functions.len() < terms {
            let share = |section: usize| {
                (self.limits[section + 1] - self.limits[section]) / (count[section] + 1) as f64
            };
            let mut section = first;
            for i in first + 1..=last {
                if share(i) > share(section) * (1.0 + SYMMETRY_TOLERANCE) {
                    section = i;
                }
            }
            let degree = 2 + count[section];
            // The integral over the square of the second derivative is 1.
            let factor = (degree as f64 + 0.5).sqrt()
                * (0.5 * (self.limits[section + 1] - self.limits[section])).powf(1.5);
            count[section] += 1;
            self.add(
                vec![Piece { section, cubic: [0.0; 4], degree, factor }],
                2 * section == sections - 1,
                if degree.is_multiple_of(2) { 1 } else { -1 },
            );
        }
    }

    /// With symmetric sections one function and its mirror image give an even
    /// and an odd one.
    fn add(&mut self, pieces: Vec<Piece>, centred: bool, own_parity: i8) {
        if !self.symmetric || centred {
            self.functions.push(pieces);
            self.parities.push(if self.symmetric { own_parity } else { 0 });
            return;
        }
        for parity in [1i8, -1] {
            let mut both = pieces.clone();
            both.extend(pieces.iter().map(|piece| piece.mirrored(self.sections(), f64::from(parity))));
            self.functions.push(both);
            self.parities.push(parity);
        }
    }
}
