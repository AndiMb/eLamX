//! Generalised symmetric eigenvalue solvers for the plate Ritz problems.
//!
//! Reference: eLamX2/MathTools/src/de/elamx/mathtools/MatrixTools.java,
//! getEigenValues and getSmallestPositiveEigenValue
//!
//! Both solve `(K + lambda Kg) x = 0` for a symmetric positive-definite K. The
//! full solver reduces it with the Cholesky factor of K to one symmetric
//! matrix, brings that to tridiagonal form with Householder reflections and
//! solves it with the implicit QL method (Golub, Van Loan: Matrix Computations,
//! chapter 8.3). The other one finds only the smallest positive eigenvalue with
//! the Lanczos method, which is what an optimiser or a check with twice the
//! terms needs and costs a fraction.
//!
//! Until eLamX 3.0 this was a Jacobi iteration that stopped at an ABSOLUTE
//! change of 1e-10. For a vibration problem, whose eigenvalues of the reduced
//! matrix are themselves of that size, it stopped far too early and returned
//! frequencies 20 % off.

use super::dense::{add_scaled, dot, scale, SquareMatrix};

/// A generalised eigenvalue problem that turned out not to be solvable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EigenError {
    /// The Cholesky factorisation hit a non-positive pivot, i.e. the stiffness
    /// matrix is not positive definite. In the plate modules this is the
    /// symptom of a degenerate configuration (zero-thickness laminate, a plate
    /// edge of length zero, an all-free edge pair leaving rigid-body motion).
    NotPositiveDefinite { index: usize },
    /// The reduced matrix holds a NaN or an infinity: numbers so large or so
    /// small that their products leave the range of a double.
    NotFinite,
    /// The iteration did not settle.
    NoConvergence,
}

impl std::fmt::Display for EigenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EigenError::NotPositiveDefinite { index } => write!(
                f,
                "stiffness matrix is not positive definite (leading minor {index} is non-positive)"
            ),
            EigenError::NotFinite => write!(
                f,
                "the matrices contain numbers outside the range that can be calculated with"
            ),
            EigenError::NoConvergence => write!(f, "the eigenvalue iteration did not converge"),
        }
    }
}

impl std::error::Error for EigenError {}

#[derive(Debug, Clone, PartialEq)]
pub struct EigenSolution {
    /// Eigenvalues, ordered by ascending magnitude (the solver works on
    /// mu = -1/lambda and takes the largest |mu| first).
    pub eigenvalues: Vec<f64>,
    /// One eigenvector per eigenvalue, each of length n, unit-normalised.
    pub eigenvectors: Vec<Vec<f64>>,
}

/// Which eigenvectors to calculate. Those left out are empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vectors {
    /// Those of the first so many eigenvalues.
    First(usize),
    /// Those of the first so many positive eigenvalues.
    FirstPositive(usize),
}

impl Vectors {
    pub(crate) fn count(self) -> usize {
        match self {
            Vectors::First(count) | Vectors::FirstPositive(count) => count,
        }
    }

    /// To be asked for one eigenvalue after the other: whether its vector is
    /// wanted, with `taken` vectors so far.
    pub(crate) fn wants(self, eigenvalue: f64, taken: usize) -> bool {
        taken < self.count() && (matches!(self, Vectors::First(_)) || (eigenvalue > 0.0 && eigenvalue.is_finite()))
    }
}

/// More than about two steps per eigenvalue the QL method does not need in
/// practice.
const MAX_QL_STEPS: usize = 50;

/// For every row the first column that is not zero. Left of it the Cholesky
/// factor stays zero as well, so those steps can be left out.
fn first_non_zero(a: &SquareMatrix) -> Vec<usize> {
    (0..a.size())
        .map(|i| a.row(i)[..i].iter().position(|v| *v != 0.0).unwrap_or(i))
        .collect()
}

/// Cholesky factor L of `a = L Lt`, on and below the diagonal.
pub fn cholesky(a: &SquareMatrix) -> Result<SquareMatrix, EigenError> {
    let n = a.size();
    let first = first_non_zero(a);
    let mut l = SquareMatrix::zeros(n);
    // Row by row: each entry needs only rows above it, which are finished.
    for i in 0..n {
        for j in first[i]..i {
            let from = first[i].max(first[j]);
            let (row, other) = l.row_and_earlier(i, j);
            let h = if from < j { dot(&row[from..j], &other[from..j]) } else { 0.0 };
            row[j] = (a[(i, j)] - h) / other[j];
        }
        let row = l.row_mut(i);
        let pivot = a[(i, i)] - dot(&row[first[i]..i], &row[first[i]..i]);
        // Written so that NaN is caught as well.
        if !(pivot > 0.0) || !pivot.is_finite() {
            return Err(EigenError::NotPositiveDefinite { index: i });
        }
        row[i] = pivot.sqrt();
    }
    Ok(l)
}

