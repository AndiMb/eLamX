//! Raw data of the laminate analysis and what builds on it: ply results, last
//! ply failure, pressure vessel, stiffness over the angle, failure bodies and
//! carpet plots. See [`crate::raw`] for the shape.
//!
//! Everything is computed again from the input; nothing here changes a result
//! or slows the ordinary calculation down. The names of failure modes are
//! texts and therefore only in the ordinary answer; here the kind of failure
//! is a number: 0 none, 1 fibre, 2 matrix, 4 material.

use crate::carpet::{carpet_plot, CarpetValue};
use crate::clt::{
    alpha_global, beta_global, calculate_last_ply_failure_observed, calculate_pressure_vessel,
    determine_values, get_layer_results_with_middle, CltLaminate,
    LastPlyFailureInput, LayerResult, Loads, PressureVesselInput, StrainParts, Strains,
};
use crate::detail::interlaminar::{self, TransverseForces};
use crate::failure::{
    failure_envelope, laminate_envelope, Criterion, CriterionRegistry, FailureType, LaminateEnvelopeInput,
    ReserveFactor, Strength,
};
use crate::mathtools::{self, Matrix};
use crate::model::{Laminate, Material};
use crate::raw::{Axis, Quantity, Text};
use std::collections::HashMap;

type Materials = HashMap<String, Material>;

const STRESS: [&str; 3] = ["σx", "σy", "τxy"];
const STRAIN: [&str; 3] = ["εx", "εy", "γxy"];
const LOCAL_STRESS: [&str; 3] = ["σ∥", "σ⊥", "τ∥⊥"];
const LOCAL_STRAIN: [&str; 3] = ["ε∥", "ε⊥", "γ∥⊥"];
const FORCES: [&str; 6] = ["nx [N/mm]", "ny [N/mm]", "nxy [N/mm]", "mx [N]", "my [N]", "mxy [N]"];
const DEFORMATIONS: [&str; 6] = ["εx [-]", "εy [-]", "γxy [-]", "κx [1/mm]", "κy [1/mm]", "κxy [1/mm]"];
pub(crate) const THREE: [&str; 3] = ["1", "2", "3"];

fn component(labels: &[&str]) -> Axis {
    Axis::new("Komponente", "Component", labels.iter().copied())
}
pub(crate) fn row(labels: &[&str]) -> Axis {
    Axis::new("Zeile", "Row", labels.iter().copied())
}
pub(crate) fn column(labels: &[&str]) -> Axis {
    Axis::new("Spalte", "Column", labels.iter().copied())
}
fn plies(count: usize) -> Axis {
    Axis::numbered("Lage", "Ply", count)
}
fn side() -> Axis {
    Axis::new("Stelle", "Position", ["z−", "z+"])
}
fn number_labels(numbers: &[f64]) -> Vec<String> {
    numbers.iter().map(f64::to_string).collect()
}

fn flat(matrix: &Matrix) -> Vec<f64> {
    matrix.iter().flatten().copied().collect()
}

fn type_code(failure_type: FailureType) -> f64 {
    match failure_type {
        FailureType::Undamaged => 0.0,
        FailureType::FiberFailure => 1.0,
        FailureType::MatrixFailure => 2.0,
        FailureType::GeneralMaterialFailure => 4.0,
    }
}

const FAILURE_KINDS: (&str, &str) = (
    "Versagensart (0 keine, 1 Faser, 2 Matrix, 4 Material)",
    "Kind of failure (0 none, 1 fibre, 2 matrix, 4 material)",
);

/// Collects quantities under one prefix.
pub(crate) struct Raw {
    method: &'static str,
    pub quantities: Vec<Quantity>,
}

impl Raw {
    pub fn new(method: &'static str) -> Self {
        Raw { method, quantities: Vec::new() }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, id: &str, symbol: &str, de: &str, en: &str, unit: &str, axes: Vec<Axis>, values: Vec<f64>) {
        let id = format!("{}.{id}", self.method);
        self.quantities.push(Quantity::new(&id, symbol, Text::new(de, en), unit, axes, values));
    }

    pub fn scalar(&mut self, id: &str, symbol: &str, de: &str, en: &str, unit: &str, value: f64) {
        self.add(id, symbol, de, en, unit, Vec::new(), vec![value]);
    }

