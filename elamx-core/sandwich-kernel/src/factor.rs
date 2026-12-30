//! Cholesky factorisation of the stiffness matrix, assembled in place.
//!
//! The unknowns come numbered by nested dissection, so columns with the same
//! structure lie next to each other and are kept as dense blocks (supernodes).
//! Which rows a block has follows from the elements alone: the unknowns of an
//! element are coupled, and eliminating a column couples what it touches. So
//! the element matrices go straight into the factor, and the memory for the
//! factor is known before any of it is taken.
//!
//! The method is the multifrontal one: a block adds up its elements and what
//! the blocks before it left over, eliminates its own columns and leaves the
//! rest to the block that comes next. Nearly all of the time goes into one
//! operation, C -= A Bᵀ, see [`Packed::subtract`].
//!
//! A plate is made of equal pieces, and equal pieces have equal factors. Each is
//! calculated and stored once, which halves both time and memory for the usual
//! mesh and does more for finer ones.

use crate::Error;
use std::collections::HashMap;

/// Marks a degree of freedom without an equation: it is held.
pub const HELD: u32 = u32::MAX;

/// More numbers than this in the factor (2 GB) are refused. A browser ends the
/// page somewhere between 1 and 4 GB, and it does so without a message.
const MAX_VALUES: usize = 250_000_000;

/// Columns of L with the same rows below them, stored as one dense block.
struct Block {
    first: usize,
    columns: usize,
    /// The block's own columns, then the rows below them.
    rows: Vec<u32>,
    /// Which of the calculated pieces holds its values.
    piece: usize,
    /// Zeros stored because blocks were merged.
    padding: usize,
}

impl Block {
    fn size(&self) -> usize {
        self.columns * self.rows.len()
    }
}

/// What a block is calculated from. Equal recipes give equal values.
#[derive(PartialEq, Eq, Hash)]
struct Recipe {
    columns: usize,
    rows: usize,
    /// Matrix of each element and where in the block its unknowns are.
    elements: Vec<(u32, Vec<u32>)>,
    /// The piece of each block whose rest is added here, and where.
    children: Vec<(usize, Vec<u32>)>,
}

/// L with K = L Lᵀ.
pub struct Factor {
    blocks: Vec<Block>,
    /// Values of the different pieces, row after row.
    values: Vec<f64>,
    /// Where each piece starts in `values`.
    offsets: Vec<usize>,
}

/// The blocks of the factor.
///
/// An element enters at its smallest unknown; from there elimination carries
/// its coupling on to all the others.
fn structure(n: usize, elements: &[Vec<u32>]) -> Vec<Block> {
    let mut starting: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (e, unknowns) in elements.iter().enumerate() {
        if let Some(smallest) = unknowns.iter().filter(|u| **u != HELD).min() {
            starting[*smallest as usize].push(e as u32);
        }
    }
    // Finished blocks, by the column they reach next
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut blocks: Vec<Block> = Vec::new();
    let mut seen = vec![HELD; n];
    for column in 0..n {
        let continues = blocks.last().is_some_and(|b| b.rows.get(b.columns) == Some(&(column as u32)));
        if continues && children[column].is_empty() && starting[column].is_empty() {
            blocks.last_mut().expect("continues a block").columns += 1;
            continue;
        }
        let mut rows = vec![column as u32];
        seen[column] = column as u32;
        let mut add = |list: &[u32]| {
            for &r in list {
                if r != HELD && seen[r as usize] != column as u32 {
                    seen[r as usize] = column as u32;
                    rows.push(r);
                }
            }
        };
        for &e in &starting[column] {
            add(&elements[e as usize]);
        }
        for child in std::mem::take(&mut children[column]) {
            add(&blocks[child].rows[blocks[child].columns..]);
        }
        let last = blocks.len().wrapping_sub(1);
        if let Some(block) = blocks.last_mut() {
            let below = &block.rows[block.columns..];
            if continues {
                add(below);
                if rows.len() == below.len() {
                    block.columns += 1;
                    continue;
                }
            } else if let Some(&next) = below.first() {
                children[next as usize].push(last);
            }
        }
        rows.sort_unstable();
        blocks.push(Block { first: column, columns: 1, rows, piece: 0, padding: 0 });
    }
    merge(blocks)
}