/// Solves `L y = x` in place.
fn solve_lower(l: &SquareMatrix, first: &[usize], x: &mut [f64]) {
    for i in 0..x.len() {
        let row = l.row(i);
        x[i] = (x[i] - dot(&row[first[i]..i], &x[first[i]..i])) / row[i];
    }
}

/// Solves `Lt y = x` in place.
fn solve_transposed(l: &SquareMatrix, first: &[usize], x: &mut [f64]) {
    for i in (0..x.len()).rev() {
        let row = l.row(i);
        x[i] /= row[i];
        let factor = -x[i];
        add_scaled(&mut x[first[i]..i], factor, &row[first[i]..i]);
    }
}

/// Solves `a x = b` for a symmetric positive-definite matrix.
pub fn solve_positive_definite(a: &SquareMatrix, b: &[f64]) -> Result<Vec<f64>, EigenError> {
    let l = cholesky(a)?;
    let first = first_non_zero(&l);
    let mut x = b.to_vec();
    solve_lower(&l, &first, &mut x);
    solve_transposed(&l, &first, &mut x);
    if x.iter().all(|v| v.is_finite()) {
        Ok(x)
    } else {
        Err(EigenError::NotFinite)
    }
}

/// Solves `(K + lambda Kg) x = 0` for all eigenvalues, and for the eigenvectors
/// asked for.
pub fn symmetric_eigen(kg: &SquareMatrix, k: &SquareMatrix, vectors: Vectors) -> Result<EigenSolution, EigenError> {
    let n = k.size();
    let l = cholesky(k)?;
    let first = first_non_zero(&l);
    let mut a = standard_form(kg, &l, &first)?;
    let mut diagonal = vec![0.0; n];
    let mut off_diagonal = vec![0.0; n];
    let factors = tridiagonalize(&mut a, &mut diagonal, &mut off_diagonal);
    let v = solve_tridiagonal(&mut diagonal, &mut off_diagonal, vectors.count() > 0)?;

    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| diagonal[j].abs().total_cmp(&diagonal[i].abs()));

    let mut solution = EigenSolution {
        eigenvalues: Vec::with_capacity(n),
        eigenvectors: Vec::with_capacity(n),
    };
    let mut taken = 0;
    // Smaller values are rounding errors of zero, their sign is chance: with a
    // load that cannot buckle the plate one of them became a buckling load.
    let zero = order.first().map_or(0.0, |&index| n as f64 * f64::EPSILON * diagonal[index].abs());
    for &index in &order {
        let value = diagonal[index];
        let eigenvalue = if value.abs() <= zero { f64::NEG_INFINITY } else { -1.0 / value };
        solution.eigenvalues.push(eigenvalue);
        if !vectors.wants(eigenvalue, taken) {
            solution.eigenvectors.push(Vec::new());
            continue;
        }
        taken += 1;
        let mut x = v.row(index).to_vec();
        for i in 1..n {
            if factors[i] != 0.0 {
                let u = &a.row(i)[..i];
                let factor = -dot(u, &x[..i]) / factors[i];
                add_scaled(&mut x[..i], factor, u);
            }
        }
        // The sign is free: the largest component shall be positive.
        let largest = x.iter().fold(0.0f64, |m, v| if v.abs() > m.abs() { *v } else { m });
        solve_transposed(&l, &first, &mut x);
        let norm = dot(&x, &x).sqrt();
        scale(&mut x, if largest < 0.0 { -1.0 } else { 1.0 } / norm);
        solution.eigenvectors.push(x);
    }
    Ok(solution)
}