    /// The plies, their stiffnesses and what they add up to.
    pub fn laminate(&mut self, clt: &CltLaminate, materials: &Materials) {
        let layers = clt.layers();
        let n = layers.len();
        let per_ply = |f: &dyn Fn(&crate::clt::CltLayer) -> Vec<f64>| layers.iter().flat_map(f).collect::<Vec<f64>>();

        self.add("ply_angle", "α", "Lagenwinkel", "Ply angle", "°", vec![plies(n)], per_ply(&|l| vec![l.angle_deg]));
        self.add("ply_thickness", "t", "Lagendicke", "Ply thickness", "mm", vec![plies(n)], per_ply(&|l| vec![l.thickness]));
        self.add("ply_z", "z", "Lage der Lagenmitte", "Position of the ply's mid-plane", "mm", vec![plies(n)], per_ply(&|l| vec![l.zm]));
        self.add(
            "ply_embedded_thickness", "t_b", "Dicke des eingebetteten Blocks gleicher Lagen (0: am Rand)",
            "Thickness of the embedded block of equal plies (0: at a free surface)", "mm", vec![plies(n)],
            per_ply(&|l| vec![l.embedded_thickness]),
        );
        self.add(
            "ply_constants", "", "Kennwerte der Lagen", "Ply properties", "",
            vec![plies(n), component(&["E∥ [MPa]", "E⊥ [MPa]", "ν∥⊥ [-]", "ν⊥∥ [-]", "G∥⊥ [MPa]", "αT∥ [1/K]", "αT⊥ [1/K]", "β∥ [1/%]", "β⊥ [1/%]"])],
            per_ply(&|l| {
                let m = &materials[l.material_id()];
                vec![m.e_par, m.e_nor, m.nue12, m.nue21(), m.g, m.alpha_t_par, m.alpha_t_nor, m.beta_par, m.beta_nor]
            }),
        );
        self.add(
            "ply_strengths", "R", "Festigkeiten der Lagen", "Ply strengths", "MPa",
            vec![plies(n), component(&["R∥t", "R∥c", "R⊥t", "R⊥c", "R∥⊥"])],
            per_ply(&|l| Strength::ALL.iter().map(|s| s.of(&materials[l.material_id()])).collect()),
        );
        let stack = || vec![plies(n), row(&THREE), column(&THREE)];
        self.add(
            "transformation", "T", "Transformation der Verzerrungen global → lokal",
            "Strain transformation global → local", "", stack(),
            per_ply(&|l| mathtools::strain_transform(l.angle_deg.to_radians()).as_flattened().to_vec()),
        );
        self.add("q_local", "Q", "Reduzierte Steifigkeit, lokal", "Reduced stiffness, local", "MPa", stack(), per_ply(&|l| flat(l.q_matrix_local())));
        self.add("q_global", "Q̄", "Reduzierte Steifigkeit, global", "Reduced stiffness, global", "MPa", stack(), per_ply(&|l| flat(&l.q_matrix_global())));

        self.scalar("thickness", "t", "Laminatdicke", "Laminate thickness", "mm", clt.tges());
        self.stiffness(clt);
        self.add(
            "engineering_constants", "", "Ingenieurkonstanten (o: Querdehnung frei, m: verhindert, b: Biegung)",
            "Engineering constants (o: free to contract, m: prevented, b: bending)", "",
            vec![component(&[
                "Ex,o [MPa]", "Ey,o [MPa]", "Gxy,o [MPa]", "νxy,o [-]", "νyx,o [-]", "Ex,m [MPa]", "Ey,m [MPa]", "Gxy,m [MPa]",
                "νxy,m [-]", "νyx,m [-]", "Ex,b,o [MPa]", "Ey,b,o [MPa]", "Gxy,b,o [MPa]", "νxy,b,o [-]", "νyx,b,o [-]",
                "Ex,b,m [MPa]", "Ey,b,m [MPa]", "Gxy,b,m [MPa]", "νxy,b,m [-]", "νyx,b,m [-]",
            ])],
            // With contraction prevented there is no Poisson's ratio.
            vec![
                clt.ex_simple(), clt.ey_simple(), clt.g_simple(), clt.nuxy_simple(), clt.nuyx_simple(),
                clt.ex_fixed(), clt.ey_fixed(), clt.g_fixed(), f64::NAN, f64::NAN,
                clt.ex_bend_simple(), clt.ey_bend_simple(), clt.g_bend_simple(), clt.nuxy_bend_simple(), clt.nuyx_bend_simple(),
                clt.ex_bend_fixed(), clt.ey_bend_fixed(), clt.g_bend_fixed(), f64::NAN, f64::NAN,
            ],
        );
        self.add(
            "normalized_flexural_moduli", "D*", "Normierte Biegemoduln D/(t³/12)", "Normalized flexural moduli D/(t³/12)", "MPa",
            vec![row(&THREE), column(&THREE)], flat(&clt.normalized_off_axis_flexural_moduli()),
        );
    }

