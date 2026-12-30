//! Buckling factors by the Lanczos iteration, as in the Java version's kernel.
//! Reference: eLamX2/Sandwich/kernel/src/solver.rs

use crate::factor::{axpy, dot, Factor};
use crate::Error;

const MAX_STEPS: usize = 250;
const TOLERANCE: f64 = 1e-5;
/// A positive factor worth knowing shows by this step. Under loads that only pull
/// the iteration would otherwise go on to the end and get no closer.
const GIVE_UP: usize = 60;

pub struct Found {
    /// Factors with their shapes, the smallest first.
    pub modes: Vec<(f64, Vec<f64>)>,
    /// None has converged; the only one is a bound that the smallest will not be
    /// below.
    pub bound: bool,
}

/// Smallest positive factors of (K + lambda G) x = 0 with their shapes, at most
/// `count`. Iterates for 1/lambda in the inner product of K.
///
/// * `geometric` - the product of -G with a vector
/// * `progress` - how much is done, estimated; `false` cancels
pub fn buckling(
    n: usize,
    factor: &Factor,
    count: usize,
    geometric: impl Fn(&[f64]) -> Vec<f64>,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<Found, Error> {
    let (mut alpha, mut beta): (Vec<f64>, Vec<f64>) = Default::default();
    // The basis q and with it p = K q
    let (mut q, mut p): (Vec<Vec<f64>>, Vec<Vec<f64>>) = Default::default();
    let start: Vec<f64> = (0..n).map(|i| ((i * 7919 % 1013) as f64) - 506.0).collect();
    let mut r = geometric(&start);
    let mut w = factor.solve(&r);
    let mut norm = dot(&w, &r).max(0.0).sqrt();
    if norm == 0.0 {
        return Ok(Found { modes: Vec::new(), bound: false });
    }
    let limit = MAX_STEPS.min(n);
    for step in 1..=limit {
        // Most models take 20 to 40 steps; the bar slows down rather than waits
        if !progress(1.0 - (-(step as f64) / 18.0).exp()) {
            return Err(Error::Cancelled);
        }
        w.iter_mut().for_each(|v| *v /= norm);
        r.iter_mut().for_each(|v| *v /= norm);
        q.push(w);
        p.push(r);
        r = geometric(&q[step - 1]);
        alpha.push(dot(&r, &q[step - 1]));
        // Twice against the whole basis, or factors turn up several times
        for _ in 0..2 {
            for (qk, pk) in q.iter().zip(&p) {
                let c = dot(&r, qk);
                axpy(&mut r, -c, pk);
            }
        }
        w = factor.solve(&r);
        norm = dot(&w, &r).max(0.0).sqrt();
        if !norm.is_finite() || !alpha[step - 1].is_finite() {
            return Err(Error::Singular);
        }
        let scale = alpha.iter().chain(&beta).fold(0f64, |m, v| m.max(v.abs()));
        let exhausted = norm <= 1e-12 * scale;
        if exhausted || step == limit || (step >= count + 4 && step % 3 == 0) {
            let (converged, enough) = ritz(&alpha, &beta, norm, count);
            if enough || exhausted || (step == limit && !converged.is_empty()) {
                let modes = converged.into_iter().map(|(theta, s)| (1.0 / theta, combine(&q, &s))).collect();
                return Ok(Found { modes, bound: false });
            }
            if step == limit || (step >= GIVE_UP && converged.is_empty() && !any_positive(&alpha, &beta)) {
                return lower_bound(&alpha, &beta, norm, &q);
            }
        }
        beta.push(norm);
    }
    Err(Error::NotConverged)
}

/// Under loads that hardly press anywhere the factors are very high and close
/// together, and none converges. An eigenvalue 1/lambda is no further from its
/// estimate than the residual: the larger value gives a factor on the safe side.
fn lower_bound(alpha: &[f64], beta: &[f64], next: f64, q: &[Vec<f64>]) -> Result<Found, Error> {
    let (values, vectors) = tridiagonal(alpha, beta).ok_or(Error::NotConverged)?;
    let i = (0..values.len()).max_by(|a, b| values[*a].total_cmp(&values[*b])).ok_or(Error::NotConverged)?;
    let theta = values[i] + next * vectors[i][values.len() - 1].abs();
    if !(theta > 0.0) {
        return Ok(Found { modes: Vec::new(), bound: false });
    }
    Ok(Found { modes: vec![(1.0 / theta, combine(q, &vectors[i]))], bound: true })
}

/// Whether any eigenvalue of the tridiagonal matrix is positive: whether a pivot of
/// its elimination is.
fn any_positive(alpha: &[f64], beta: &[f64]) -> bool {
    let mut pivot = alpha[0];
    alpha[1..].iter().zip(beta).any(|(a, b)| {
        let before = pivot;
        pivot = a - b * b / before;
        !(before < 0.0)
    }) || !(pivot < 0.0)
}

type Pairs = Vec<(f64, Vec<f64>)>;

/// The largest eigenvalues of the tridiagonal matrix that have converged, with
/// their vectors; and whether no more are to be expected.
fn ritz(alpha: &[f64], beta: &[f64], next: f64, count: usize) -> (Pairs, bool) {
    let n = alpha.len();
    let Some((values, vectors)) = tridiagonal(alpha, beta) else { return (Vec::new(), false) };
    let largest = values.iter().fold(0f64, |m, v| m.max(v.abs()));
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| values[*b].total_cmp(&values[*a]));
    let mut found = Vec::new();
    for &i in order.iter().take(count) {
        let theta = values[i];
        let vector = &vectors[i];
        let error = next * vector[n - 1].abs();
        if theta <= 1e-9 * largest {
            // Only loads left that do not make the plate buckle
            return (found, error <= TOLERANCE * largest);
        }
        if error > TOLERANCE * theta {
            return (found, false);
        }
        found.push((theta, vector.clone()));
    }
    (found, true)
}