/// Joins a block with the one before it where that costs few stored zeros:
/// larger blocks are faster than exact ones.
fn merge(blocks: Vec<Block>) -> Vec<Block> {
    let mut merged: Vec<Block> = Vec::with_capacity(blocks.len());
    for mut block in blocks {
        while let Some(before) = merged.last() {
            if before.rows.get(before.columns) != Some(&(block.first as u32)) {
                break;
            }
            let columns = before.columns + block.columns;
            let size = columns * (before.columns + block.rows.len());
            let padding = size - before.size() - block.size() + before.padding + block.padding;
            let share = padding as f64 / size as f64;
            if !(columns <= 12 || columns <= 48 && share < 0.4 || columns <= 128 && share < 0.12 || share < 0.04) {
                break;
            }
            let before = merged.pop().expect("there is a block before");
            let mut rows: Vec<u32> = (before.first as u32..block.first as u32).collect();
            rows.append(&mut block.rows);
            block = Block { first: before.first, columns, rows, piece: 0, padding };
        }
        merged.push(block);
    }
    merged
}

/// The different pieces the blocks are made of, in an order in which each can be
/// calculated; notes in every block which one it is.
fn recipes(n: usize, blocks: &mut [Block], elements: &[Vec<u32>], kinds: &[u32]) -> Vec<Recipe> {
    let mut owner = vec![0u32; n];
    for (s, block) in blocks.iter().enumerate() {
        owner[block.first..block.first + block.columns].fill(s as u32);
    }
    let mut own_elements: Vec<Vec<u32>> = vec![Vec::new(); blocks.len()];
    for (e, unknowns) in elements.iter().enumerate() {
        if let Some(smallest) = unknowns.iter().filter(|u| **u != HELD).min() {
            own_elements[owner[*smallest as usize] as usize].push(e as u32);
        }
    }
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); blocks.len()];
    let mut known: HashMap<Recipe, usize> = HashMap::new();
    let mut place = vec![0u32; n];
    for s in 0..blocks.len() {
        let block = &blocks[s];
        for (i, r) in block.rows.iter().enumerate() {
            place[*r as usize] = i as u32;
        }
        let places = |list: &[u32]| list.iter().map(|u| if *u == HELD { HELD } else { place[*u as usize] }).collect();
        let recipe = Recipe {
            columns: block.columns,
            rows: block.rows.len(),
            elements: own_elements[s].iter().map(|e| (kinds[*e as usize], places(&elements[*e as usize]))).collect(),
            children: children[s].iter().map(|c| (blocks[*c].piece, places(&blocks[*c].rows[blocks[*c].columns..]))).collect(),
        };
        if let Some(next) = block.rows[block.columns..].iter().min() {
            children[owner[*next as usize] as usize].push(s);
        }
        let count = known.len();
        blocks[s].piece = *known.entry(recipe).or_insert(count);
    }
    let mut recipes: Vec<(Recipe, usize)> = known.into_iter().collect();
    recipes.sort_unstable_by_key(|(_, number)| *number);
    recipes.into_iter().map(|(recipe, _)| recipe).collect()
}