    fn stiffness(&mut self, clt: &CltLaminate) {
        self.add(
            "abd", "ABD", "Steifigkeitsmatrix (A in N/mm, B in N, D in Nmm)", "Stiffness matrix (A in N/mm, B in N, D in N mm)", "",
            vec![row(&FORCES), column(&DEFORMATIONS)], flat(clt.abd_matrix()),
        );
        self.add(
            "abd_inverse", "ABD⁻¹", "Nachgiebigkeitsmatrix (Inverse der ABD-Matrix)", "Compliance matrix (inverse of ABD)", "",
            vec![row(&DEFORMATIONS), column(&FORCES)], flat(clt.abd_inv_matrix()),
        );
    }

    /// Loads and mid-plane strains after solving.
    fn state(&mut self, loads: &Loads, strains: &Strains) {
        self.scalar("delta_t", "ΔT", "Temperaturänderung", "Temperature change", "K", loads.delta_t);
        self.scalar("delta_c", "Δc", "Feuchteänderung", "Moisture change", "%", loads.delta_h);
        self.add(
            "hygrothermal_loads", "n_T", "Schnittgrößen aus Temperatur und Feuchte", "Loads from temperature and moisture", "",
            vec![component(&FORCES)],
            vec![loads.nt_x, loads.nt_y, loads.nt_xy, loads.mt_x, loads.mt_y, loads.mt_xy],
        );
        self.add("loads", "n", "Mechanische Schnittgrößen", "Mechanical loads", "", vec![component(&FORCES)], loads.force_moment_vector().to_vec());
        self.add(
            "strains", "ε⁰, κ", "Verzerrungen und Krümmungen der Bezugsebene", "Strains and curvatures of the reference plane", "",
            vec![component(&DEFORMATIONS)], strains.epsilon_kappa_vector().to_vec(),
        );
    }

    fn plies(&mut self, results: &[LayerResult]) {
        let n = results.len();
        let states = |f: &dyn Fn(&crate::model::StressStrainState) -> [f64; 3], global: bool| -> Vec<f64> {
            results
                .iter()
                .flat_map(|r| {
                    let pair = if global { [&r.sss_lower_global, &r.sss_upper_global] } else { [&r.sss_lower, &r.sss_upper] };
                    pair.map(f).concat()
                })
                .collect()
        };
        let axes = |labels: &[&str]| vec![plies(n), side(), component(labels)];
        self.add("strain_global", "ε", "Verzerrungen, global", "Strains, global", "", axes(&STRAIN), states(&|s| s.strain, true));
        self.add("strain_local", "ε", "Verzerrungen, lokal", "Strains, local", "", axes(&LOCAL_STRAIN), states(&|s| s.strain, false));
        self.add("stress_local", "σ", "Spannungen, lokal", "Stresses, local", "MPa", axes(&LOCAL_STRESS), states(&|s| s.stress, false));
        self.add("stress_global", "σ", "Spannungen, global", "Stresses, global", "MPa", axes(&STRESS), states(&|s| s.stress, true));

        // One column per criterion; plies may have different ones.
        let mut ids: Vec<&str> = Vec::new();
        for by in results.iter().flat_map(|r| &r.by_criterion) {
            if !ids.contains(&by.id.as_str()) {
                ids.push(&by.id);
            }
        }
        if ids.len() > 1 {
            let values = results
                .iter()
                .flat_map(|r| {
                    let of = |id: &str| r.by_criterion.iter().find(|by| by.id == id);
                    let lower = ids.iter().map(move |id| of(id).map_or(f64::NAN, |by| by.rr_lower.minimal_reserve_factor));
                    let upper = ids.iter().map(move |id| of(id).map_or(f64::NAN, |by| by.rr_upper.minimal_reserve_factor));
                    lower.chain(upper).collect::<Vec<f64>>()
                })
                .collect();
            self.add(
                "reserve_factor_by_criterion", "RF", "Reservefaktor je Kriterium (NaN: nicht geprüft)",
                "Reserve factor by criterion (NaN: not checked)", "",
                vec![plies(n), side(), Axis::new("Kriterium", "Criterion", ids.iter().copied())], values,
            );
        }
        let surfaces = |f: &dyn Fn(&ReserveFactor) -> f64| -> Vec<f64> {
            results.iter().flat_map(|r| [f(&r.rr_lower), f(&r.rr_upper)]).collect()
        };
        self.add("reserve_factor", "RF", "Reservefaktor", "Reserve factor", "", vec![plies(n), side()], surfaces(&|rf| rf.minimal_reserve_factor));
        self.add("failure_type", "", FAILURE_KINDS.0, FAILURE_KINDS.1, "", vec![plies(n), side()], surfaces(&|rf| type_code(rf.failure_type)));
    }

