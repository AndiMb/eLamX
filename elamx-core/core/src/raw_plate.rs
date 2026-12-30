//! Raw data of the plate analyses: buckling, vibration and bending. See
//! [`crate::raw`] for the shape.

use crate::clt::CltLaminate;
use crate::mathtools::{SquareMatrix, Vectors};
use crate::model::Material;
use crate::plate::vibration::matrices as vibration_matrices;
use crate::plate::{
    calculate_buckling_with_shapes, calculate_vibration_with_shapes, Ansatz, BoundaryCondition, BucklingInput,
    BucklingProblem, DMatrixKind, DeformationInput, DeformationProblem, VibrationInput,
};
use crate::raw::{Axis, Quantity, RawOptions, Text};
use crate::raw_clt::{column, row, Raw, THREE};
use std::collections::HashMap;

type Materials = HashMap<String, Material>;
type Answer = Result<(Vec<Quantity>, Vec<Text>), String>;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Labels of the amplitudes a_ij in the order of the system matrices.
fn terms(m: usize, n: usize) -> Vec<String> {
    (1..=m).flat_map(|i| (1..=n).map(move |j| format!("a{i},{j}"))).collect()
}

fn unknowns(de: &str, en: &str, m: usize, n: usize) -> Axis {
    Axis::new(de, en, terms(m, n))
}

fn shape_axes(m: usize, n: usize) -> Vec<Axis> {
    vec![Axis::numbered("Glied in x", "Term in x", m), Axis::numbered("Glied in y", "Term in y", n)]
}

fn matrix(raw: &mut Raw, [id, symbol, de, en]: [&str; 4], (m, n): (usize, usize), values: &SquareMatrix) {
    let axes = vec![unknowns("Zeile", "Row", m, n), unknowns("Spalte", "Column", m, n)];
    raw.add(id, symbol, de, en, "", axes, values.values().to_vec());
}

/// What all three have in common: the laminate, the D matrix used and how the
/// deflection is described.
#[allow(clippy::too_many_arguments)]
fn begin(
    method: &'static str,
    laminate: &CltLaminate,
    materials: &Materials,
    kind: DMatrixKind,
    ansatz: Ansatz,
    bc: [BoundaryCondition; 2],
    size: (usize, usize),
    options: &RawOptions,
) -> (Raw, Vec<Text>) {
    let mut raw = Raw::new(method);
    raw.laminate(laminate, materials);
    raw.add(
        "d_used", "D", "Verwendete Biegesteifigkeit", "Bending stiffness used", "Nmm",
        vec![row(&THREE), column(&THREE)], kind.matrix(laminate).concat(),
    );
    let (x, y) = (bc[0].code(), bc[1].code());
    let (m, n) = size;
    let mut notes = vec![match ansatz {
        Ansatz::Beam => Text::new(
            &format!("Ritz-Ansatz w = Σ a_ij X_i(x) Y_j(y) mit {m} × {n} Balkeneigenfunktionen, Ränder {x} in x und {y} in y."),
            &format!("Ritz series w = Σ a_ij X_i(x) Y_j(y) with {m} × {n} beam functions, edges {x} in x and {y} in y."),
        ),
        Ansatz::Legendre => Text::new(
            &format!("Ritz-Ansatz w = Σ a_ij X_i(x) Y_j(y) mit {m} × {n} Legendre-Polynomen, die die Randbedingungen erfüllen ({x} in x, {y} in y); an Steifen und Einzellasten in Abschnitte geteilt."),
            &format!("Ritz series w = Σ a_ij X_i(x) Y_j(y) with {m} × {n} Legendre polynomials that satisfy the edge conditions ({x} in x, {y} in y); split into sections at stiffeners and point loads."),
        ),
    }];
    if !options.matrices {
        notes.push(Text::new(
            "Die Systemmatrizen fehlen hier; sie werden auf Wunsch mitgeliefert.",
            "The system matrices are left out; they are supplied on request.",
        ));
    }
    (raw, notes)
}