impl Factor {
    /// Factorises the sum of the element matrices.
    ///
    /// * `elements` - for each element the unknown of every degree of freedom,
    ///   or [`HELD`]; several may share one
    /// * `kinds` - for each element its matrix, as a number for `matrix`
    /// * `matrix` - a symmetric element matrix, row after row
    /// * `rank` - an order of the unknowns that is the same for equal pieces of
    ///   the model, wherever they are
    /// * `progress` - how much is done, 0 to 1; `false` cancels
    pub fn new<'a>(
        n: usize,
        elements: &[Vec<u32>],
        kinds: &[u32],
        matrix: impl Fn(u32) -> &'a [f64],
        rank: &[u32],
        progress: &mut dyn FnMut(f64) -> bool,
    ) -> Result<Factor, Error> {
        let mut blocks = structure(n, elements);
        // Below its own columns the order of the rows is free
        for block in &mut blocks {
            block.rows[block.columns..].sort_unstable_by_key(|r| rank[*r as usize]);
        }
        let recipes = recipes(n, &mut blocks, elements, kinds);
        let mut offsets = Vec::with_capacity(recipes.len());
        let mut size = 0;
        for recipe in &recipes {
            offsets.push(size);
            size += recipe.columns * recipe.rows;
        }
        if size > MAX_VALUES {
            return Err(Error::Memory);
        }
        let mut values = Vec::new();
        values.try_reserve_exact(size).map_err(|_| Error::Memory)?;
        values.resize(size, 0.0);
        let mut factor = Factor { blocks, values, offsets };
        factor.eliminate(&recipes, matrix, progress)?;
        Ok(factor)
    }

    /// Numbers stored in the factor.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    fn eliminate<'a>(&mut self, recipes: &[Recipe], matrix: impl Fn(u32) -> &'a [f64], progress: &mut dyn FnMut(f64) -> bool) -> Result<(), Error> {
        let work = |r: &Recipe| r.columns as f64 * (r.rows as f64).powi(2);
        let total: f64 = recipes.iter().map(work).sum();
        let mut done = 0.0;
        // How often what a piece leaves over is still needed
        let mut uses = vec![0usize; recipes.len()];
        recipes.iter().flat_map(|r| &r.children).for_each(|(child, _)| uses[*child] += 1);
        let mut rests: Vec<Vec<f64>> = Vec::with_capacity(recipes.len());
        let mut packed = Packed::new();
        for (recipe, offset) in recipes.iter().zip(&self.offsets) {
            let (width, height) = (recipe.columns, recipe.rows);
            let below = height - width;
            let own = &mut self.values[*offset..offset + width * height];
            let mut rest = Vec::new();
            rest.try_reserve_exact(below * below).map_err(|_| Error::Memory)?;
            rest.resize(below * below, 0.0);
            for (kind, places) in &recipe.elements {
                let k = matrix(*kind);
                for (a, row) in places.iter().enumerate().filter(|(_, p)| **p != HELD) {
                    let row = *row as usize;
                    for (b, column) in places.iter().enumerate().filter(|(_, p)| **p as usize <= row) {
                        let value = k[a * places.len() + b];
                        let column = *column as usize;
                        if column < width {
                            own[row * width + column] += value;
                        } else {
                            rest[(row - width) * below + column - width] += value;
                        }
                    }
                }
            }
            for (child, places) in &recipe.children {
                for (line, (a, row)) in rests[*child].chunks_exact(places.len()).zip(places.iter().enumerate()) {
                    add_line(own, &mut rest, [width, below], &line[..=a], &places[..=a], *row as usize);
                }
                uses[*child] -= 1;
                if uses[*child] == 0 {
                    rests[*child] = Vec::new();
                }
            }
            let mut go_on = |part: f64| progress((done + part * work(recipe)) / total);
            if !go_on(0.0) {
                return Err(Error::Cancelled);
            }
            dense(own, width, height, 0, width, &mut packed, &mut |part| go_on(0.5 * part))?;
            // In strips of rows, so that a large piece can be cancelled as well
            for from in (0..below).step_by(STRIP) {
                let to = below.min(from + STRIP);
                if below > STRIP && !go_on(0.5 + 0.5 * (from as f64 / below as f64).powi(2)) {
                    return Err(Error::Cancelled);
                }
                packed.subtract(&mut rest, below, Some(&own[width * width..]), width, [from, 0, 0], [to - from, to, width]);
            }
            done += work(recipe);
            rests.push(rest);
        }
        Ok(())
    }

    /// Solves K x = b.
    pub fn solve(&self, b: &[f64]) -> Vec<f64> {
        let mut x = b.to_vec();
        let mut part = Vec::new();
        for block in &self.blocks {
            let w = block.columns;
            let values = &self.values[self.offsets[block.piece]..][..block.size()];
            for i in 0..w {
                let line = &values[i * w..i * w + i + 1];
                let own = &x[block.first..block.first + i];
                x[block.first + i] = (x[block.first + i] - dot(&line[..i], own)) / line[i];
            }
            part.clear();
            part.extend_from_slice(&x[block.first..block.first + w]);
            for (line, r) in values[w * w..].chunks_exact(w).zip(&block.rows[w..]) {
                x[*r as usize] -= dot(line, &part);
            }
        }
        for block in self.blocks.iter().rev() {
            let w = block.columns;
            let values = &self.values[self.offsets[block.piece]..][..block.size()];
            part.clear();
            part.extend_from_slice(&x[block.first..block.first + w]);
            for (line, r) in values[w * w..].chunks_exact(w).zip(&block.rows[w..]) {
                axpy(&mut part, -x[*r as usize], line);
            }
            for i in (0..w).rev() {
                let line = &values[i * w..i * w + i + 1];
                part[i] /= line[i];
                let value = part[i];
                axpy(&mut part[..i], -value, &line[..i]);
            }
            x[block.first..block.first + w].copy_from_slice(&part);
        }
        x
    }
}