    /// The same in the middle of the plies, where that was calculated.
    fn middles(&mut self, results: &[LayerResult]) {
        let middles: Vec<_> = results.iter().filter_map(|r| r.middle.as_ref()).collect();
        let axes = |labels: &[&str]| vec![plies(middles.len()), component(labels)];
        self.add("strain_local_middle", "ε", "Verzerrungen in der Schichtmitte, lokal", "Strains in the middle of the ply, local", "", axes(&LOCAL_STRAIN), middles.iter().flat_map(|m| m.sss.strain).collect());
        self.add("stress_local_middle", "σ", "Spannungen in der Schichtmitte, lokal", "Stresses in the middle of the ply, local", "MPa", axes(&LOCAL_STRESS), middles.iter().flat_map(|m| m.sss.stress).collect());
        self.add("reserve_factor_middle", "RF", "Reservefaktor in der Schichtmitte", "Reserve factor in the middle of the ply", "", vec![plies(middles.len())], middles.iter().map(|m| m.rr.minimal_reserve_factor).collect());
        self.add("failure_type_middle", "", FAILURE_KINDS.0, FAILURE_KINDS.1, "", vec![plies(middles.len())], middles.iter().map(|m| type_code(m.rr.failure_type)).collect());
    }
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The laminate analysis with its ply results.
#[allow(clippy::too_many_arguments)]
pub fn clt(
    laminate: &Laminate,
    materials: &Materials,
    criteria: &CriterionRegistry,
    loads: &Loads,
    strains: &Strains,
    use_strain: &[bool; 6],
    keep_hygrothermal_constant: bool,
    transverse: &TransverseForces,
) -> Result<Vec<Quantity>, String> {
    let clt = CltLaminate::new(laminate, materials).map_err(text)?;
    let mut raw = Raw::new("clt");
    raw.laminate(&clt, materials);
    raw.add("expansion_thermal", "αT", "Wärmeausdehnung des Laminats", "Thermal expansion of the laminate", "1/K", vec![component(&["αx", "αy", "αxy"])], alpha_global(&clt).to_vec());
    raw.add("expansion_moisture", "β", "Quelldehnung des Laminats", "Moisture expansion of the laminate", "1/%", vec![component(&["βx", "βy", "βxy"])], beta_global(&clt).to_vec());
    raw.add(
        "use_strain", "", "Vorgegeben ist (1 die Verzerrung, 0 die Schnittgröße)", "Prescribed is (1 the strain, 0 the load)", "",
        vec![component(&DEFORMATIONS)], use_strain.iter().map(|u| f64::from(u8::from(*u))).collect(),
    );

    let (mut loads, mut strains) = (*loads, *strains);
    determine_values(&clt, &mut loads, &mut strains, use_strain);
    raw.state(&loads, &strains);

    if keep_hygrothermal_constant {
        if let Some(parts) = StrainParts::of(&clt, &loads, &strains, use_strain) {
            let (constant, variable) = parts.mid_plane();
            raw.add(
                "strain_parts", "", "Verzerrungen, zerlegt in den konstanten Anteil aus Temperatur und Feuchte und den, auf den sich der Reservefaktor bezieht",
                "Strains, split into the constant part from temperature and moisture and the one the reserve factor refers to", "",
                vec![Axis::new("Anteil", "Part", ["ΔT, Δc", "n, ε"]), component(&DEFORMATIONS)], [constant, variable].concat(),
            );
        }
    }
    let results = get_layer_results_with_middle(&clt, &loads, &strains, use_strain, keep_hygrothermal_constant, materials, criteria)
        .map_err(text)?;
    raw.plies(&results);
    raw.middles(&results);
    let mut quantities = raw.quantities;
    if !transverse.is_zero() {
        // Without a result the answer says why.
        if let Ok(shear) = interlaminar::calculate(&clt, materials, transverse) {
            quantities.extend(crate::detail::raw::interlaminar(transverse, &shear));
        }
    }
    Ok(quantities)
}

/// Last ply failure, step by step: which ply failed how, the stiffness it left
/// and the strains and reserve factors of every ply before it failed.
pub fn last_ply_failure(
    laminate: &Laminate,
    materials: &Materials,
    criteria: &CriterionRegistry,
    input: &LastPlyFailureInput,
) -> Result<Vec<Quantity>, String> {
    let mut stiffnesses: Vec<f64> = Vec::new();
    let mut strains: Vec<f64> = Vec::new();
    let result = calculate_last_ply_failure_observed(laminate, materials, criteria, input, |clt, state| {
        stiffnesses.extend(clt.abd_matrix().iter().flatten());
        strains.extend(state.epsilon_kappa_vector());
    })
    .map_err(text)?;

    let clt = CltLaminate::new(laminate, materials).map_err(text)?;
    let mut raw = Raw::new("last_ply_failure");
    raw.laminate(&clt, materials);
    raw.add(
        "loads", "n", "Schnittgrößen", "Loads", "", vec![component(&FORCES)], input.loads.force_moment_vector().to_vec(),
    );
    raw.scalar("delta_t", "ΔT", "Temperaturänderung", "Temperature change", "K", input.loads.delta_t);
    raw.scalar("delta_c", "Δc", "Feuchteänderung", "Moisture change", "%", input.loads.delta_h);
    raw.scalar("degradation_factor", "η", "Abminderungsfaktor", "Degradation factor", "", input.degradation_factor);
    raw.scalar("j_a", "jA", "Faktor auf Zwischenfaserbruch", "Factor on matrix failure", "", input.j_a);
    raw.scalar("epsilon_crit", "ε_crit", "Dehnungsgrenze", "Strain limit", "", input.epsilon_crit);

    let steps = result.iterations.len();
    let n = clt.layers().len();
    let step = || Axis::numbered("Schritt", "Step", steps);
    let per_step = |f: &dyn Fn(&crate::clt::LastPlyFailureIteration) -> Vec<f64>| -> Vec<f64> {
        result.iterations.iter().flat_map(f).collect()
    };
    let bits = |flags: &[bool]| flags.iter().map(|b| f64::from(u8::from(*b))).collect::<Vec<f64>>();
    // The first matrix is the intact laminate's; what a step does to the
    // stiffness is the difference to the next.
    raw.add(
        "abd_by_step", "ABD", "Steifigkeitsmatrix zu Beginn des Schritts", "Stiffness matrix at the start of the step", "",
        vec![step(), row(&FORCES), column(&DEFORMATIONS)], stiffnesses[..36 * steps].to_vec(),
    );
    raw.add(
        "strains_by_step", "ε⁰, κ", "Verzerrungen und Krümmungen der Bezugsebene je Schritt", "Strains and curvatures of the reference plane by step", "",
        vec![step(), component(&DEFORMATIONS)], strains[..6 * steps].to_vec(),
    );
    let surfaces = |f: &'static dyn Fn(&ReserveFactor) -> f64| {
        per_step(&|s| s.layer_results.iter().flat_map(|r| [f(&r.rr_lower), f(&r.rr_upper)]).collect())
    };
    raw.add(
        "reserve_factor_by_step", "RF", "Reservefaktoren aller Lagen je Schritt", "Reserve factors of all plies by step", "",
        vec![step(), plies(n), side()], surfaces(&|rf| rf.minimal_reserve_factor),
    );
    raw.add(
        "failure_type_by_step", "", FAILURE_KINDS.0, FAILURE_KINDS.1, "",
        vec![step(), plies(n), side()], surfaces(&|rf| type_code(rf.failure_type)),
    );
    raw.add(
        "steps", "", "Verlauf: versagende Lage, Reservefaktor mit jA, Versagensart wie oben",
        "Course: failing ply, reserve factor with jA, kind of failure as above", "",
        vec![step(), component(&["Lage/Ply", "RF", "Art/Kind"])],
        per_step(&|s| vec![s.layer_number as f64, s.reserve_factor, type_code(s.failure_type)]),
    );
    raw.add("matrix_failed", "", "Zwischenfaserbruch nach dem Schritt", "Matrix failed after the step", "", vec![step(), plies(n)], per_step(&|s| bits(&s.matrix_failed)));
    raw.add("fibre_failed", "", "Faserbruch nach dem Schritt", "Fibres failed after the step", "", vec![step(), plies(n)], per_step(&|s| bits(&s.fibre_failed)));

