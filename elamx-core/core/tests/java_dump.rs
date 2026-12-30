//! What eLamX's batch mode does not print, compared with `golden/java/dump.txt`:
//! every criterion by itself, the load factor beside a constant part, last ply
//! failure and ply results with constant temperature and moisture, and the
//! laminate failure body. `golden/README.md` says how the file is made.
//!
//! `ELAMX_JAVA_DUMP=<file>` compares another run of the same program instead,
//! with more states or another seed.

use elamx_core::clt::{
    calculate_last_ply_failure, determine_values, get_layer_results_keeping_hygrothermal, CltLaminate,
    LastPlyFailureInput, Loads, Strains,
};
use elamx_core::failure::{
    default_criterion_registry, laminate_envelope, AnsysLarc03, Criterion, CriterionRegistry, FailureType,
    LaminateEnvelopeError, LaminateEnvelopeInput, LaminateFailureKind, LayerContext, ReserveFactor,
    ReserveFactorNote,
};
use elamx_core::model::{Laminate, Layer, Material, StressStrainState};
use elamx_core::project::naming;
use std::collections::{BTreeMap, HashMap};

const LARC03: &str = "de.elamx.laminate.addFailureCriteriaAnsys.AnsysLaRC03";
/// Relative difference allowed. Both sides do the same arithmetic; what is
/// left is the order of a few operations and the last bit of `sin` and `atan`.
const TOLERANCE: f64 = 1.0e-10;

fn number(text: &str) -> f64 {
    match text {
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => text.parse().unwrap_or_else(|_| panic!("not a number: {text}")),
    }
}

fn numbers<const N: usize>(fields: &[&str]) -> [f64; N] {
    std::array::from_fn(|i| number(fields[i]))
}

fn type_code(failure_type: FailureType) -> i32 {
    match failure_type {
        FailureType::Undamaged => 0,
        FailureType::FiberFailure => 1,
        FailureType::MatrixFailure => 2,
        FailureType::GeneralMaterialFailure => 4,
    }
}

#[derive(Default)]
struct Comparison {
    checks: BTreeMap<String, usize>,
    failures: BTreeMap<String, Vec<String>>,
    largest: f64,
    /// Governing plies compared, and how many of them are not the same.
    plies: (usize, usize),
}

impl Comparison {
    fn check(&mut self, group: &str, holds: bool, message: impl FnOnce() -> String) {
        *self.checks.entry(group.to_string()).or_default() += 1;
        if !holds {
            self.failures.entry(group.to_string()).or_default().push(message());
        }
    }

    fn close(&mut self, group: &str, what: &str, actual: f64, expected: f64, scale: f64) {
        let same = actual == expected || (actual.is_nan() && expected.is_nan());
        let difference = if same { 0.0 } else { (actual - expected).abs() / scale.max(expected.abs()) };
        if difference <= TOLERANCE {
            self.largest = self.largest.max(difference);
        }
        self.check(group, difference <= TOLERANCE, || format!("{what}: Java {expected} Rust {actual}"));
    }

    /// Which ply governs. Plies often share a reserve factor up to rounding -
    /// mirrored ones do, and so do +45 and -45 degrees in shear - and rounding
    /// then decides which one comes first. So this one is counted.
    fn ply(&mut self, actual: usize, expected: usize) {
        self.plies.0 += 1;
        self.plies.1 += usize::from(actual != expected);
    }

    fn reserve_factor(&mut self, group: &str, what: &str, actual: &ReserveFactor, expected: &[&str]) {
        self.close(group, what, actual.minimal_reserve_factor, number(expected[0]), 0.0);
        if actual.minimal_reserve_factor.is_finite() {
            let (code, name) = (type_code(actual.failure_type).to_string(), actual.failure_name.as_str());
            // eLamX puts the remark into the name, which is then no longer one
            // of its texts.
            let remark = actual.note == Some(ReserveFactorNote::NotIsotropic) && expected[2] == "-";
            let same = code == expected[1] && (remark || expected[2].split('|').any(|n| n == name));
            self.check(group, same, || format!("{what}: Java {} {} Rust {code} {name}", expected[1], expected[2]));
        }
    }
}

struct Dump {
    materials: HashMap<String, Material>,
    states: HashMap<String, Vec<(LayerContext, StressStrainState, StressStrainState)>>,
    laminate: Laminate,
    registry: CriterionRegistry,
    result: Comparison,
}

impl Dump {
    fn material(&mut self, f: &[&str]) {
        let v: [f64; 13] = numbers(&f[1..]);
        let mut m = Material::new(f[0], f[0], v[0], v[1], v[2], v[3], 1.6e-9);
        [m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear] = numbers(&f[5..]);
        [m.alpha_t_par, m.alpha_t_nor, m.beta_par, m.beta_nor] = numbers(&f[10..]);
        for pair in &f[14..] {
            let (key, value) = pair.split_once('=').unwrap();
            let key = naming::additional_value_from_java(key).unwrap_or_else(|| panic!("unknown value {key}"));
            m.additional_values.insert(key.to_string(), number(value));
        }
        self.materials.insert(m.id.clone(), m);
    }