/// Adds one row of what a block left over to the block it goes to: its own
/// `width` columns and the rest beside them. Only the lower half is kept, so a
/// value whose row comes before its column changes sides.
#[inline(never)]
fn add_line(own: &mut [f64], rest: &mut [f64], [width, below]: [usize; 2], values: &[f64], columns: &[u32], row: usize) {
    for (value, column) in values.iter().zip(columns) {
        let column = *column as usize;
        let (row, column) = if column > row { (column, row) } else { (row, column) };
        if column < width {
            own[row * width + column] += value;
        } else {
            rest[(row - width) * below + column - width] += value;
        }
    }
}

/// Sum of the products; four at a time, which the compiler may not do itself
/// because it changes the rounding.
#[inline(never)]
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let (a4, a_rest) = a.as_chunks::<4>();
    let (b4, b_rest) = b.as_chunks::<4>();
    let mut sum = [0.0; 4];
    for (a, b) in a4.iter().zip(b4) {
        for i in 0..4 {
            sum[i] += a[i] * b[i];
        }
    }
    (sum[0] + sum[1]) + (sum[2] + sum[3]) + a_rest.iter().zip(b_rest).map(|(a, b)| a * b).sum::<f64>()
}

/// y += a x
///
/// Like [`dot`] a function of its own for the reason given at [`tiles`].
#[inline(never)]
pub fn axpy(y: &mut [f64], a: f64, x: &[f64]) {
    for (y, x) in y.iter_mut().zip(x) {
        *y += a * x;
    }
}

/// Columns factorised one by one; beyond that the block is halved.
const SMALL: usize = 16;