    let factor = |event: Option<crate::clt::LastPlyFailureEvent>| event.map_or(f64::NAN, |e| e.reserve_factor);
    let step_number = |event: Option<crate::clt::LastPlyFailureEvent>| event.map_or(f64::NAN, |e| (e.iteration + 1) as f64);
    let events = [result.first_matrix_failure, result.first_fibre_failure, result.first_epsilon, result.exceedance_factor];
    raw.add(
        "results", "RF", "Ergebnis: erster Zwischenfaserbruch, erster Faserbruch, Dehnungsgrenze, größter Lastfaktor (NaN: kommt nicht vor)",
        "Result: first matrix failure, first fibre failure, strain limit, largest load factor (NaN: does not occur)", "",
        vec![Axis::new("Ereignis", "Event", ["IFF", "FF", "ε_crit", "EF_LPF"]), component(&["RF", "Schritt/Step"])],
        events.into_iter().flat_map(|e| [factor(e), step_number(e)]).collect(),
    );
    Ok(raw.quantities)
}

/// The pressure vessel's wall.
pub fn pressure_vessel(
    laminate: &Laminate,
    materials: &Materials,
    criteria: &CriterionRegistry,
    input: &PressureVesselInput,
) -> Result<Vec<Quantity>, String> {
    let clt = CltLaminate::new(laminate, materials).map_err(text)?;
    let result = calculate_pressure_vessel(&clt, materials, criteria, input).map_err(text)?;
    let mut raw = Raw::new("pressure_vessel");
    raw.laminate(&clt, materials);
    raw.scalar("pressure", "p", "Innendruck", "Internal pressure", "MPa", input.pressure);
    raw.scalar("radius", "r", "Eingegebener Radius", "Radius as entered", "mm", input.radius);
    raw.scalar("mean_radius", "r_m", "Mittlerer Radius", "Mean radius", "mm", result.mean_radius);
    raw.state(&result.loads, &result.strains);
    let radii = clt.layers().iter().flat_map(|l| [l.zm - l.thickness / 2.0, l.zm + l.thickness / 2.0].map(|z| result.mean_radius + z)).collect();
    raw.add("ply_radius", "r", "Radius an der Stelle; die Umfangsdehnung ist εy·r_m/r", "Radius at the position; the hoop strain is εy·r_m/r", "mm", vec![plies(clt.layers().len()), side()], radii);
    raw.plies(&result.layer_results);
    Ok(raw.quantities)
}