/// The lower half of `L^-1 Kg L^-t`.
fn standard_form(kg: &SquareMatrix, l: &SquareMatrix, first: &[usize]) -> Result<SquareMatrix, EigenError> {
    let n = l.size();
    let mut a = kg.clone();
    for i in 0..n {
        let row_l = l.row(i);
        for k in first[i]..i {
            if row_l[k] != 0.0 {
                let (row, other) = a.row_and_earlier(i, k);
                add_scaled(row, -row_l[k], other);
            }
        }
        scale(a.row_mut(i), 1.0 / row_l[i]);
    }
    for i in 0..n {
        let row = a.row_mut(i);
        for j in 0..=i {
            let row_l = l.row(j);
            row[j] = (row[j] - dot(&row[first[j]..j], &row_l[first[j]..j])) / row_l[j];
        }
        if !row[..=i].iter().all(|v| v.is_finite()) {
            return Err(EigenError::NotFinite);
        }
    }
    Ok(a)
}

/// Brings a symmetric matrix to tridiagonal form with Householder reflections
/// `E - u ut / h`. Only the lower half of `a` is read; afterwards row i holds
/// the vector u left of the diagonal. Returns h for every row, 0 without a
/// reflection. `off_diagonal[i]` joins i and i+1.
fn tridiagonalize(a: &mut SquareMatrix, diagonal: &mut [f64], off_diagonal: &mut [f64]) -> Vec<f64> {
    let n = a.size();
    let mut factors = vec![0.0; n];
    let mut p = vec![0.0; n];
    let mut u = vec![0.0; n];
    for i in (1..n).rev() {
        let row = a.row_mut(i);
        diagonal[i] = row[i];
        let mut sum: f64 = row[..i - 1].iter().map(|v| v.abs()).sum();
        if sum == 0.0 {
            off_diagonal[i - 1] = row[i - 1];
            continue;
        }
        // Relative to the size of the row, or the squares could underflow.
        sum += row[i - 1].abs();
        for v in &mut row[..i] {
            *v /= sum;
        }
        let mut h = dot(&row[..i], &row[..i]);
        let g = if row[i - 1] > 0.0 { -h.sqrt() } else { h.sqrt() };
        off_diagonal[i - 1] = sum * g;
        h -= row[i - 1] * g;
        row[i - 1] -= g;
        factors[i] = h;
        u[..i].copy_from_slice(&row[..i]);
        let (u, p) = (&u[..i], &mut p[..i]);

        // p = A u / h, from the lower half.
        p.fill(0.0);
        for j in 0..i {
            let row = a.row(j);
            p[j] += dot(&row[..j], &u[..j]) + row[j] * u[j];
            add_scaled(&mut p[..j], u[j], &row[..j]);
        }
        for v in p.iter_mut() {
            *v /= h;
        }
        let factor = -dot(u, p) / (2.0 * h);
        add_scaled(p, factor, u);
        for j in 0..i {
            let (uj, pj) = (u[j], p[j]);
            for ((v, pk), uk) in a.row_mut(j)[..=j].iter_mut().zip(p.iter()).zip(u) {
                *v -= uj * pk + pj * uk;
            }
        }
    }
    diagonal[0] = a[(0, 0)];
    factors
}

/// Eigenvalues (into `d`) and, if asked for, eigenvectors (as rows) of a
/// symmetric tridiagonal matrix with the implicit QL method.
fn solve_tridiagonal(d: &mut [f64], e: &mut [f64], vectors: bool) -> Result<SquareMatrix, EigenError> {
    let n = d.len();
    let mut v = SquareMatrix::zeros(if vectors { n } else { 0 });
    for i in 0..v.size() {
        v[(i, i)] = 1.0;
    }
    let mut size = 0.0f64;
    for l in 0..n {
        size = size.max(d[l].abs() + e[l].abs());
        let mut step = 0;
        loop {
            let mut end = l;
            while end < n - 1 && !(e[end].abs() <= f64::EPSILON * size) {
                end += 1;
            }
            if end == l {
                break;
            }
            if step >= MAX_QL_STEPS {
                return Err(EigenError::NoConvergence);
            }
            step += 1;

            // Wilkinson's shift
            let g = (d[l + 1] - d[l]) / (2.0 * e[l]);
            let mut g = d[end] - d[l] + e[l] / (g + g.hypot(1.0).copysign(g));
            let (mut s, mut c, mut p) = (1.0, 1.0, 0.0);
            let mut split = false;
            for i in (l..end).rev() {
                let f = s * e[i];
                let b = c * e[i];
                let r = f64::hypot(f, g);
                e[i + 1] = r;
                if r == 0.0 {
                    // The matrix already falls apart here.
                    d[i + 1] -= p;
                    e[end] = 0.0;
                    split = true;
                    break;
                }
                s = f / r;
                c = g / r;
                g = d[i + 1] - p;
                let r = (d[i] - g) * s + 2.0 * c * b;
                p = s * r;
                d[i + 1] = g + p;
                g = c * r - b;
                if vectors {
                    let (a, b) = v.neighbours_mut(i);
                    for (x, y) in a.iter_mut().zip(b) {
                        let h = *y;
                        *y = s * *x + c * h;
                        *x = c * *x - s * h;
                    }
                }
            }
            if !split {
                d[l] -= p;
                e[l] = g;
                e[end] = 0.0;
            }
        }
    }
    Ok(v)
}