/// Factorises the columns `from..to` of a dense block in place, all rows from
/// `from` on. The columns left of it have been subtracted already.
fn dense(
    l: &mut [f64],
    width: usize,
    height: usize,
    from: usize,
    to: usize,
    packed: &mut Packed,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<(), Error> {
    if to - from > SMALL {
        // A whole number of small steps on the left
        let middle = from + (to - from).div_ceil(2 * SMALL) * SMALL;
        dense(l, width, height, from, middle, packed, progress)?;
        if to - from > 256 && !progress(middle as f64 / width as f64) {
            return Err(Error::Cancelled);
        }
        packed.subtract(l, width, None, width, [middle, middle, from], [height - middle, to - middle, middle - from]);
        return dense(l, width, height, middle, to, packed, progress);
    }
    let mut inverse = [0.0; SMALL];
    for i in from..height {
        let (above, line) = l.split_at_mut(i * width);
        let line = &mut line[from..to];
        for j in 0..line.len().min(i - from) {
            let other = &above[(from + j) * width + from..][..j];
            line[j] = (line[j] - dot(&line[..j], other)) * inverse[j];
        }
        if i < to {
            let j = i - from;
            let before = line[j];
            let pivot = before - dot(&line[..j], &line[..j]);
            // Also refuses NaN. What is left of the diagonal is rounding error:
            // the supports do not hold the model
            if !(pivot > 1e-14 * before.abs()) || !pivot.is_finite() {
                return Err(Error::Singular);
            }
            line[j] = pivot.sqrt();
            inverse[j] = 1.0 / line[j];
        }
    }
    Ok(())
}

/// Rows of a product calculated between two looks at whether to go on.
const STRIP: usize = 240;
/// Depth of a packed piece: 128 columns of A and B.
const DEPTH: usize = 128;
/// Rows of A in a packed piece.
const ROWS: usize = 60;
/// Rows of A handled at once, as many as there are registers for.
const STEP: usize = if cfg!(target_family = "wasm") { 4 } else { 6 };

/// Buffers for the product of two dense matrices, with the numbers in the order
/// in which they are needed.
struct Packed {
    a: Vec<f64>,
    b: Vec<f64>,
}

impl Packed {
    fn new() -> Packed {
        Packed { a: Vec::new(), b: Vec::new() }
    }

    /// C -= A Bᵀ, only on and below the diagonal of C.
    ///
    /// A and B are rows of the same matrix: row i of C belongs to its row i,
    /// column j of C to its row j. It is read from `source`, or from `target`
    /// itself, left of the columns written.
    ///
    /// * `target`, `stride` - the matrix C lies in, and its row length
    /// * `source`, `source_stride` - the same for A and B
    /// * `at` - first row and column of C in `target`, the row not above the
    ///   column; first column of A
    /// * `size` - rows and columns of C, columns of A
    fn subtract(&mut self, target: &mut [f64], stride: usize, source: Option<&[f64]>, source_stride: usize, at: [usize; 3], size: [usize; 3]) {
        // With the wider registers of nearly every PC where there are some; a
        // browser has 128-bit ones, for which the general version is compiled
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
            return self.run::<8, true>(target, stride, source, source_stride, at, size);
        }
        self.run::<4, false>(target, stride, source, source_stride, at, size);
    }

    /// `FUSED` only on a processor with AVX2 and FMA.
    fn run<const WIDTH: usize, const FUSED: bool>(
        &mut self,
        target: &mut [f64],
        stride: usize,
        source: Option<&[f64]>,
        source_stride: usize,
        at: [usize; 3],
        size: [usize; 3],
    ) {
        let [rows, columns, depth] = size;
        let [row, column, left] = at;
        for d in (0..depth).step_by(DEPTH) {
            let k = DEPTH.min(depth - d);
            {
                let source = source.unwrap_or(target);
                let line = |i: usize| &source[(column + i) * source_stride + left + d..][..k];
                pack::<WIDTH>(&mut self.b, columns, k, line);
            }
            for r in (0..rows).step_by(ROWS) {
                let m = ROWS.min(rows - r);
                {
                    let source = source.unwrap_or(target);
                    let line = |i: usize| &source[(row + r + i) * source_stride + left + d..][..k];
                    pack::<STEP>(&mut self.a, m, k, line);
                }
                let target = &mut target[(row + r) * stride + column..];
                #[cfg(target_arch = "x86_64")]
                if FUSED {
                    // SAFETY: `subtract` has checked that the processor has both.
                    unsafe { tiles_avx2(target, stride, &self.a, &self.b, [row - column + r, m, columns, k]) };
                    continue;
                }
                tiles(target, stride, &self.a, &self.b, [row - column + r, m, columns, k]);
            }
        }
    }
}

/// Copies lines in groups of `GROUP`, within a group column by column. What is
/// missing in the last group is zero.
#[inline(never)]
fn pack<'a, const GROUP: usize>(buffer: &mut Vec<f64>, lines: usize, k: usize, line: impl Fn(usize) -> &'a [f64]) {
    buffer.clear();
    buffer.resize(lines.div_ceil(GROUP) * GROUP * k, 0.0);
    for (g, group) in buffer.chunks_exact_mut(GROUP * k).enumerate() {
        for q in 0..GROUP.min(lines - g * GROUP) {
            for (to, from) in group.iter_mut().skip(q).step_by(GROUP).zip(line(g * GROUP + q)) {
                *to = *from;
            }
        }
    }
}