/// The A, B and D matrices in coordinate systems turned in steps of
/// `delta_angle_deg`.
pub fn angle_sweep(laminate: &Laminate, materials: &Materials, delta_angle_deg: f64) -> Result<Vec<Quantity>, String> {
    if !(0.1..=360.0).contains(&delta_angle_deg) {
        return Err(format!("the angle step must be within 0.1..=360 degrees, not {delta_angle_deg}"));
    }
    let clt = CltLaminate::new(laminate, materials).map_err(text)?;
    let mut raw = Raw::new("angle_sweep");
    raw.laminate(&clt, materials);
    for (id, symbol, unit, matrix) in [
        ("a", "A", "N/mm", clt.a_matrix()),
        ("b", "B", "N", clt.b_matrix()),
        ("d", "D", "Nmm", clt.d_matrix()),
    ] {
        let sweep = mathtools::get_matrix_components_over_angle(matrix, delta_angle_deg);
        let angles = &sweep[mathtools::ANGLE_ROW];
        let rows = [mathtools::M11_ROW, mathtools::M12_ROW, mathtools::M22_ROW, mathtools::M66_ROW];
        raw.add(
            id, symbol, &format!("{symbol}-Matrix über dem Winkel"), &format!("{symbol} matrix over the angle"), unit,
            vec![Axis::new("Winkel [°]", "Angle [°]", number_labels(angles)), component(&["11", "12", "22", "66"])],
            (0..angles.len()).flat_map(|i| rows.map(|r| sweep[r][i])).collect(),
        );
    }
    Ok(raw.quantities)
}

/// A criterion's failure body. Directions without a point are NaN.
pub fn material_failure_body(material: &Material, criterion: &dyn Criterion, quality: f64) -> Result<Vec<Quantity>, String> {
    let body = failure_envelope(criterion, material, quality).map_err(text)?;
    let mut raw = Raw::new("failure_body");
    raw.add(
        "strengths", "R", "Festigkeiten", "Strengths", "MPa", vec![component(&["R∥t", "R∥c", "R⊥t", "R⊥c", "R∥⊥"])],
        Strength::ALL.iter().map(|s| s.of(material)).collect(),
    );
    let keys = criterion.parameters();
    if !keys.is_empty() {
        let values = criterion.resolve(material).map_err(text)?;
        raw.add(
            "parameters", "", "Parameter des Kriteriums", "Parameters of the criterion", "",
            vec![Axis::new("Parameter", "Parameter", keys.iter().copied())], values[..keys.len()].to_vec(),
        );
    }
    raw.add(
        "points", "σ", "Spannungen mit Reservefaktor 1 (NaN: kein Versagen)", "Stresses with a reserve factor of 1 (NaN: no failure)", "MPa",
        vec![
            Axis::numbered("Polarwinkel", "Polar angle", body.polar_samples),
            Axis::numbered("Umfangswinkel", "Azimuth", body.azimuth_samples),
            component(&LOCAL_STRESS),
        ],
        body.points.iter().flatten().flat_map(|p| p.unwrap_or([f64::NAN; 3])).collect(),
    );
    Ok(raw.quantities)
}