/// Eigenvalues and vectors of a symmetric tridiagonal matrix, by the QL method
/// with implicit shifts. `None` if it does not converge.
fn tridiagonal(diagonal: &[f64], off: &[f64]) -> Option<(Vec<f64>, Vec<Vec<f64>>)> {
    let n = diagonal.len();
    let mut d = diagonal.to_vec();
    let mut e = off[..n - 1].to_vec();
    e.push(0.0);
    let mut vectors: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect()).collect();
    for l in 0..n {
        for sweep in 0.. {
            let m = (l..n - 1).find(|&m| e[m].abs() <= f64::EPSILON * (d[m].abs() + d[m + 1].abs())).unwrap_or(n - 1);
            if m == l {
                break;
            }
            if sweep == 60 {
                return None;
            }
            let g = (d[l + 1] - d[l]) / (2.0 * e[l]);
            let mut g = d[m] - d[l] + e[l] / (g + g.hypot(1.0).copysign(g));
            let (mut s, mut c, mut shift) = (1.0, 1.0, 0.0);
            let mut split = false;
            for i in (l..m).rev() {
                let f = s * e[i];
                let b = c * e[i];
                let r = f.hypot(g);
                e[i + 1] = r;
                if r == 0.0 {
                    d[i + 1] -= shift;
                    e[m] = 0.0;
                    split = true;
                    break;
                }
                s = f / r;
                c = g / r;
                let g2 = d[i + 1] - shift;
                let r2 = (d[i] - g2) * s + 2.0 * c * b;
                shift = s * r2;
                d[i + 1] = g2 + shift;
                g = c * r2 - b;
                let (left, right) = vectors.split_at_mut(i + 1);
                for (x, y) in left[i].iter_mut().zip(&mut right[0]) {
                    (*x, *y) = (c * *x - s * *y, s * *x + c * *y);
                }
            }
            if split {
                continue;
            }
            d[l] -= shift;
            e[l] = g;
            e[m] = 0.0;
        }
    }
    Some((d, vectors))
}

fn combine(q: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let mut x = vec![0.0; q[0].len()];
    for (qk, sk) in q.iter().zip(s) {
        axpy(&mut x, *sk, qk);
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Diagonal matrices: the factors are -k/g for g < 0; entries with g > 0 do
    /// not buckle.
    #[test]
    fn eigenvalues_of_diagonal_matrices() {
        let n = 60;
        let elements: Vec<Vec<u32>> = (0..n as u32).map(|i| vec![i]).collect();
        let k: Vec<f64> = (0..n).map(|i| 1.0 + i as f64).collect();
        let order: Vec<u32> = (0..n as u32).collect();
        let f = Factor::new(n, &elements, &order, |e| &k[e as usize..=e as usize], &order, &mut |_| true).unwrap();
        let g = |x: &[f64]| x.iter().enumerate().map(|(i, x)| if i % 2 == 0 { *x } else { -x }).collect();
        let r = buckling(n, &f, 3, g, &mut |_| true).unwrap();
        for (value, expected) in r.modes.iter().map(|m| m.0).zip([1.0, 3.0, 5.0]) {
            assert!((value - expected).abs() < 1e-8, "{value}");
        }
        assert!(matches!(buckling(n, &f, 3, g, &mut |_| false), Err(Error::Cancelled)));
        let tension = |x: &[f64]| x.iter().map(|x| -x).collect();
        assert!(buckling(n, &f, 3, tension, &mut |_| true).unwrap().modes.is_empty());
    }

    /// Hardly any pressure: the factors are very high, close together and converge
    /// slowly.
    #[test]
    fn slow_convergence_ends_on_the_safe_side() {
        let n = 5000;
        let elements: Vec<Vec<u32>> = (0..n as u32).map(|i| vec![i]).collect();
        let order: Vec<u32> = (0..n as u32).collect();
        let f = Factor::new(n, &elements, &order, |_| &[1.0], &order, &mut |_| true).unwrap();
        let g = |x: &[f64]| x.iter().enumerate().map(|(i, x)| x * i as f64 / n as f64 * if i % 2 == 0 { -1.0 } else { 1e-6 }).collect();
        let r = buckling(n, &f, 3, g, &mut |_| true).unwrap();
        let expected = 1e6 / (1.0 - 1.0 / n as f64);
        assert!(r.bound && r.modes.len() == 1);
        assert!(r.modes[0].0 <= expected * (1.0 + 1e-6) && r.modes[0].0 > 100.0, "{}", r.modes[0].0);
    }

    /// The second difference matrix has the eigenvalues 2 - 2 cos(k pi / (n + 1)).
    #[test]
    fn tridiagonal_matrix_with_known_eigenvalues() {
        let n = 80;
        let (mut values, vectors) = tridiagonal(&vec![2.0; n], &vec![-1.0; n - 1]).unwrap();
        for (value, v) in values.iter().zip(&vectors) {
            for i in 0..n {
                let left = if i > 0 { v[i - 1] } else { 0.0 };
                let right = if i + 1 < n { v[i + 1] } else { 0.0 };
                assert!((2.0 * v[i] - left - right - value * v[i]).abs() < 1e-12);
            }
        }
        values.sort_by(f64::total_cmp);
        for (k, value) in values.iter().enumerate() {
            let exact = 2.0 - 2.0 * (std::f64::consts::PI * (k + 1) as f64 / (n + 1) as f64).cos();
            assert!((value - exact).abs() < 1e-12, "{value} {exact}");
        }
    }
}
