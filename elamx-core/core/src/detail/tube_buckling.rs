//! Classical buckling loads of a simply supported cylinder by Sanders' shell
//! theory. Reference: eLamX2/Classical_Laminated_Plate_Theory_PressureVessel/
//! src/de/elamx/clt/pressurevessel/TubeBuckling.java
//!
//! For each number of waves n around the tube the displacements are series
//! over the length: u of cos(mπx/L), v and w of sin(mπx/L), each complex with
//! e^(inθ). So the couplings 16 and 26 take part, which make the buckles run
//! at an angle to the axis. In unbalanced laminates they lower the buckling
//! load considerably; without them every pair of waves stands for itself.

use super::DetailError;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Load {
    Axial,
    /// External pressure on the wall.
    Lateral,
    /// External pressure on the end caps as well.
    Hydrostatic,
    /// Shear flow n_xy > 0.
    TorsionPositive,
    TorsionNegative,
}

impl Load {
    fn is_pressure(self) -> bool {
        matches!(self, Load::Lateral | Load::Hydrostatic)
    }

    fn first_wave(self) -> i64 {
        if self.is_pressure() { 2 } else { 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mode {
    /// In N/mm, for external pressure in MPa.
    pub load: f64,
    /// Half waves over the length; of a coupled mode the largest part.
    pub axial: i64,
    /// Waves around the tube.
    pub circumferential: i64,
}

/// Terms of the series over the length.
const TERMS: usize = 40;
/// So many once small buckles turn out to govern.
const FINE_TERMS: usize = 80;

type Block = [[f64; 3]; 3];
/// The strains of u, v and w, each with a share over sin or over cos.
type Strains = [[f64; 3]; 6];

pub(super) struct TubeBuckling<'a> {
    abd: &'a [[f64; 6]; 6],
    r: f64,
    length: f64,
    terms: usize,
    /// Three for each term and the constant one of u: the edges are free to
    /// warp, without it the tube would be too stiff.
    size: usize,
}

/// A symmetric matrix by rows.
struct Square {
    size: usize,
    values: Vec<f64>,
}

impl Square {
    fn new(size: usize) -> Self {
        Square { size, values: vec![0.0; size * size] }
    }

    fn row(&self, i: usize) -> &[f64] {
        &self.values[i * self.size..(i + 1) * self.size]
    }

    fn set(&mut self, i: usize, j: usize, value: f64) {
        self.values[i * self.size + j] = value;
        self.values[j * self.size + i] = value;
    }

    /// Enters a block and its mirror image.
    fn put(&mut self, m: usize, j: usize, f1: f64, b1: &Block, f2: f64, b2: &Block) {
        for p in 0..3 {
            for q in 0..3 {
                self.set(3 * (m - 1) + p, 3 * (j - 1) + q, f1 * b1[p][q] + f2 * b2[p][q]);
            }
        }
    }
}

impl<'a> TubeBuckling<'a> {
    /// `abd` refers to the middle of the wall, z points outwards.
    pub fn new(abd: &'a [[f64; 6]; 6], r: f64, length: f64) -> Self {
        Self::with_terms(abd, r, length, TERMS)
    }

    fn with_terms(abd: &'a [[f64; 6]; 6], r: f64, length: f64, terms: usize) -> Self {
        TubeBuckling { abd, r, length, terms, size: 3 * terms + 1 }
    }

    /// The buckling load with all couplings.
    pub fn critical(&self, load: Load) -> Result<Mode, DetailError> {
        // Small buckles do not depend on the length. A shorter tube shows them
        // with few terms, large ones and column buckling need the whole length.
        let abd = self.abd;
        let a22 = abd[1][1] - abd[0][1] * abd[0][1] / abd[0][0];
        let local = PI * (abd[3][3] * self.r * self.r / a22).sqrt().sqrt();
        let waves = (1.3 * PI * self.r / local).ceil();
        if !waves.is_finite() || !self.length.is_finite() {
            return Err(DetailError::NoBuckling);
        }
        let waves = i64::from(waves.max(8.0) as i32);
        let whole = self.search(load, self.length, waves, None)?.ok_or(DetailError::NoBuckling)?;
        let shorter = 20.0 * local;
        if self.length <= shorter {
            return Ok(whole);
        }
        let Some(small) = self.search(load, shorter, waves, Some(whole))? else { return Ok(whole) };
        // With couplings the buckling load varies with the length, the short
        // tube alone may be some per cent too soft. So for the number of waves
        // found the whole tube counts with more terms, or a long piece of it.
        let fine = Self::with_terms(abd, self.r, self.length, FINE_TERMS);
        let l = self.length.min(2.0 * shorter);
        let mut mode = whole;
        for n in (small.circumferential - 1).max(load.first_wave())..=small.circumferential + 1 {
            mode = fine.lower_mode(load, l, n, Some(mode))?.unwrap_or(mode);
        }
        Ok(mode)
    }

    /// The smallest mode of a tube of the length `l` if it is below `start`.
    fn search(&self, load: Load, l: f64, mut waves: i64, start: Option<Mode>) -> Result<Option<Mode>, DetailError> {
        let abd = self.abd;
        // Half a wave around the tube is never shorter than the wall is thick.
        let limit = waves.max(i64::from((PI * self.r / (12.0 * abd[3][3] / abd[0][0]).sqrt()) as i32));
        let mut best = start;
        let mut found = false;
        // With many waves the load hardly changes from one to the next: search
        // coarsely first, then around the minimum.
        let mut n = load.first_wave();
        while n <= waves {
            if let Some(next) = self.lower_mode(load, l, n, best)? {
                (best, found) = (Some(next), true);
                if n + n / 40 >= waves {
                    waves = (waves + (waves / 2).max(4)).min(limit);
                }
            }
            n += 1 + n / 40;
        }
        let Some(mut best) = best.filter(|_| found) else { return Ok(None) };
        let mut step = best.circumferential / 40;
        while step > 0 {
            let n = best.circumferential;
            for n in [n - step, n + step] {
                best = self.lower_mode(load, l, n, Some(best))?.unwrap_or(best);
            }
            step /= 2;
        }
        Ok(Some(best))
    }

    /// The mode with n waves if its load is below that of `best`.
    fn lower_mode(&self, load: Load, l: f64, n: i64, best: Option<Mode>) -> Result<Option<Mode>, DetailError> {
        let k = self.stiffness(l, n);
        let g = self.geometric(load, l, n);
        let mut work = Square::new(self.size);
        let mut stable = |load: f64| decompose(&k, &g, load, &mut work);
        let mut low = 0.0;
        let mut high;
        if let Some(best) = best {
            if stable(best.load) {
                return Ok(None);
            }
            high = best.load;
        } else {
            high = 0.01 * (self.abd[3][3] * self.abd[1][1]).sqrt() / self.r;
            if load.is_pressure() {
                high /= self.r;
            }
            while stable(high) {
                low = high;
                high *= 4.0;
                if !high.is_finite() {
                    return Ok(None);
                }
            }
        }
        while high - low > 1.0e-9 * high {
            let middle = 0.5 * (low + high);
            if stable(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        if low == 0.0 {
            return Err(DetailError::NoBuckling);
        }
        let half = self.axial_waves(&k, &g, low);
        let axial = if l == self.length { half } else { (half as f64 * self.length / l).round() as i64 };
        Ok(Some(Mode { load: low, axial, circumferential: n }))
    }

    /// Shares over sin and over cos; v is a quarter of a wave ahead.
    fn strains(&self, a: f64, b: f64) -> (Strains, Strains) {
        let r = self.r;
        let zero = [0.0; 3];
        let sin = [[-a, 0.0, 0.0], [0.0, -b, 1.0 / r], zero, [0.0, 0.0, a * a], [0.0, -b / r, b * b], zero];
        let cos = [zero, zero, [b, a, 0.0], zero, zero, [-b / (2.0 * r), 1.5 * a / r, -2.0 * a * b]];
        (sin, cos)
    }

    /// sᵀ·ABD·t
    fn multiply(&self, s: &Strains, t: &Strains) -> Block {
        let mut result = [[0.0; 3]; 3];
        for (si, row) in s.iter().zip(self.abd) {
            for (tj, abd) in t.iter().zip(row) {
                for p in 0..3 {
                    for q in 0..3 {
                        result[p][q] += si[p] * abd * tj[q];
                    }
                }
            }
        }
        result
    }

    fn stiffness(&self, l: f64, n: i64) -> Square {
        let b = n as f64 / self.r;
        let strains: Vec<(Strains, Strains)> = (0..=self.terms).map(|m| self.strains(m as f64 * PI / l, b)).collect();
        let mut k = Square::new(self.size);
        for m in 1..=self.terms {
            let (sin, cos) = &strains[m];
            k.put(m, m, 0.5, &self.multiply(sin, sin), 0.5, &self.multiply(cos, cos));
            for j in (m + 1..=self.terms).step_by(2) {
                // Even terms are turned by a quarter of a wave, so that
                // everything stays real.
                let sign = if m % 2 == 1 { -1.0 } else { 1.0 };
                let (sc, cs) = (self.multiply(sin, &strains[j].1), self.multiply(cos, &strains[j].0));
                k.put(m, j, sign * mixed(m, j), &sc, -sign * mixed(j, m), &cs);
            }
        }
        let last = self.size - 1;
        let constant = &strains[0].1;
        // Without waves around the tube it is a mere displacement.
        let stiffness = if n == 0 { k.row(0)[0] } else { self.multiply(constant, constant)[0][0] };
        k.set(last, last, stiffness);
        for m in (1..=self.terms).step_by(2) {
            let cs = self.multiply(constant, &strains[m].0);
            for (q, value) in cs[0].iter().enumerate() {
                k.set(last, 3 * (m - 1) + q, -mixed(m, 0) * value);
            }
        }
        k
    }

    fn geometric(&self, load: Load, l: f64, n: i64) -> Square {
        let b = n as f64 / self.r;
        let mut g = Square::new(self.size);
        for m in 1..=self.terms {
            let a = m as f64 * PI / l;
            if matches!(load, Load::TorsionPositive | Load::TorsionNegative) {
                for j in (m + 1..=self.terms).step_by(2) {
                    let direction = if load == Load::TorsionPositive { -1.0 } else { 1.0 };
                    let sign = direction * if m % 2 == 1 { -1.0 } else { 1.0 };
                    let other = self.rotations(j as f64 * PI / l, b);
                    g.put(m, j, sign * mixed(j, m), &self.rotations(a, b), -sign * mixed(m, j), &other);
                }
            } else {
                for (p, value) in self.prestress(load, a, n).into_iter().enumerate() {
                    g.set(3 * (m - 1) + p, 3 * (m - 1) + p, 0.5 * value);
                }
            }
        }
        g
    }

    /// Work of the shear flow on v,x·(v,y + w/r) + w,x·(w,y − v/r); it is
    /// symmetric. Without the terms with 1/r it would not hold for few waves
    /// around the tube.
    fn rotations(&self, a: f64, b: f64) -> Block {
        let r = self.r;
        [[0.0; 3], [0.0, a * b, -a / r], [0.0, -a / r, a * b]]
    }

    /// Work of a load other than torsion on the amplitudes of u, v and w.
    fn prestress(&self, load: Load, a: f64, n: i64) -> [f64; 3] {
        if load == Load::Axial {
            return [0.0, a * a, a * a];
        }
        let cap = if load == Load::Hydrostatic { 0.5 * self.r * a * a } else { 0.0 };
        [0.0, cap, cap + (n as f64 * n as f64 - 1.0) / self.r]
    }

    /// Inverse iteration just below the buckling load: the largest term of the
    /// deflection.
    fn axial_waves(&self, k: &Square, g: &Square, load: f64) -> i64 {
        let size = self.size;
        let mut c = Square::new(size);
        if !decompose(k, g, load * (1.0 - 1.0e-6), &mut c) {
            return 1;
        }
        let mut x = vec![1.0f64; size];
        for _ in 0..4 {
            for i in 0..size {
                let row = c.row(i);
                let known: f64 = row[..i].iter().zip(&x).map(|(c, x)| c * x).sum();
                x[i] = (x[i] - known) / row[i];
            }
            for i in (0..size).rev() {
                let known: f64 = (i + 1..size).map(|j| c.row(j)[i] * x[j]).sum();
                x[i] = (x[i] - known) / c.row(i)[i];
            }
            let norm = x.iter().fold(0.0f64, |norm, v| norm.max(v.abs()));
            x.iter_mut().for_each(|v| *v /= norm);
        }
        let mut waves = 1;
        for m in 2..=self.terms {
            if x[3 * m - 1].abs() > x[3 * waves - 1].abs() {
                waves = m;
            }
        }
        waves as i64
    }

    /// The buckling load of single pairs of waves without the couplings 16 and
    /// 26, for comparison only. Not for torsion.
    pub fn uncoupled(&self, load: Load) -> Mode {
        let first = load.first_wave();
        let (mut max_m, mut max_n) = (60, 30);
        let mut best = self.pair(load, 1, first);
        let try_pair = |best: &mut Mode, m: i64, n: i64| {
            let next = self.pair(load, m, n);
            if next.load < best.load {
                *best = next;
            }
        };
        let mut m = 1;
        while m <= max_m {
            let mut n = first;
            while n <= max_n {
                try_pair(&mut best, m, n);
                // With the minimum at the end search on.
                if best.circumferential >= max_n && max_n < 100_000 {
                    max_n *= 2;
                }
                n += 1 + n / 40;
            }
            if best.axial >= max_m && max_m < 100_000 {
                max_m *= 2;
            }
            m += 1 + m / 40;
        }
        let mut step = best.axial.max(best.circumferential) / 40;
        while step > 0 {
            for m in [-step, 0, step] {
                for n in [-step, 0, step] {
                    let (axial, circumferential) = (best.axial + m, best.circumferential + n);
                    try_pair(&mut best, axial.max(1), circumferential.max(first));
                }
            }
            step /= 2;
        }
        best
    }

    fn pair(&self, load: Load, m: i64, n: i64) -> Mode {
        let a = m as f64 * PI / self.length;
        let (sin, cos) = self.strains(a, n as f64 / self.r);
        let (ss, cc) = (self.multiply(&sin, &sin), self.multiply(&cos, &cos));
        let k: Block = std::array::from_fn(|i| std::array::from_fn(|j| ss[i][j] + cc[i][j]));
        let g = self.prestress(load, a, n);
        // The smallest eigenvalue after the elimination of u: 1/λ is the
        // largest one of K⁻¹·G.
        let k11 = k[1][1] - k[1][0] * k[0][1] / k[0][0];
        let k12 = k[1][2] - k[1][0] * k[0][2] / k[0][0];
        let k22 = k[2][2] - k[2][0] * k[0][2] / k[0][0];
        let det = k11 * k22 - k12 * k12;
        let trace = (k22 * g[1] + k11 * g[2]) / det;
        let product = g[1] * g[2] / det;
        let load = 2.0 / (trace + (trace * trace - 4.0 * product).max(0.0).sqrt());
        Mode { load, axial: m, circumferential: n }
    }
}

/// (1/L)·∫ sin(mπx/L)·cos(kπx/L) dx
fn mixed(m: usize, k: usize) -> f64 {
    let (m, k) = (m as f64, k as f64);
    if (m + k) % 2.0 == 0.0 { 0.0 } else { 2.0 * m / (PI * (m * m - k * k)) }
}

/// Cholesky's decomposition of K − load·G into the lower half of `c`. `false`
/// if that is not positive definite: then the tube has buckled.
fn decompose(k: &Square, g: &Square, load: f64, c: &mut Square) -> bool {
    let size = k.size;
    for i in 0..size {
        let (done, rest) = c.values.split_at_mut(i * size);
        let row = &mut rest[..size];
        let (k, g) = (k.row(i), g.row(i));
        for j in 0..i {
            let other = &done[j * size..(j + 1) * size];
            let known: f64 = row[..j].iter().zip(other).map(|(a, b)| a * b).sum();
            row[j] = (k[j] - load * g[j] - known) / other[j];
        }
        let known: f64 = row[..i].iter().map(|v| v * v).sum();
        let pivot = k[i] - load * g[i] - known;
        // Not a number is not stable either.
        if pivot > 0.0 {
            row[i] = pivot.sqrt();
        } else {
            return false;
        }
    }
    true
}