/// The random numbers of `java.util.Random`, so that both programs start the
/// Lanczos iteration from the same vector.
struct JavaRandom(u64);

impl JavaRandom {
    fn new(seed: u64) -> Self {
        JavaRandom((seed ^ 0x5DEECE66D) & ((1 << 48) - 1))
    }

    fn next(&mut self, bits: u32) -> u64 {
        self.0 = (self.0.wrapping_mul(0x5DEECE66D).wrapping_add(0xB)) & ((1 << 48) - 1);
        self.0 >> (48 - bits)
    }

    fn next_double(&mut self) -> f64 {
        ((self.next(26) << 27) + self.next(27)) as f64 / (1u64 << 53) as f64
    }
}

/// The smallest positive eigenvalue of `(K + lambda Kg) x = 0` and its vector of
/// unit length, `None` when there is none. Without the other eigenvalues this is
/// much faster than [`symmetric_eigen`].
///
/// The Lanczos method finds the value, but only ever approaches it from above -
/// the unsafe side - and could in principle settle on the second one. So the
/// value counts only once a factorisation proves that there is none below it.
pub fn smallest_positive_mode(kg: &SquareMatrix, k: &SquareMatrix) -> Result<Option<(f64, Vec<f64>)>, EigenError> {
    let n = k.size();
    let l = cholesky(k)?;
    let first = first_non_zero(&l);
    // Most entries of Kg are zero with polynomials; then only the others count.
    let non_zero: Vec<Vec<usize>> = (0..n)
        .map(|i| kg.row(i).iter().enumerate().filter(|(_, v)| **v != 0.0).map(|(k, _)| k).collect())
        .collect();
    let sparse = non_zero.iter().map(Vec::len).sum::<usize>() * 4 < n * n;
    let max_steps = n.min(500);
    let mut basis: Vec<Vec<f64>> = Vec::with_capacity(max_steps.min(64));
    let mut diagonal: Vec<f64> = Vec::new();
    let mut off_diagonal: Vec<f64> = Vec::new();

    // Random start with a fixed seed: it holds a part of every mode.
    let mut random = JavaRandom::new(1);
    let mut v: Vec<f64> = (0..n).map(|_| random.next_double() - 0.5).collect();
    let norm = dot(&v, &v).sqrt();
    scale(&mut v, 1.0 / norm);
    let start = v.clone();

    // Wanted is the largest eigenvalue 1/lambda of -L^-1 Kg L^-t.
    let mut previous = f64::NAN;
    let mut size = 0.0f64;
    let mut x = vec![0.0; n];
    for step in 0..max_steps {
        x.copy_from_slice(&v);
        solve_transposed(&l, &first, &mut x);
        let mut w: Vec<f64> = (0..n)
            .map(|i| {
                let row = kg.row(i);
                if sparse {
                    -non_zero[i].iter().map(|&k| row[k] * x[k]).sum::<f64>()
                } else {
                    -dot(row, &x)
                }
            })
            .collect();
        solve_lower(&l, &first, &mut w);
        let norm = dot(&w, &w).sqrt();
        if !norm.is_finite() {
            return Err(EigenError::NotFinite);
        }
        size = size.max(norm);
        diagonal.push(dot(&w, &v));
        basis.push(v);
        // Twice, so that the vectors stay orthogonal despite rounding.
        for _ in 0..2 {
            for b in &basis {
                let h = dot(&w, b);
                add_scaled(&mut w, -h, b);
            }
        }
        let beta = dot(&w, &w).sqrt();
        let complete = step == n - 1 || !(beta > 1.0e-13 * norm);
        if complete || step % 10 == 9 {
            let largest = largest_tridiagonal_eigenvalue(&diagonal, &off_diagonal);
            if complete || (largest - previous).abs() <= 1.0e-9 * largest.abs() {
                // Smaller values are rounding errors of zero.
                if !(largest > n as f64 * f64::EPSILON * size) {
                    return Ok(None);
                }
                if let Some(mode) = lowest_mode_above((1.0 - PROOF_GAP) / largest, kg, k, &start) {
                    return Ok(Some(mode));
                }
                if complete {
                    break;
                }
            }
            previous = largest;
        }
        off_diagonal.push(beta);
        scale(&mut w, 1.0 / beta);
        v = w;
    }
    // Not seen in practice: the long way.
    let all = symmetric_eigen(kg, k, Vectors::FirstPositive(1))?;
    Ok(all.eigenvalues.into_iter().zip(all.eigenvectors).find(|(value, _)| *value > 0.0 && value.is_finite()))
}