/// The laminate's failure body in the space of the membrane loads. Directions
/// without a point are NaN.
pub fn laminate_failure_body(
    laminate: &Laminate,
    materials: &Materials,
    criteria: &CriterionRegistry,
    input: &LaminateEnvelopeInput,
) -> Result<Vec<Quantity>, String> {
    let clt = CltLaminate::new(laminate, materials).map_err(text)?;
    let body = laminate_envelope(laminate, materials, criteria, input).map_err(text)?;
    let mut raw = Raw::new("laminate_failure_body");
    raw.laminate(&clt, materials);
    let (rows, columns) = (body.points.len(), body.points[0].len());
    let angles = |start: f64, range: f64, count: usize| {
        (0..count).map(move |i| (start + range * i as f64 / (count - 1) as f64).to_string())
    };
    let grid = || {
        vec![
            Axis::new("α [°], nx ~ sin α", "α [°], nx ~ sin α", angles(-90.0, 180.0, rows)),
            Axis::new("β [°], ny ~ sin β, nxy ~ cos β", "β [°], ny ~ sin β, nxy ~ cos β", angles(0.0, 360.0, columns)),
        ]
    };
    let mut axes = grid();
    axes.push(component(&["nx", "ny", "nxy"]));
    raw.add(
        "points", "n", "Schnittgrößen, bei denen das Laminat versagt (NaN: kein Versagen)", "Loads at which the laminate fails (NaN: no failure)", "N/mm",
        axes, body.points.iter().flatten().flat_map(|p| p.load.unwrap_or([f64::NAN; 3])).collect(),
    );
    raw.add(
        "governing_ply", "", "Maßgebende Lage", "Governing ply", "", grid(),
        body.points.iter().flatten().map(|p| p.layer.map_or(f64::NAN, |l| (l + 1) as f64)).collect(),
    );
    raw.add(
        "axis_intersections", "n", "Schnittpunkte mit den Achsen (NaN: offen)", "Intersections with the axes (NaN: open)", "N/mm",
        vec![component(&["nx+", "nx−", "ny+", "ny−", "nxy+", "nxy−"])],
        body.axis_intersections.iter().map(|v| v.unwrap_or(f64::NAN)).collect(),
    );
    Ok(raw.quantities)
}