    fn state(&mut self, f: &[&str]) {
        let thickness = number(f[2]);
        let context = LayerContext {
            angle_deg: number(f[1]),
            embedded: thickness > 0.0,
            embedded_thickness: thickness,
        };
        let at = |i: usize| StressStrainState { stress: numbers(&f[i..]), strain: numbers(&f[i + 3..]) };
        self.states.entry(f[0].to_string()).or_default().push((context, at(3), at(9)));
    }

    fn criterion(&mut self, f: &[&str]) {
        let larc03: Box<dyn Criterion> = Box::new(AnsysLarc03);
        let criterion = match f[0] {
            LARC03 => &larc03,
            java => &self.registry[naming::criterion_from_java(java).unwrap()],
        };
        let material = &self.materials[f[1]];
        let (context, state, constant) = &self.states[f[1]][f[2].parse::<usize>().unwrap()];
        let short = f[0].rsplit('.').next().unwrap();
        let what = format!("material {} state {} {:?}", f[1], f[2], state.stress);

        let direct = criterion.reserve_factor(material, Some(context), state).unwrap();
        self.result.reserve_factor(short, &what, &direct, &f[3..]);
        let kept = criterion.load_factor(material, Some(context), constant, state).unwrap();
        self.result.reserve_factor(&format!("{short} beside a constant part"), &what, &kept, &f[6..]);
    }

    fn laminate(&mut self, f: &[&str]) {
        let mut laminate = Laminate::new(f[0], f[0]);
        laminate.symmetric = f[1] == "true";
        laminate.with_middle_layer = f[2] == "true";
        laminate.invert_z = f[3] == "true";
        laminate.offset = number(f[4]);
        for (i, ply) in f[5..].iter().enumerate() {
            let p: Vec<&str> = ply.split(',').collect();
            let mut layer = Layer::new(format!("l{i}"), "", p[2], number(p[0]), number(p[1]));
            // LaRC03 is not registered, in eLamX neither; the failure body
            // takes any registry.
            layer.criterion_id =
                Some(naming::criterion_from_java(p[3]).unwrap_or(LARC03).to_string());
            laminate.layers.push(layer);
        }
        self.laminate = laminate;
    }

    fn constant(&mut self, f: &[&str]) {
        let v: [f64; 6] = numbers(&f[1..]);
        let loads = Loads {
            n_x: v[0],
            n_y: v[1],
            n_xy: v[2],
            m_x: v[3],
            delta_t: v[4],
            delta_h: v[5],
            ..Default::default()
        };
        let what = format!("laminate {} load {:?}", f[0], &f[1..9]);
        let plies = f.iter().position(|x| *x == "plies").unwrap();
        if f[9] == "lpf" {
            let input = LastPlyFailureInput {
                loads,
                degradation_factor: 0.1,
                epsilon_crit: 0.004,
                j_a: 0.9,
                // The dump switches it with the bending moment.
                degrade_all_on_fibre_failure: loads.m_x == 0.0,
                keep_hygrothermal_constant: true,
            };
            let result =
                calculate_last_ply_failure(&self.laminate, &self.materials, &self.registry, &input).unwrap();
            let group = "last ply failure, constant temperature";
            for (event, expected) in [(result.first_epsilon, f[10]), (result.exceedance_factor, f[11])] {
                let actual = event.map(|e| e.reserve_factor.to_string());
                match (event, expected) {
                    (Some(event), text) if !["null", "NaN"].contains(&text) => {
                        self.result.close(group, &what, event.reserve_factor, number(text), 0.0)
                    }
                    // A step without a factor has none to offer here.
                    (event, text) => self.result.check(group, event.is_none(), || {
                        format!("{what}: Java {text} Rust {actual:?}")
                    }),
                }
            }
            let steps = &f[12..plies];
            self.result.check(group, steps.len() == result.iterations.len(), || {
                format!("{what}: Java {} steps, Rust {}", steps.len(), result.iterations.len())
            });
            for (step, expected) in result.iterations.iter().zip(steps) {
                let e: Vec<&str> = expected.split(',').collect();
                self.result.close(group, &what, step.reserve_factor, number(e[1]), 0.0);
                let code = type_code(step.failure_type).to_string();
                self.result.check(group, code == e[2], || format!("{what}: Java {expected} Rust {code}"));
                self.result.ply(step.layer_number, e[0].parse().unwrap());
            }
        }

        let clt = CltLaminate::new(&self.laminate, &self.materials).unwrap();
        let use_strain = [f[7] == "true", false, false, false, false, false];
        let mut loads = loads;
        let mut strains = Strains { epsilon_x: number(f[8]), ..Default::default() };
        determine_values(&clt, &mut loads, &mut strains, &use_strain);
        let results = get_layer_results_keeping_hygrothermal(
            &clt, &loads, &strains, &use_strain, &self.materials, &self.registry,
        )
        .unwrap();
        let group = "plies, constant temperature";
        for (ply, expected) in results.iter().zip(&f[plies + 1..]) {
            let e: Vec<&str> = expected.split(',').collect();
            for (rf, at) in [(&ply.rr_lower, 0), (&ply.rr_upper, 2)] {
                self.result.close(group, &what, rf.minimal_reserve_factor, number(e[at]), 0.0);
                let code = type_code(rf.failure_type).to_string();
                self.result.check(group, code == e[at + 1] || rf.minimal_reserve_factor == 0.0, || {
                    format!("{what}: Java {expected} Rust {code}")
                });
            }
        }
    }