/// `k + factor kg`
fn combined(k: &SquareMatrix, factor: f64, kg: &SquareMatrix) -> SquareMatrix {
    let mut sum = k.clone();
    for i in 0..k.size() {
        add_scaled(sum.row_mut(i), factor, kg.row(i));
    }
    sum
}

/// Whether `(K + lambda Kg) x = 0` has no positive eigenvalue up to `limit`.
///
/// K + lambda Kg is positive definite at 0 and stops being so at the smallest
/// positive eigenvalue, never to become so again. One Cholesky factorisation
/// answers the question, several times faster than the eigenvalue itself.
pub fn no_eigenvalue_up_to(limit: f64, kg: &SquareMatrix, k: &SquareMatrix) -> Result<bool, EigenError> {
    if cholesky(&combined(k, limit, kg)).is_ok() {
        return Ok(true);
    }
    cholesky(k).map(|_| false)
}

/// How far below the value found the proof is made that there is no smaller one.
const PROOF_GAP: f64 = 1.0e-8;

/// The mode with the smallest positive eigenvalue, if that lies above `shift`;
/// `None` if there is one below. Inverse iteration: just below the eigenvalue
/// sought, every step shrinks the other modes by their distance over 1e-8.
fn lowest_mode_above(shift: f64, kg: &SquareMatrix, k: &SquareMatrix, start: &[f64]) -> Option<(f64, Vec<f64>)> {
    let l = cholesky(&combined(k, shift, kg)).ok()?;
    let first = first_non_zero(&l);
    let times = |a: &SquareMatrix, x: &[f64]| -> Vec<f64> { (0..x.len()).map(|i| dot(a.row(i), x)).collect() };
    let mut right = times(k, start);
    let mut previous = f64::NAN;
    for _ in 0..30 {
        let mut x = right;
        solve_lower(&l, &first, &mut x);
        solve_transposed(&l, &first, &mut x);
        let largest = x.iter().fold(0.0f64, |m, v| if v.abs() > m.abs() { *v } else { m });
        let norm = dot(&x, &x).sqrt();
        scale(&mut x, if largest < 0.0 { -1.0 } else { 1.0 } / norm);
        right = times(k, &x);
        // Its error is the square of that of the vector.
        let value = -dot(&x, &right) / dot(&x, &times(kg, &x));
        if !(value > 0.0 && value.is_finite()) {
            return None;
        }
        if (value - previous).abs() <= 1.0e-13 * value {
            return Some((value, x));
        }
        previous = value;
    }
    // Two eigenvalues closer than the rounding errors: either will do.
    let mut x = right;
    solve_lower(&l, &first, &mut x);
    solve_transposed(&l, &first, &mut x);
    let norm = dot(&x, &x).sqrt();
    scale(&mut x, 1.0 / norm);
    Some((previous, x))
}

/// Largest eigenvalue of a symmetric tridiagonal matrix by bisection.
fn largest_tridiagonal_eigenvalue(diagonal: &[f64], off_diagonal: &[f64]) -> f64 {
    let size = diagonal.len();
    let mut low = f64::NEG_INFINITY;
    let mut high = f64::NEG_INFINITY;
    for i in 0..size {
        let left = if i > 0 { off_diagonal[i - 1] } else { 0.0 };
        let right = if i + 1 < size { off_diagonal[i] } else { 0.0 };
        low = low.max(diagonal[i]);
        high = high.max(diagonal[i] + left + right);
    }
    loop {
        let middle = 0.5 * (low + high);
        if !(middle > low && middle < high) {
            return high;
        }
        // If all pivots of T - middle are negative, every eigenvalue is below.
        let mut pivot = diagonal[0] - middle;
        for i in 1..size {
            if !(pivot < 0.0) {
                break;
            }
            pivot = diagonal[i] - middle - off_diagonal[i - 1] * off_diagonal[i - 1] / pivot;
        }
        if pivot < 0.0 {
            high = middle;
        } else {
            low = middle;
        }
    }
}