/// A carpet plot: one row per curve, NaN where the mix would need more than
/// all plies.
pub fn carpet(material: &Material, value: CarpetValue) -> Vec<Quantity> {
    let plot = carpet_plot(material, value);
    let mut raw = Raw::new("carpet");
    raw.add(
        "ply_constants", "", "Kennwerte des Materials", "Properties of the material", "",
        vec![component(&["E∥ [MPa]", "E⊥ [MPa]", "ν∥⊥ [-]", "G∥⊥ [MPa]"])],
        vec![material.e_par, material.e_nor, material.nue12, material.g],
    );
    let curves = || {
        let label = |c: &crate::carpet::CarpetCurve| {
            if c.without_90 { "90°: 0 %".to_string() } else { format!("0°: {:.0} %", 100.0 * c.fraction_0) }
        };
        Axis::new("Kurve", "Curve", plot.curves.iter().map(label))
    };
    let points = plot.curves[0].values.len();
    let point = || Axis::numbered("Punkt", "Point", points);
    raw.add(
        "fraction_45", "", "Anteil der ±45°-Lagen", "Share of ±45° plies", "", vec![curves(), point()],
        plot.curves.iter().flat_map(|c| c.fraction_45.iter().copied()).collect(),
    );
    let (symbol, de, en, unit) = match value {
        CarpetValue::Ex => ("Ex", "Elastizitätsmodul", "Young's modulus", "MPa"),
        CarpetValue::NuXy => ("νxy", "Querkontraktionszahl", "Poisson's ratio", ""),
        CarpetValue::GXy => ("Gxy", "Schubmodul", "Shear modulus", "MPa"),
    };
    raw.add("value", symbol, de, en, unit, vec![curves(), point()], plot.curves.iter().flat_map(|c| c.values.iter().copied()).collect());
    raw.quantities
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::{default_additional_values, default_criterion_registry, LaminateFailureKind, PUCK_ID, TSAI_WU_ID};
    use crate::model::Layer;
    use std::collections::HashSet;

    fn example() -> (Laminate, Materials) {
        let mut m = Material::new("m", "UD", 141000.0, 9340.0, 0.35, 4500.0, 1.7e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 60.0;
        m.set_r_nor_com(200.0);
        m.set_r_shear(90.0);
        m.alpha_t_nor = 3.0e-5;
        m.additional_values = default_additional_values();
        let mut laminate = Laminate::new("l", "l");
        for (i, angle) in [0.0, 45.0, 90.0].iter().enumerate() {
            let mut layer = Layer::new(format!("l{i}"), "", "m", *angle, 0.125);
            layer.criterion_id = Some(PUCK_ID.to_string());
            if i == 1 {
                layer.extra_criteria = vec![TSAI_WU_ID.to_string()];
            }
            laminate.layers.push(layer);
        }
        laminate.symmetric = true;
        (laminate, HashMap::from([("m".to_string(), m)]))
    }

    fn values<'a>(raw: &'a [Quantity], id: &str) -> Vec<&'a crate::raw::Number> {
        raw.iter().find(|q| q.id == id).unwrap_or_else(|| panic!("no {id}")).values.iter().collect()
    }

    /// Every method answers, with ids of its own and complete texts.
    #[test]
    fn every_method_has_raw_data() {
        let (laminate, materials) = example();
        let registry = default_criterion_registry();
        let loads = Loads { n_x: 300.0, delta_t: -80.0, ..Default::default() };
        let body = LaminateEnvelopeInput { kind: LaminateFailureKind::Final, alpha_steps: 4, beta_steps: 4 };
        let all = [
            clt(&laminate, &materials, &registry, &loads, &Strains::default(), &[false; 6], true, &TransverseForces { q_x: 10.0, q_y: 0.0 }).unwrap(),
            last_ply_failure(&laminate, &materials, &registry, &LastPlyFailureInput { loads, ..Default::default() }).unwrap(),
            pressure_vessel(&laminate, &materials, &registry, &PressureVesselInput { pressure: 1.0, radius: 100.0, radius_type: crate::clt::RadiusType::Mean, ..Default::default() }).unwrap(),
            angle_sweep(&laminate, &materials, 15.0).unwrap(),
            material_failure_body(&materials["m"], registry[PUCK_ID].as_ref(), 0.4).unwrap(),
            laminate_failure_body(&laminate, &materials, &registry, &body).unwrap(),
            carpet(&materials["m"], CarpetValue::Ex),
        ];
        for raw in &all {
            let ids: HashSet<&str> = raw.iter().map(|q| q.id.as_str()).collect();
            assert_eq!(ids.len(), raw.len(), "an id occurs twice");
            for q in raw {
                assert!(!q.name.de.is_empty() && !q.name.en.is_empty(), "{}", q.id);
                assert_eq!(q.values.len(), q.axes.iter().map(|a| a.labels.len()).product::<usize>());
            }
        }
        assert!(angle_sweep(&laminate, &materials, 0.0).is_err());
    }

    /// The point of raw data: the result can be recalculated from it.
    #[test]
    fn stresses_follow_from_the_raw_matrices() {
        let (laminate, materials) = example();
        let loads = Loads { n_x: 300.0, m_y: 4.0, ..Default::default() };
        let raw = clt(&laminate, &materials, &default_criterion_registry(), &loads, &Strains::default(), &[false; 6], false, &TransverseForces::default()).unwrap();
        let get = |id: &str, i: usize| values(&raw, id)[i].0;
        for ply in 0..6 {
            for i in 0..3 {
                let z = get("clt.ply_z", ply) + 0.125 / 2.0;
                let stress: f64 = (0..3)
                    .map(|j| {
                        let strain = get("clt.strains", j) + z * get("clt.strains", j + 3);
                        get("clt.q_global", 9 * ply + 3 * i + j) * strain
                    })
                    .sum();
                let reported = get("clt.stress_global", 6 * ply + 3 + i);
                assert!((stress - reported).abs() < 1e-9, "ply {ply}: {stress} {reported}");
            }
        }
    }

    /// The stiffness falls from step to step.
    #[test]
    fn the_steps_of_last_ply_failure_show_the_degradation() {
        let (laminate, materials) = example();
        let input = LastPlyFailureInput { loads: Loads { n_x: 300.0, ..Default::default() }, ..Default::default() };
        let raw = last_ply_failure(&laminate, &materials, &default_criterion_registry(), &input).unwrap();
        let a11: Vec<f64> = values(&raw, "last_ply_failure.abd_by_step").iter().step_by(36).map(|v| v.0).collect();
        assert!(a11.len() > 2);
        assert!(a11.windows(2).all(|w| w[1] < w[0]), "{a11:?}");
        assert_eq!(a11[0], values(&raw, "last_ply_failure.abd")[0].0);
    }
}
