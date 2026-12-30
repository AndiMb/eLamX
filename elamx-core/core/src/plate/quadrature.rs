//! Gauss quadrature on [-1, 1] and the Legendre polynomials behind it.

/// P_0(x) to P_degree(x), written into `p` (length `degree + 1`).
pub fn legendre(x: f64, p: &mut [f64]) {
    p[0] = 1.0;
    if p.len() > 1 {
        p[1] = x;
    }
    for k in 1..p.len().saturating_sub(1) {
        let f = k as f64;
        p[k + 1] = ((2.0 * f + 1.0) * x * p[k] - f * p[k - 1]) / (f + 1.0);
    }
}

/// Points and weights, exact for polynomials up to degree 2n-1.
pub fn gauss_rule(n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut points = vec![0.0; n];
    let mut weights = vec![0.0; n];
    let mut p = vec![0.0; n + 1];
    let count = n as f64;
    // The rule is symmetric: half of it is enough, and makes it exactly so.
    for i in 0..n.div_ceil(2) {
        let mut x = -(std::f64::consts::PI * (i as f64 + 0.75) / (count + 0.5)).cos();
        if 2 * i + 1 == n {
            x = 0.0;
        }
        let mut derivative = 1.0;
        for _ in 0..100 {
            legendre(x, &mut p);
            derivative = count * (x * p[n] - p[n - 1]) / (x * x - 1.0);
            let change = p[n] / derivative;
            x -= change;
            if change.abs() < 1.0e-15 {
                break;
            }
        }
        let weight = 2.0 / ((1.0 - x * x) * derivative * derivative);
        points[i] = x;
        points[n - 1 - i] = -x;
        weights[i] = weight;
        weights[n - 1 - i] = weight;
    }
    (points, weights)
}

/// Functions and their first two derivatives at the points of a quadrature.
pub(super) struct Sampled {
    pub weights: Vec<f64>,
    /// `[function][derivative][point]`
    pub values: Vec<[Vec<f64>; 3]>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_integrates_powers_exactly() {
        for n in [1, 2, 5, 12, 41, 90] {
            let (x, w) = gauss_rule(n);
            for power in 0..(2 * n).min(30) {
                let sum: f64 = x.iter().zip(&w).map(|(x, w)| w * x.powi(power as i32)).sum();
                let exact = if power % 2 == 0 { 2.0 / (power + 1) as f64 } else { 0.0 };
                assert!((sum - exact).abs() < 1e-13, "n={n} power={power}: {sum}");
            }
        }
    }
}
