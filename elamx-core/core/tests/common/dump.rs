//! Reads what the dump programs in `golden/java` print and compares it with the
//! raw data of `detail::requests`.
#![allow(dead_code)]

use elamx_core::detail::requests;
use elamx_core::raw::Quantity;
use serde_json::{json, Map, Value};

/// Allowed relative deviation from eLamX.
const TOLERANCE: f64 = 1e-9;

/// One case of a dump: its lines by their first word.
pub struct Case<'a>(pub Vec<(&'a str, &'a str)>);

impl<'a> Case<'a> {
    pub fn all(&self, key: &'a str) -> impl Iterator<Item = &'a str> + '_ {
        self.0.iter().filter(move |(k, _)| *k == key).map(|(_, text)| *text)
    }

    pub fn one(&self, key: &'a str) -> &'a str {
        self.all(key).next().unwrap_or_else(|| panic!("{key} fehlt: {:?}", self.0))
    }

    pub fn words(&self) -> Vec<&'a str> {
        self.one("case").split(' ').collect()
    }

    /// The input as the tags of the file, each without `prefix`.
    pub fn input(&self, prefix: &str) -> Map<String, Value> {
        let pairs = self.one("input").split_whitespace().map(|pair| {
            let (tag, value) = pair.split_once('=').unwrap();
            (tag.strip_prefix(prefix).unwrap_or(tag).to_string(), json!(value.parse::<f64>().unwrap()))
        });
        pairs.collect()
    }
}

pub fn cases(text: &str) -> Vec<Case<'_>> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        if key == "case" {
            cases.push(Case(Vec::new()));
        }
        cases.last_mut().unwrap().0.push((key, rest));
    }
    cases
}