/// Subtracts a packed piece of A times all of B from the rows of C they belong
/// to; `size`: how far below the diagonal these rows start, their number,
/// columns of C, depth.
///
/// A function of its own, and called often: a browser starts with quickly
/// compiled, slow code and swaps in the fast version of a function only when it
/// is called again. As part of the loop around it, which runs once, this would
/// stay slow to the end - by a factor of five.
#[inline(never)]
fn tiles(target: &mut [f64], stride: usize, a: &[f64], b: &[f64], size: [usize; 4]) {
    run_tiles::<4, false>(target, stride, a, b, size);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
fn tiles_avx2(target: &mut [f64], stride: usize, a: &[f64], b: &[f64], size: [usize; 4]) {
    run_tiles::<8, true>(target, stride, a, b, size);
}

#[inline(always)]
fn run_tiles<const WIDTH: usize, const FUSED: bool>(
    target: &mut [f64],
    stride: usize,
    a: &[f64],
    b: &[f64],
    [first, rows, columns, k]: [usize; 4],
) {
    for (b, j) in b.chunks_exact(k * WIDTH).zip((0..columns.min(first + rows)).step_by(WIDTH)) {
        let n = WIDTH.min(columns - j);
        for (a, i) in a.chunks_exact(k * STEP).zip((0..rows).step_by(STEP)) {
            if j >= first + i + STEP {
                continue;
            }
            #[cfg(target_feature = "simd128")]
            let sum = product_simd128(a, b);
            #[cfg(not(target_feature = "simd128"))]
            let sum = product::<WIDTH, FUSED>(a, b);
            for (q, sum) in sum.iter().enumerate().take(STEP.min(rows - i)) {
                let start = (i + q) * stride + j;
                for (c, s) in target[start..start + n].iter_mut().zip(sum) {
                    *c -= s;
                }
            }
        }
    }
}

/// The innermost loop: `STEP` rows of A times `WIDTH` rows of B.
#[cfg(not(target_feature = "simd128"))]
#[inline(always)]
fn product<const WIDTH: usize, const FUSED: bool>(a: &[f64], b: &[f64]) -> [[f64; WIDTH]; STEP] {
    let mut sum = [[0.0; WIDTH]; STEP];
    for (a, b) in a.as_chunks::<STEP>().0.iter().zip(b.as_chunks::<WIDTH>().0) {
        for i in 0..STEP {
            for j in 0..WIDTH {
                sum[i][j] = if FUSED { a[i].mul_add(b[j], sum[i][j]) } else { sum[i][j] + a[i] * b[j] };
            }
        }
    }
    sum
}

/// The same for the browser, written out: left to itself the compiler works on
/// single numbers here.
#[cfg(target_feature = "simd128")]
#[inline(always)]
fn product_simd128(a: &[f64], b: &[f64]) -> [[f64; 4]; STEP] {
    use std::arch::wasm32::{f64x2_add, f64x2_extract_lane, f64x2_mul, f64x2_splat, v128_load};
    let mut sum = [[f64x2_splat(0.0); 2]; STEP];
    for (a, b) in a.as_chunks::<STEP>().0.iter().zip(b.as_chunks::<4>().0) {
        // SAFETY: `b` holds four numbers, and any alignment will do.
        let b = unsafe { [v128_load(b.as_ptr().cast()), v128_load(b[2..].as_ptr().cast())] };
        for (sum, a) in sum.iter_mut().zip(a) {
            let a = f64x2_splat(*a);
            sum[0] = f64x2_add(sum[0], f64x2_mul(a, b[0]));
            sum[1] = f64x2_add(sum[1], f64x2_mul(a, b[1]));
        }
    }
    sum.map(|[p, q]| [f64x2_extract_lane::<0>(p), f64x2_extract_lane::<1>(p), f64x2_extract_lane::<0>(q), f64x2_extract_lane::<1>(q)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A random symmetric positive definite matrix per element.
    fn elements(n: usize, count: usize, size: usize) -> (Vec<Vec<u32>>, Vec<Vec<f64>>) {
        let mut state = 12345u64;
        let mut random = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut lists = Vec::new();
        let mut matrices = Vec::new();
        for e in 0..count {
            // Neighbouring unknowns, some twice and some held
            let list: Vec<u32> = (0..size)
                .map(|_| if random() < 0.05 { HELD } else { ((e * n / count) + (random() * 30.0) as usize).min(n - 1) as u32 })
                .collect();
            let g: Vec<f64> = (0..size * size).map(|_| random() - 0.5).collect();
            let mut k = vec![0.0; size * size];
            for i in 0..size {
                for j in 0..size {
                    k[i * size + j] = (0..size).map(|q| g[i * size + q] * g[j * size + q]).sum::<f64>() + if i == j { 0.5 } else { 0.0 };
                }
            }
            lists.push(list);
            matrices.push(k);
        }
        (lists, matrices)
    }

    #[test]
    fn solution_satisfies_the_equations() {
        for (n, count, size) in [(1, 1, 3), (40, 30, 6), (400, 300, 12), (900, 2000, 20)] {
            let (lists, matrices) = elements(n, count, size);
            // Unknowns no element touches have no stiffness
            let mut used = vec![false; n];
            lists.iter().flatten().filter(|u| **u != HELD).for_each(|u| used[*u as usize] = true);
            let mut number = vec![HELD; n];
            let mut m = 0;
            for (i, u) in used.iter().enumerate() {
                if *u {
                    number[i] = m;
                    m += 1;
                }
            }
            let n = m as usize;
            let lists: Vec<Vec<u32>> = lists.iter().map(|l| l.iter().map(|u| if *u == HELD { HELD } else { number[*u as usize] }).collect()).collect();
            let order: Vec<u32> = (0..count as u32).collect();
            let rank: Vec<u32> = (0..n as u32).rev().collect();
            let factor = Factor::new(n, &lists, &order, |e| &matrices[e as usize], &rank, &mut |_| true).unwrap();
            let b: Vec<f64> = (0..n).map(|i| ((i * 37 % 11) as f64) - 5.0).collect();
            let x = factor.solve(&b);
            let mut r = b.clone();
            for (list, k) in lists.iter().zip(&matrices) {
                for (i, u) in list.iter().enumerate().filter(|(_, u)| **u != HELD) {
                    r[*u as usize] -= list.iter().enumerate().filter(|(_, v)| **v != HELD).map(|(j, v)| k[i * list.len() + j] * x[*v as usize]).sum::<f64>();
                }
            }
            assert!(dot(&r, &r).sqrt() < 1e-9 * dot(&b, &b).sqrt(), "{n}: {}", dot(&r, &r).sqrt());
        }
    }

    /// The general and the wide version of the product agree with the sum
    /// written out.
    #[test]
    fn product_matches_the_definition() {
        for (rows, columns, depth) in [(1, 1, 1), (7, 5, 3), (70, 33, 130), (131, 131, 257)] {
            let a: Vec<f64> = (0..rows * depth).map(|i| ((i * 7919 % 101) as f64) / 50.0 - 1.0).collect();
            let mut wide = vec![0.0; rows * columns];
            let mut general = wide.clone();
            Packed::new().subtract(&mut wide, columns, Some(&a), depth, [0; 3], [rows, columns, depth]);
            Packed::new().run::<4, false>(&mut general, columns, Some(&a), depth, [0; 3], [rows, columns, depth]);
            // The same in strips of rows, as `eliminate` calls it
            let mut strips = vec![0.0; rows * columns];
            for from in (0..rows).step_by(50) {
                let to = rows.min(from + 50);
                Packed::new().subtract(&mut strips, columns, Some(&a), depth, [from, 0, 0], [to - from, columns.min(to), depth]);
            }
            for i in 0..rows {
                for j in 0..columns.min(i + 1) {
                    let exact: f64 = -(0..depth).map(|p| a[i * depth + p] * a[j * depth + p]).sum::<f64>();
                    for c in [&wide, &general, &strips] {
                        assert!((c[i * columns + j] - exact).abs() < 1e-11);
                    }
                }
            }
        }
    }

    #[test]
    fn singular_matrices_are_reported() {
        let k = [1.0, 2.0, 2.0, 1.0];
        assert!(matches!(Factor::new(2, &[vec![0, 1]], &[0], |_| &k, &[0, 1], &mut |_| true), Err(Error::Singular)));
        let k = [1.0, -1.0, -1.0, 1.0];
        assert!(matches!(Factor::new(2, &[vec![0, 1]], &[0], |_| &k, &[0, 1], &mut |_| true), Err(Error::Singular)));
        let k = [f64::NAN; 4];
        assert!(matches!(Factor::new(2, &[vec![0, 1]], &[0], |_| &k, &[0, 1], &mut |_| true), Err(Error::Singular)));
        let k = [2.0, -1.0, -1.0, 2.0];
        assert!(matches!(Factor::new(2, &[vec![0, 1]], &[0], |_| &k, &[0, 1], &mut |_| false), Err(Error::Cancelled)));
    }
}