    /// All rows of one failure body.
    fn body(&mut self, rows: &[Vec<&str>]) {
        let first = &rows[0];
        let kind = if first[1] == "0" { LaminateFailureKind::FirstPly } else { LaminateFailureKind::Final };
        if first[2] == "refused" {
            // LaRC03 has no result for a ply without shear stiffness.
            let input = LaminateEnvelopeInput { kind, alpha_steps: 8, beta_steps: 8 };
            let body = laminate_envelope(&self.laminate, &self.materials, &self.registry, &input);
            let named = matches!(body, Err(LaminateEnvelopeError::NoReserveFactor { .. }));
            self.result.check("laminate failure body", named, || format!("laminate {} {kind:?}: no refusal", first[0]));
            return;
        }
        let steps = rows.len() - 1;
        let input = LaminateEnvelopeInput { kind, alpha_steps: steps, beta_steps: steps };
        let body = laminate_envelope(&self.laminate, &self.materials, &self.registry, &input).unwrap();
        for (i, (row, expected)) in body.points.iter().zip(rows).enumerate() {
            for (j, (point, expected)) in row.iter().zip(&expected[3..]).enumerate() {
                let what = format!("laminate {} {kind:?} [{i}][{j}]", first[0]);
                let group = "laminate failure body";
                let (Some(load), Some(layer)) = (point.load, point.layer) else {
                    self.result.check(group, *expected == "open", || format!("{what}: Java {expected}"));
                    continue;
                };
                self.result.check(group, *expected != "open", || format!("{what}: Rust {load:?}, Java open"));
                if *expected == "open" {
                    continue;
                }
                let e: Vec<f64> = expected.split(',').map(number).collect();
                let length = e[..3].iter().map(|v| v * v).sum::<f64>().sqrt();
                for k in 0..3 {
                    self.result.close(group, &what, load[k], e[k], length);
                }
                self.result.ply(layer, e[3] as usize);
            }
        }
    }
}

#[test]
fn criteria_load_factors_and_failure_bodies_match_elamx() {
    let text = match std::env::var("ELAMX_JAVA_DUMP") {
        Ok(path) => std::fs::read_to_string(path).unwrap(),
        Err(_) => include_str!("golden/java/dump.txt").to_string(),
    };
    let mut registry = default_criterion_registry();
    registry.insert(LARC03.to_string(), Box::new(AnsysLarc03));
    let mut dump = Dump {
        materials: HashMap::new(),
        states: HashMap::new(),
        laminate: Laminate::new("", ""),
        registry,
        result: Comparison::default(),
    };

    let lines: Vec<Vec<&str>> = text.lines().map(|line| line.split(' ').collect()).collect();
    let mut i = 0;
    while i < lines.len() {
        let fields = &lines[i][1..];
        match lines[i][0] {
            "material" => dump.material(fields),
            "state" => dump.state(fields),
            "rf" => dump.criterion(fields),
            "laminate" => dump.laminate(fields),
            "constant" => dump.constant(fields),
            "body" => {
                let rows: Vec<Vec<&str>> = lines[i..]
                    .iter()
                    .take_while(|l| l[0] == "body" && l[1..3] == lines[i][1..3])
                    .map(|l| l[1..].to_vec())
                    .collect();
                dump.body(&rows);
                i += rows.len() - 1;
            }
            other => panic!("unknown line '{other}'"),
        }
        i += 1;
    }

    let result = dump.result;
    println!("largest accepted difference {:e}", result.largest);
    for (group, count) in &result.checks {
        println!("{group}: {count} comparisons, {} differ", result.failures.get(group).map_or(0, Vec::len));
    }
    let (plies, different) = result.plies;
    println!("governing ply: {plies} comparisons, {different} differ");
    assert!(plies > 1000 && different * 50 < plies, "{different} of {plies} governing plies differ");
    // 27 criteria twice, last ply failure, plies and failure bodies.
    assert_eq!(result.checks.len(), 57, "something was not compared");
    let shown: Vec<String> = result
        .failures
        .iter()
        .flat_map(|(group, list)| list.iter().take(4).map(move |f| format!("{group}: {f}")))
        .collect();
    assert!(shown.is_empty(), "differences from eLamX:\n{}", shown.join("\n"));
}