/// Eigenvectors as a table mode × amplitude, or a note that they are missing.
fn eigenvectors(raw: &mut Raw, notes: &mut Vec<Text>, shapes: &[Vec<f64>], m: usize, n: usize, options: &RawOptions) {
    if !options.eigenvectors {
        notes.push(Text::new(
            "Von den Eigenvektoren ist nur der maßgebende enthalten; alle werden auf Wunsch mitgeliefert.",
            "Of the eigenvectors only the governing one is included; all are supplied on request.",
        ));
        return;
    }
    raw.add(
        "eigenvectors", "a", "Eigenvektoren (Länge 1)", "Eigenvectors (length 1)", "",
        vec![Axis::numbered("Eigenform", "Mode", shapes.len()), unknowns("Amplitude", "Amplitude", m, n)],
        shapes.concat(),
    );
}

fn shapes_wanted(options: &RawOptions) -> usize {
    if options.eigenvectors { usize::MAX } else { 1 }
}

pub fn buckling(laminate: &CltLaminate, materials: &Materials, input: &BucklingInput, options: &RawOptions) -> Answer {
    let (m, n) = (input.m, input.n);
    let problem = BucklingProblem::new(input).map_err(text)?;
    let vectors =
        if options.eigenvectors { Vectors::First(usize::MAX) } else { Vectors::FirstPositive(shapes_wanted(options)) };
    let result = calculate_buckling_with_shapes(laminate, input, vectors).map_err(text)?;
    let (mut raw, mut notes) =
        begin("buckling", laminate, materials, input.d_matrix, input.ansatz, [input.bc_x, input.bc_y], (m, n), options);
    raw.add(
        "load", "n", "Bezugslast", "Reference load", "N/mm",
        vec![Axis::new("Komponente", "Component", ["nx", "ny", "nxy"])], vec![input.n_x, input.n_y, input.n_xy],
    );
    notes.push(Text::new(
        "Eigenwertproblem (K + λ Kg) a = 0. Maßgebend ist der kleinste positive Eigenwert; negative gehören zur umgekehrten Last.",
        "Eigenvalue problem (K + λ Kg) a = 0. The smallest positive eigenvalue governs; negative ones belong to the reversed load.",
    ));
    if options.matrices {
        let matrices = problem.matrices(laminate);
        matrix(&mut raw, ["stiffness_matrix", "K", "Steifigkeitsmatrix", "Stiffness matrix"], (m, n), &matrices.stiffness);
        matrix(&mut raw, ["geometric_stiffness_matrix", "Kg", "Geometrische Steifigkeitsmatrix", "Geometric stiffness matrix"], (m, n), &matrices.geometric_stiffness);
    }
    raw.add(
        "eigenvalues", "λ", "Eigenwerte (Lastfaktoren)", "Eigenvalues (load factors)", "",
        vec![Axis::numbered("Eigenform", "Mode", result.modes.len())], result.modes.iter().map(|mode| mode.eigenvalue).collect(),
    );
    if let (Some(factor), Some(critical)) = (result.critical_factor, result.n_crit) {
        raw.scalar("critical_factor", "λ_krit", "Kleinster positiver Lastfaktor", "Smallest positive load factor", "", factor);
        raw.add(
            "critical_load", "n_krit", "Beullast", "Buckling load", "N/mm",
            vec![Axis::new("Komponente", "Component", ["nx", "ny", "nxy"])], critical.to_vec(),
        );
        if let Some(mode) = result.modes.iter().find(|mode| mode.eigenvalue == factor && !mode.shape.is_empty()) {
            raw.add("critical_shape", "a", "Amplituden der maßgebenden Beulform", "Amplitudes of the governing mode", "", shape_axes(m, n), mode.shape.concat());
        }
    } else {
        notes.push(Text::new("Unter dieser Last beult die Platte nicht.", "The plate does not buckle under this load."));
    }
    let shapes: Vec<Vec<f64>> = result.modes.iter().map(|mode| mode.shape.concat()).collect();
    eigenvectors(&mut raw, &mut notes, &shapes, m, n, options);
    Ok((raw.quantities, notes))
}