/// [`symmetric_eigen`] for matrices given as rows, with the first `count`
/// eigenvalues and their eigenvectors.
pub fn generalized_symmetric_eigen(
    kg: &[Vec<f64>],
    k: &[Vec<f64>],
    count: usize,
) -> Result<EigenSolution, EigenError> {
    let mut solution = symmetric_eigen(&SquareMatrix::from_rows(kg), &SquareMatrix::from_rows(k), Vectors::First(count))?;
    solution.eigenvalues.truncate(count);
    solution.eigenvectors.truncate(count);
    Ok(solution)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(n: usize) -> Vec<Vec<f64>> {
        let mut m = vec![vec![0.0; n]; n];
        for i in 0..n {
            m[i][i] = 1.0;
        }
        m
    }

    #[test]
    fn diagonal_problem_has_known_eigenvalues() {
        // Kg = diag(-1, -2, -4), K = I  =>  mu = -1,-2,-4  =>  lambda = 1, 0.5, 0.25.
        // Ordered by descending |mu|, so ascending lambda.
        let mut kg = identity(3);
        kg[0][0] = -1.0;
        kg[1][1] = -2.0;
        kg[2][2] = -4.0;
        let sol = generalized_symmetric_eigen(&kg, &identity(3), 3).unwrap();
        let expected = [0.25, 0.5, 1.0];
        for (got, want) in sol.eigenvalues.iter().zip(expected) {
            assert!((got - want).abs() < 1e-9, "{got} vs {want}");
        }
    }

    #[test]
    fn scaling_the_stiffness_scales_the_eigenvalues() {
        let mut kg = identity(4);
        for i in 0..4 {
            kg[i][i] = -((i + 1) as f64);
        }
        let k1 = identity(4);
        let mut k2 = identity(4);
        for i in 0..4 {
            k2[i][i] = 3.0;
        }
        let a = generalized_symmetric_eigen(&kg, &k1, 4).unwrap();
        let b = generalized_symmetric_eigen(&kg, &k2, 4).unwrap();
        for (x, y) in a.eigenvalues.iter().zip(b.eigenvalues.iter()) {
            assert!((y / x - 3.0).abs() < 1e-9, "{y} / {x}");
        }
    }

    #[test]
    fn eigenvectors_satisfy_the_generalized_problem() {
        // Non-diagonal, symmetric, positive definite K.
        let k = vec![
            vec![4.0, 1.0, 0.0],
            vec![1.0, 3.0, 1.0],
            vec![0.0, 1.0, 2.0],
        ];
        let kg = vec![
            vec![-2.0, 0.5, 0.0],
            vec![0.5, -1.0, 0.25],
            vec![0.0, 0.25, -1.5],
        ];
        let sol = generalized_symmetric_eigen(&kg, &k, 3).unwrap();
        for (idx, lambda) in sol.eigenvalues.iter().enumerate() {
            let v = &sol.eigenvectors[idx];
            // Kg v = mu K v with mu = -1/lambda.
            let mu = -1.0 / lambda;
            for i in 0..3 {
                let lhs: f64 = (0..3).map(|j| kg[i][j] * v[j]).sum();
                let rhs: f64 = mu * (0..3).map(|j| k[i][j] * v[j]).sum::<f64>();
                assert!((lhs - rhs).abs() < 1e-13, "row {i}: {lhs} vs {rhs}");
            }
        }
    }

    #[test]
    fn non_positive_definite_stiffness_is_reported_not_panicked() {
        let k = vec![vec![0.0, 0.0], vec![0.0, 1.0]];
        let kg = identity(2);
        assert_eq!(
            generalized_symmetric_eigen(&kg, &k, 2),
            Err(EigenError::NotPositiveDefinite { index: 0 })
        );
    }

    /// A problem with a known answer at any size: the second difference matrix
    /// against the unit matrix, eigenvalues 2 - 2 cos(k pi / (n+1)).
    fn chain(n: usize) -> (SquareMatrix, SquareMatrix, Vec<f64>) {
        let mut k = SquareMatrix::zeros(n);
        let mut kg = SquareMatrix::zeros(n);
        for i in 0..n {
            k[(i, i)] = 2.0;
            kg[(i, i)] = -1.0;
            if i > 0 {
                k[(i, i - 1)] = -1.0;
                k[(i - 1, i)] = -1.0;
            }
        }
        let exact = (1..=n)
            .map(|j| 2.0 - 2.0 * (j as f64 * std::f64::consts::PI / (n + 1) as f64).cos())
            .collect();
        (kg, k, exact)
    }

    #[test]
    fn a_chain_of_every_size_has_its_exact_eigenvalues() {
        for n in [1, 2, 3, 7, 50] {
            let (kg, k, exact) = chain(n);
            let solution = symmetric_eigen(&kg, &k, Vectors::First(n)).unwrap();
            for (got, want) in solution.eigenvalues.iter().zip(&exact) {
                assert!((got - want).abs() < 1e-12 * want, "{n}: {got} vs {want}");
            }
            let (smallest, _) = smallest_positive_mode(&kg, &k).unwrap().unwrap();
            assert!((smallest - exact[0]).abs() < 1e-12 * exact[0], "{n}: {smallest}");
        }
    }

    /// The size of the numbers must not matter: the old solver stopped at an
    /// absolute limit and was wrong for the masses of real plates.
    #[test]
    fn the_scale_of_the_problem_does_not_matter() {
        let (kg, k, exact) = chain(20);
        for factor in [1e-30, 1e-9, 1e9, 1e30] {
            let mut scaled = kg.clone();
            for i in 0..20 {
                scaled[(i, i)] *= factor;
            }
            let solution = symmetric_eigen(&scaled, &k, Vectors::First(0)).unwrap();
            for (got, want) in solution.eigenvalues.iter().zip(&exact) {
                assert!((got * factor / want - 1.0).abs() < 1e-11, "{factor}: {got} vs {want}");
            }
            assert!(solution.eigenvectors.iter().all(Vec::is_empty));
        }
    }

    #[test]
    fn no_positive_eigenvalue_is_none() {
        let (mut kg, k, _) = chain(12);
        for i in 0..12 {
            kg[(i, i)] = 1.0;
        }
        assert_eq!(smallest_positive_mode(&kg, &k), Ok(None));
        assert_eq!(smallest_positive_mode(&SquareMatrix::zeros(12), &k), Ok(None));
    }

    /// Equal and almost equal eigenvalues, and negative ones closer to zero
    /// than the positive ones: everything Lanczos alone could trip over.
    #[test]
    fn the_smallest_mode_is_right_when_others_are_near() {
        let mut random = JavaRandom::new(5);
        for distance in [0.0, 1e-14, 1e-11, 1e-9, 1e-7, 1e-4, 1e-2] {
            for n in [4, 13, 60] {
                // K = B Bt + E, Kg = -L diag(mu) Lt with K = L Lt: eigenvalues 1/mu.
                let mut b = SquareMatrix::zeros(n);
                for i in 0..n {
                    b[(i, i)] = 1.0;
                    for j in 0..i {
                        b[(i, j)] = random.next_double() - 0.5;
                    }
                }
                let mu = |i: usize| match i {
                    1 => 1.0 / 3.0,
                    2 => 1.0 / (3.0 * (1.0 + distance)),
                    0 => -2.0,
                    i => (i % 5) as f64 / 20.0 - 0.1,
                };
                let (mut k, mut kg) = (SquareMatrix::zeros(n), SquareMatrix::zeros(n));
                for i in 0..n {
                    for j in 0..n {
                        for l in 0..=i.min(j) {
                            k[(i, j)] += b[(i, l)] * b[(j, l)];
                            kg[(i, j)] -= b[(i, l)] * mu(l) * b[(j, l)];
                        }
                    }
                }
                let (value, x) = smallest_positive_mode(&kg, &k).unwrap().unwrap();
                assert!((value / 3.0 - 1.0).abs() < 1e-8, "{distance} {n}: {value}");
                for i in 0..n {
                    let (kx, kgx) = (dot(k.row(i), &x), dot(kg.row(i), &x));
                    assert!((kx + value * kgx).abs() < 1e-7, "{distance} {n}: residual {}", kx + value * kgx);
                }
                assert_eq!(no_eigenvalue_up_to(2.999, &kg, &k), Ok(true));
                assert_eq!(no_eigenvalue_up_to(3.001, &kg, &k), Ok(false));
            }
        }
    }
}
