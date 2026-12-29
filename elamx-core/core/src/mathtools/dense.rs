//! A square matrix in one piece of memory, and the few vector operations the
//! solvers are made of.
//!
//! The rest of the crate uses `Vec<Vec<f64>>`, which is fine for 3x3 and 6x6.
//! The Ritz matrices have a hundred to a thousand rows; there the solvers live
//! from running along rows, and rows that follow each other in memory are what
//! makes that fast in wasm.

/// Square, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct SquareMatrix {
    n: usize,
    data: Vec<f64>,
}

impl SquareMatrix {
    pub fn zeros(n: usize) -> Self {
        SquareMatrix { n, data: vec![0.0; n * n] }
    }

    pub fn from_rows(rows: &[Vec<f64>]) -> Self {
        let mut matrix = SquareMatrix::zeros(rows.len());
        for (i, row) in rows.iter().enumerate() {
            matrix.row_mut(i).copy_from_slice(row);
        }
        matrix
    }

    pub fn size(&self) -> usize {
        self.n
    }

    pub fn row(&self, i: usize) -> &[f64] {
        &self.data[i * self.n..(i + 1) * self.n]
    }

    pub fn row_mut(&mut self, i: usize) -> &mut [f64] {
        &mut self.data[i * self.n..(i + 1) * self.n]
    }

    /// Row `i` to change and an earlier row `k < i` to read.
    pub fn row_and_earlier(&mut self, i: usize, k: usize) -> (&mut [f64], &[f64]) {
        debug_assert!(k < i);
        let (before, rest) = self.data.split_at_mut(i * self.n);
        (&mut rest[..self.n], &before[k * self.n..(k + 1) * self.n])
    }

    /// Two neighbouring rows, `i` and `i + 1`, both to change.
    pub fn neighbours_mut(&mut self, i: usize) -> (&mut [f64], &mut [f64]) {
        let (before, rest) = self.data.split_at_mut((i + 1) * self.n);
        (&mut before[i * self.n..], &mut rest[..self.n])
    }

    /// Adds another matrix of the same size.
    pub fn add(&mut self, other: &SquareMatrix) {
        add_scaled(&mut self.data, 1.0, &other.data);
    }

    pub fn values(&self) -> &[f64] {
        &self.data
    }

    /// The rows and columns named by `indices`, in that order.
    pub fn extract(&self, indices: &[usize]) -> SquareMatrix {
        let mut part = SquareMatrix::zeros(indices.len());
        for (i, &from) in indices.iter().enumerate() {
            let row = self.row(from);
            for (value, &k) in part.row_mut(i).iter_mut().zip(indices) {
                *value = row[k];
            }
        }
        part
    }
}

impl std::ops::Index<(usize, usize)> for SquareMatrix {
    type Output = f64;
    fn index(&self, (i, j): (usize, usize)) -> &f64 {
        &self.data[i * self.n + j]
    }
}

impl std::ops::IndexMut<(usize, usize)> for SquareMatrix {
    fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut f64 {
        &mut self.data[i * self.n + j]
    }
}

/// Scalar product. Four partial sums, because the compiler may not reorder a
/// floating-point sum itself and would otherwise add one product at a time.
#[inline]
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    let mut sums = [0.0f64; 4];
    let (a4, a_rest) = a.as_chunks::<4>();
    let (b4, b_rest) = b.as_chunks::<4>();
    for (x, y) in a4.iter().zip(b4) {
        for lane in 0..4 {
            sums[lane] += x[lane] * y[lane];
        }
    }
    let rest: f64 = a_rest.iter().zip(b_rest).map(|(x, y)| x * y).sum();
    (sums[0] + sums[2]) + (sums[1] + sums[3]) + rest
}

/// `a += factor * b`
#[inline]
pub fn add_scaled(a: &mut [f64], factor: f64, b: &[f64]) {
    debug_assert_eq!(a.len(), b.len());
    for (x, y) in a.iter_mut().zip(b) {
        *x += factor * y;
    }
}

#[inline]
pub fn scale(a: &mut [f64], factor: f64) {
    for x in a {
        *x *= factor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scalar_product_covers_every_length() {
        for n in 0..12 {
            let a: Vec<f64> = (0..n).map(|i| i as f64 + 1.0).collect();
            let expected: f64 = a.iter().map(|x| x * x).sum();
            assert_eq!(dot(&a, &a), expected);
        }
    }

    #[test]
    fn extracting_keeps_the_order_asked_for() {
        let m = SquareMatrix::from_rows(&[vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0], vec![7.0, 8.0, 9.0]]);
        assert_eq!(m.extract(&[2, 0]).values(), &[9.0, 7.0, 3.0, 1.0]);
    }
}