pub fn vibration(laminate: &CltLaminate, materials: &Materials, input: &VibrationInput, options: &RawOptions) -> Answer {
    let (m, n) = (input.m, input.n);
    let result = calculate_vibration_with_shapes(laminate, input, Vectors::First(shapes_wanted(options))).map_err(text)?;
    let (mut raw, mut notes) =
        begin("vibration", laminate, materials, input.d_matrix, input.ansatz, [input.bc_x, input.bc_y], (m, n), options);
    let moments = laminate.mass_moments();
    raw.add(
        "mass_moments", "I", "Massenmomente je Fläche (I0 in t/mm², I1 in t/mm, I2 in t)", "Mass moments per area (I0 in t/mm², I1 in t/mm, I2 in t)", "",
        vec![Axis::new("Moment", "Moment", ["I0", "I1", "I2"])], vec![moments.i0, moments.i1, moments.i2],
    );
    notes.push(Text::new("Eigenwertproblem (K − ω² M) a = 0.", "Eigenvalue problem (K − ω² M) a = 0."));
    if options.matrices {
        let (matrices, _) = vibration_matrices(laminate, input).map_err(text)?;
        let mut mass = matrices.mass;
        for i in 0..mass.size() {
            mass.row_mut(i).iter_mut().for_each(|v| *v = -*v + 0.0);
        }
        matrix(&mut raw, ["stiffness_matrix", "K", "Steifigkeitsmatrix", "Stiffness matrix"], (m, n), &matrices.stiffness);
        matrix(&mut raw, ["mass_matrix", "M", "Massenmatrix", "Mass matrix"], (m, n), &mass);
    }
    let modes = || vec![Axis::numbered("Eigenform", "Mode", result.modes.len())];
    raw.add("eigenvalues", "ω²", "Eigenwerte (Quadrate der Eigenkreisfrequenzen)", "Eigenvalues (squares of the angular frequencies)", "1/s²", modes(), result.modes.iter().map(|mode| mode.eigenvalue).collect());
    raw.add("frequencies", "f", "Eigenfrequenzen", "Natural frequencies", "Hz", modes(), result.modes.iter().map(|mode| mode.frequency).collect());
    raw.add("fundamental_shape", "a", "Amplituden der ersten Eigenform", "Amplitudes of the first mode", "", shape_axes(m, n), result.modes[0].shape.concat());
    let shapes: Vec<Vec<f64>> = result.modes.iter().map(|mode| mode.shape.concat()).collect();
    eigenvectors(&mut raw, &mut notes, &shapes, m, n, options);
    Ok((raw.quantities, notes))
}