pub fn golden(name: &str) -> String {
    let path = format!("{}/tests/golden/java/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// eLamX's sentences, by how they begin, and the code here.
const TEXTS: [(&str, &str); 51] = [
    ("At least 3 values", "too_few"),
    ("All values are equal. Without", "equal_values"),
    ("All values are equal. A-", "equal_values_modified"),
    ("The values are not normally", "not_normal"),
    ("The scatter is so large", "basis_not_positive"),
    ("One batch assumed", "one_batch"),
    ("φ above 90.7 %", "fibre_volume"),
    ("Calculated without voids", "no_voids"),
    ("The radius is too small", "tube_radius"),
    ("r/t < 10", "thick_tube"),
    ("Unsymmetric laminate: the coupling matrix B", "tube_unsymmetric"),
    ("Buckling not checked", "no_length"),
    ("The buckling load cannot", "no_buckling"),
    ("Unsymmetric laminate: The calculation", "membrane_forces"),
    ("Unsymmetric laminate: Layer 1", "first_ply_outside"),
    ("Calculated afterwards", "shear_scope"),
    ("The residual stresses exceed", "residual_stresses"),
    ("The inner radius must", "inner_radius"),
    ("Inner radius smaller", "tight_corner"),
    ("Pure moment without", "corner_scope"),
    ("The moment closes", "corner_closing"),
    ("Without a moment", "corner_unloaded"),
    ("The loads or strains are not", "loads"),
    ("Compression: use the strength", "compression_strength"),
    ("No load nxx", "no_load"),
    ("w/D < 3", "narrow_plate"),
    ("The edge distance is smaller than one third", "edge_by_width"),
    ("Compression: only bearing", "compression_checks"),
    ("Less than 40 %", "few_diagonal_plies"),
    ("Only this laminate and the bolt are checked, not the outer parts", "scope_double"),
    ("Only this laminate and the bolt are checked, not the second part. Check", "scope_plate"),
    ("Only this laminate and the bolt are checked, not the second part. To", "scope_single"),
    ("Unsymmetric laminate", "unsymmetric"),
    ("d/t is not", "diameter_by_thickness"),
    ("e/d < 3", "small_edge_distance"),
    ("w/d < 4", "small_pitch_width"),
    ("Compression is not calculated", "compression"),
    ("The single lap joint is only", "unsymmetric"),
    ("Elastic analysis", "elastic"),
    ("Part thicker", "thick_part"),
    ("The peel stress is not", "no_peel"),
    ("Profiles are only", "unsymmetric"),
    ("Buckling due to shear", "shear_buckling"),
    ("Flexural-torsional", "flexural_torsional"),
    ("The interaction of", "beam_column"),
    ("The strength reserve factor cannot", "missing_strength"),
    ("Warping", "warping"),
    ("b/t < 5", "thick_wall"),
    ("The measured strength must", "not_calibrated"),
    ("The first ply failure cannot", "no_failure"),
    ("There is no distance", "no_distance"),
];
const FIELDS: [(&str, &str); 8] = [
    ("allowable bolt shear stress", "allow_bolt_shear"),
    ("bearing strength", "allow_bearing"),
    ("shear-out strength", "allow_shearout"),
    ("tensile strength of the laminate", "allow_tension"),
    // The apostrophe gets lost in eLamX.
    ("Youngs modulus of the adhesive", "adhesive_e"),
    ("shear modulus of the adhesive", "adhesive_g"),
    ("allowable shear stress", "allow_shear"),
    ("allowable peel stress", "allow_peel"),
];

fn peak_note(factor: &str, angle: &str) -> Value {
    json!({"code": "off_axis_peak", "factor": factor, "angle": angle})
}

pub fn code(text: &str) -> Value {
    if let Some(list) = text.strip_prefix("Value missing: ") {
        let list = list.split('.').next().unwrap();
        let field = |name: &str| FIELDS.iter().find(|(text, _)| *text == name).unwrap_or_else(|| panic!("{name}")).1;
        return json!({"code": "missing", "fields": list.split(", ").map(field).collect::<Vec<_>>()});
    }
    if let Some(list) = text.strip_prefix("Missing property: ") {
        let (list, consequence) = list.split_once("). ").unwrap();
        let property = |entry: &str| {
            let (name, material) = entry.trim_end_matches(')').split_once(" (").unwrap();
            let name = name.to_lowercase();
            json!({"property": if name == "r33" { "r33t".into() } else { name }, "material": material})
        };
        let code = if consequence.starts_with("The shear stiffness") { "missing_stiffness" } else { "missing_interlaminar_strength" };
        return json!({"code": code, "properties": list.split(", ").map(property).collect::<Vec<_>>()});
    }
    if let Some(rest) = text.strip_prefix("The couplings 16 and 26 reduce the axial buckling load by ") {
        return json!({"code": "coupling", "percent": rest.split(' ').next().unwrap().parse::<f64>().unwrap()});
    }
    if let Some(rest) = text.strip_prefix("The stress at the edge of the hole is ") {
        let (factor, rest) = rest.split_once(" times as large at ").unwrap();
        return peak_note(factor, rest.split('°').next().unwrap());
    }
    let count = |word: usize| text.split(' ').nth(word).unwrap().parse::<usize>().unwrap();
    if text.starts_with("Only ") && text.contains(" values: ") {
        return if text.ends_with("orientation only.") {
            json!({"code": "very_few_values", "count": count(1)})
        } else {
            json!({"code": "few_values", "count": count(1), "recommended": 18})
        };
    }
    if text.starts_with("With fewer than ") {
        return json!({"code": "weak_test", "recommended": count(3)});
    }
    if text.starts_with("φ above 75 %") {
        return json!({"code": "high_fibre_volume", "limit": 0.75});
    }
    let (_, code) = TEXTS.iter().find(|(start, _)| text.starts_with(start)).unwrap_or_else(|| panic!("{text}"));
    json!({"code": code})
}

/// Compares the quantities one by one and returns the largest deviation.
fn compare(quantities: &[Quantity], case: &Case, what: &str) -> f64 {
    let ids: Vec<&str> = case.all("q").map(|line| line.split(' ').next().unwrap()).collect();
    let ours: Vec<&str> = quantities.iter().map(|q| q.id.as_str()).collect();
    assert_eq!(ours, ids, "{what}");
    let mut worst = 0.0f64;
    let mut ties = 0;
    for (line, q) in case.all("q").zip(quantities) {
        let expected: Vec<f64> = line.split(' ').skip(1).map(|w| w.parse().unwrap()).collect();
        let columns = if q.axes.len() == 2 { q.axes[1].labels.len() } else { 1 };
        let rows = q.values.len() / columns;
        // Of the curves every tenth point.
        let step = if rows > 40 { 10 } else { 1 };
        let values: Vec<f64> = q.values.chunks(columns).step_by(step).flatten().map(|v| v.0).collect();
        assert_eq!(values.len(), expected.len(), "{what} {}", q.id);
        for (i, (value, reference)) in values.iter().zip(&expected).enumerate() {
            if reference.is_nan() {
                assert!(value.is_nan(), "{what} {}: {value} statt NaN", q.id);
                continue;
            }
            let size = expected.iter().skip(i % columns).step_by(columns).filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
            // Reserve factors have no common size.
            // Two criteria with the same reserve factor up to rounding: either
            // may govern. The reserve factors themselves are compared below.
            if ["strength.criterion", "strength.level"].contains(&q.id.as_str()) {
                ties += usize::from(value != reference);
                continue;
            }
            // Of these one direction may be zero up to rounding.
            let group = ["ilss.f_matrix", "ilss.tau", "ilss.h"].into_iter().find(|group| q.id.starts_with(group));
            let size = group.map_or(size, |group| {
                let lines = case.all("q").filter(|line| line.starts_with(group));
                lines.flat_map(|line| line.split(' ').skip(1)).map(|w| w.parse::<f64>().unwrap().abs()).fold(0.0, f64::max)
            });
            let is_factor = q.id.contains(".rf") && i % columns == 0;
            // Loaded by rounding errors only.
            if is_factor && reference.min(*value) > 1e10 {
                continue;
            }
            // Beside the factors there may be the height in the laminate.
            let size = if is_factor { reference.abs() } else if q.id.ends_with(".rf") { size.max(1.0) } else { size };
            let off = (value - reference).abs() / size.max(1e-300);
            let off = if value == reference { 0.0 } else { off };
            assert!(off <= TOLERANCE, "{what} {} [{i}]: {value} statt {reference} ({off:e})", q.id);
            worst = worst.max(off);
        }
    }
    assert!(ties <= 1, "{what}: {ties} Mal ein anderes maßgebendes Kriterium");
    worst
}

/// Runs one case and compares everything.
fn check(method: &str, request: Value, case: &Case) -> f64 {
    let what = format!("{method} {:?}", &case.0[..case.0.len().min(4)]);
    match requests::raw(method, &request.to_string()).unwrap() {
        Err(error) => {
            // Numbers in an error are only in the texts of eLamX.
            assert_eq!(serde_json::to_value(&error).unwrap()["code"], code(case.one("error"))["code"], "{what}");
            0.0
        }
        Ok((_, result, quantities)) => {
            assert!(case.all("error").next().is_none(), "{what}: Fehler erwartet");
            let result: Value = serde_json::from_str(&result).unwrap();
            let mut notes = result["notes"].as_array().unwrap().clone();
            for note in notes.iter_mut().filter(|n| n["code"] == "off_axis_peak") {
                // As the text of eLamX rounds them.
                *note = peak_note(&format!("{:.2}", note["factor"].as_f64().unwrap()), &format!("{:.1}", note["angle"].as_f64().unwrap()));
            }
            assert_eq!(notes, case.all("note").map(code).collect::<Vec<_>>(), "{what}");
            compare(&quantities, case, &what)
        }
    }
}

pub fn run(file: &str, method: &str, request: impl Fn(&Case) -> Value) {
    let text = golden(file);
    let cases = cases(&text);
    assert_eq!(cases.len(), 240);
    let calculated = cases.iter().filter(|c| c.all("error").next().is_none()).count();
    assert!(calculated >= 200, "{calculated}");
    let worst = cases.iter().map(|case| check(method, request(case), case)).fold(0.0, f64::max);
    println!("{method}: {calculated} Fälle gerechnet, größte Abweichung {worst:e}");
}