pub fn deformation(laminate: &CltLaminate, materials: &Materials, input: &DeformationInput, options: &RawOptions) -> Answer {
    let (m, n) = (input.m, input.n);
    let problem = DeformationProblem::new(input).map_err(text)?;
    let result = problem.calculate(laminate).map_err(text)?;
    let (mut raw, mut notes) =
        begin("deformation", laminate, materials, input.d_matrix, input.ansatz, [input.bc_x, input.bc_y], (m, n), options);
    notes.push(Text::new("Gleichungssystem K a = f.", "System of equations K a = f."));
    if options.matrices {
        matrix(&mut raw, ["stiffness_matrix", "K", "Steifigkeitsmatrix", "Stiffness matrix"], (m, n), &problem.stiffness(laminate));
    }
    raw.add("load_vector", "f", "Lastvektor", "Load vector", "", shape_axes(m, n), problem.load().to_vec());
    raw.add("coefficients", "a", "Amplituden der Durchbiegung", "Amplitudes of the deflection", "mm", shape_axes(m, n), result.coefficients.concat());
    raw.scalar("max_deflection", "w_max", "Größte Durchbiegung", "Largest deflection", "mm", result.max_deflection);
    raw.scalar("min_deflection", "w_min", "Kleinste Durchbiegung", "Smallest deflection", "mm", result.min_deflection);
    raw.add(
        "max_at", "", "Ort der größten Durchbiegung", "Position of the largest deflection", "mm",
        vec![Axis::new("Komponente", "Component", ["x", "y"])], result.max_at.to_vec(),
    );
    Ok((raw.quantities, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Laminate, Layer};
    use crate::plate::{NamedLoad, TransverseLoad};

    fn values(quantities: &[Quantity], id: &str) -> Vec<f64> {
        quantities.iter().find(|q| q.id == id).unwrap_or_else(|| panic!("{id}")).values.iter().map(|v| v.0).collect()
    }

    /// The raw data are complete: K a = -lambda Kg a, K a = omega^2 M a and
    /// K a = f hold with nothing but the numbers handed out.
    #[test]
    fn the_equations_can_be_checked_with_the_raw_data() {
        let materials: Materials =
            [("m".to_string(), Material::new("m", "", 140000.0, 9000.0, 0.3, 4600.0, 1.6e-9))].into();
        let mut laminate = Laminate::new("l", "l");
        laminate.symmetric = true;
        for angle in [45.0, 0.0, 90.0] {
            laminate.layers.push(Layer::new("p", "", "m", angle, 0.25));
        }
        let clt = CltLaminate::new(&laminate, &materials).unwrap();
        let options = RawOptions { matrices: true, eigenvectors: true };
        let size = 20;
        let check = |k: &[f64], a: &[f64], right: &dyn Fn(usize) -> f64| {
            let scale = (0..size).map(|i| k[i * size + i]).fold(0.0, f64::max) * a.iter().fold(0.0, |m: f64, v| m.max(v.abs()));
            for i in 0..size {
                let left: f64 = (0..size).map(|j| k[i * size + j] * a[j]).sum();
                assert!((left - right(i)).abs() < 1e-9 * scale, "{left} {}", right(i));
            }
        };
        let times = |m: &[f64], a: &[f64], i: usize| (0..size).map(|j| m[i * size + j] * a[j]).sum::<f64>();

        let input = BucklingInput { n_x: -10.0, n_xy: 4.0, m: 5, n: 4, ..Default::default() };
        let (raw, _) = buckling(&clt, &materials, &input, &options).unwrap();
        let (k, kg) = (values(&raw, "buckling.stiffness_matrix"), values(&raw, "buckling.geometric_stiffness_matrix"));
        let (a, factor) = (values(&raw, "buckling.critical_shape"), values(&raw, "buckling.critical_factor")[0]);
        check(&k, &a, &|i| -factor * times(&kg, &a, i));

        let input = VibrationInput { m: 5, n: 4, ..Default::default() };
        let (raw, _) = vibration(&clt, &materials, &input, &options).unwrap();
        let (k, mass) = (values(&raw, "vibration.stiffness_matrix"), values(&raw, "vibration.mass_matrix"));
        let (a, squares) = (values(&raw, "vibration.eigenvectors"), values(&raw, "vibration.eigenvalues"));
        for (mode, square) in squares.iter().enumerate() {
            let a = &a[mode * size..][..size];
            check(&k, a, &|i| square * times(&mass, a, i));
        }

        let loads = vec![NamedLoad { name: "q".into(), load: TransverseLoad::Surface { force: 0.01 } }];
        let input = DeformationInput { m: 5, n: 4, loads, ..Default::default() };
        let (raw, _) = deformation(&clt, &materials, &input, &options).unwrap();
        let (k, f) = (values(&raw, "deformation.stiffness_matrix"), values(&raw, "deformation.load_vector"));
        check(&k, &values(&raw, "deformation.coefficients"), &|i| f[i]);

        // Without the options only the large quantities are missing.
        let (short, notes) = deformation(&clt, &materials, &input, &RawOptions::default()).unwrap();
        assert_eq!(short.len() + 1, raw.len());
        assert_eq!(notes.len(), 3);
    }
}
