//! Raw data of the hole, the spring-in and the micromechanics: what
//! [`crate::raw`] describes, for the methods with few steps of their own.
//!
//! Everything is worked out from the inputs again, by the same functions the
//! ordinary answer comes from, so asking for it costs one more calculation and
//! not asking costs nothing.

use crate::clt::{alpha_global, CltLaminate};
use crate::cutout::potential::{Mapping, Potentials};
use crate::cutout::{self, CutoutError, CutoutGeometry, CutoutInput};
use crate::mathtools::Complex;
use crate::micromechanics::{Fibre, MatrixMaterial, MicroMechanics, Model};
use crate::raw::{Axis, Quantity, Text};
use crate::spring_in::{self, SpringInError, SpringInInput, SpringInModel};

const RESULTANTS: [&str; 6] = ["n_x", "n_y", "n_xy", "m_x", "m_y", "m_xy"];

fn parts_axis() -> Axis {
    Axis::new("Anteil", "Part", ["Re", "Im"])
}

fn flat<'a>(values: impl IntoIterator<Item = &'a Complex>) -> Vec<f64> {
    values.into_iter().flat_map(|c| [c.re, c.im]).collect()
}

/// The solution of one hole: the roots of the characteristic equation, the
/// mapping, the potentials, and what they give along the edge.
pub fn cutout(laminate: &CltLaminate, input: &CutoutInput) -> Result<Vec<Quantity>, CutoutError> {
    cutout::check_input(laminate, input)?;
    let mapping = Mapping::new(&input.geometry);
    let coefficients = &mapping.constants()[1..];
    let extent = match input.geometry {
        CutoutGeometry::Circular { .. } => Text::new("Durchmesser des Ausschnitts", "Diameter of the cutout"),
        CutoutGeometry::Elliptical { .. } => {
            Text::new("Achsen des Ausschnitts, ganze Länge in x und y", "Axes of the cutout, full length in x and y")
        }
        CutoutGeometry::Square { .. } | CutoutGeometry::Rectangular { .. } => {
            Text::new("Seiten des Ausschnitts, ganze Länge in x und y", "Sides of the cutout, full length in x and y")
        }
    };
    let mut out = vec![Quantity::new(
        "cutout.size",
        "a, b",
        extent,
        "mm",
        vec![Axis::new("Maß", "Extent", ["a", "b"])],
        vec![input.geometry.a(), input.geometry.b()],
    )];
    out.push(Quantity::new(
        "cutout.mapping",
        "m_k",
        Text::new(
            "Koeffizienten der konformen Abbildung (auf ihr erstes Glied bezogen)",
            "Coefficients of the conformal mapping (relative to its first term)",
        ),
        "",
        vec![Axis::numbered("Potenz k", "Power k", coefficients.len())],
        coefficients.to_vec(),
    ));

    let parts = if laminate.is_symmetric() {
        cutout::symmetric_parts(laminate, input, &mapping)?
    } else {
        // The two coefficients the potentials are built on and do not carry.
        let sets = cutout::unsymmetric::quantities(laminate.abd_matrix())?;
        for (i, set) in sets.iter().enumerate() {
            out.push(Quantity::new(
                &format!("cutout.{}.pq", part_id(false, i, sets.len())),
                "p, q",
                Text::new("Koeffizienten p und q je Wurzel", "Coefficients p and q of each root"),
                "",
                vec![
                    Axis::new("Koeffizient", "Coefficient", ["p", "q"]),
                    Axis::numbered("Wurzel", "Root", 4),
                    parts_axis(),
                ],
                flat(set.p.iter().chain(&set.q)),
            ));
        }
        cutout::unsymmetric_parts(laminate, input, &mapping)?
    };

    let angles = cutout::sample_angles(input.values);
    let edges: Vec<_> = angles.iter().map(|theta| mapping.at(*theta)).collect();
    let points = || Axis::new("θ in °", "θ in °", angles.iter().map(|t| t.to_string()));

    for (i, part) in parts.iter().enumerate() {
        let id = part_id(laminate.is_symmetric(), i, parts.len());
        potentials(&mut out, &format!("cutout.{id}"), &part.potentials, part.first);
        let count = part.potentials.s.len();
        let along: Vec<Complex> = edges
            .iter()
            .flat_map(|edge| (0..count).map(|j| part.potentials.derivative(j, edge)))
            .collect();
        out.push(Quantity::new(
            &format!("cutout.{id}.edge_potential"),
            "φ′_j",
            Text::new(
                "Ableitung der Potentiale am Lochrand",
                "Derivative of the potentials along the edge",
            ),
            if part.first == 0 { "N/mm" } else { "N" },
            vec![points(), Axis::numbered("Wurzel", "Root", count), parts_axis()],
            flat(&along),
        ));
    }

    let result = cutout::calculate(laminate, input)?;
    out.push(Quantity::new(
        "cutout.edge.angles",
        "α, ν",
        Text::new(
            "Ortswinkel α und Winkel der Randnormalen ν",
            "Angle of the position α and of the edge's normal ν",
        ),
        "°",
        vec![points(), Axis::new("Winkel", "Angle", ["α", "ν"])],
        edges
            .iter()
            .flat_map(|e| [e.alpha, e.normal.1.atan2(e.normal.0).to_degrees()])
            .collect(),
    ));
    out.push(Quantity::new(
        "cutout.edge.resultants",
        "n, m",
        Text::new("Schnittgrößen am Lochrand", "Stress resultants along the edge"),
        "N/mm | N",
        vec![points(), Axis::new("Größe", "Quantity", RESULTANTS)],
        result.points.iter().flat_map(|p| [p.n_x, p.n_y, p.n_xy, p.m_x, p.m_y, p.m_xy]).collect(),
    ));
    out.push(Quantity::new(
        "cutout.edge.local",
        "n_θ, n_ν, n_νθ, m_θ",
        Text::new(
            "Schnittgrößen längs (θ) und quer (ν) zum Rand; quer müssen die Kräfte null sein",
            "Resultants along (θ) and across (ν) the edge; the forces across it have to be zero",
        ),
        "N/mm | N",
        vec![points(), Axis::new("Größe", "Quantity", ["n_θ", "n_ν", "n_νθ", "m_θ"])],
        edges
            .iter()
            .zip(&result.points)
            .flat_map(|(e, p)| {
                let (c, s) = e.normal;
                [
                    p.n_theta,
                    p.n_x * c * c + p.n_y * s * s + 2.0 * p.n_xy * s * c,
                    (p.n_y - p.n_x) * s * c + p.n_xy * (c * c - s * s),
                    p.m_theta,
                ]
            })
            .collect(),
    ));
    Ok(out)
}

/// What a set of potentials is called: `force` and `moment` of a symmetric
/// laminate, `coupled` of an unsymmetric one - `coupled_1` and `coupled_2`
/// where two slightly changed stiffnesses are averaged around a double root.
fn part_id(symmetric: bool, index: usize, count: usize) -> String {
    match (symmetric, index) {
        (true, 0) => "force".to_string(),
        (true, _) => "moment".to_string(),
        (false, _) if count == 1 => "coupled".to_string(),
        (false, i) => format!("coupled_{}", i + 1),
    }
}

fn potentials(out: &mut Vec<Quantity>, id: &str, p: &Potentials, first: usize) {
    let roots = || Axis::numbered("Wurzel", "Root", p.s.len());
    out.push(Quantity::new(
        &format!("{id}.roots"),
        "s_j",
        Text::new(
            "Wurzeln der charakteristischen Gleichung (obere Halbebene)",
            "Roots of the characteristic equation (upper half plane)",
        ),
        "",
        vec![roots(), parts_axis()],
        flat(&p.s),
    ));
    out.push(Quantity::new(
        &format!("{id}.mapping_ab"),
        "a_j, b_j",
        Text::new("Abbildungskonstanten je Wurzel", "Mapping constants of each root"),
        "",
        vec![Axis::new("Konstante", "Constant", ["a", "b"]), roots(), parts_axis()],
        flat(p.a.iter().chain(&p.b)),
    ));
    out.push(Quantity::new(
        &format!("{id}.coefficients"),
        "α_j, β_j",
        Text::new("Koeffizienten der Potentiale", "Coefficients of the potentials"),
        if first == 0 { "N/mm" } else { "" },
        vec![Axis::new("Koeffizient", "Coefficient", ["α", "β"]), roots(), parts_axis()],
        flat(p.alpha.iter().chain(&p.beta)),
    ));
    out.push(Quantity::new(
        &format!("{id}.resultants_per_potential"),
        "",
        Text::new(
            "Beitrag jedes Potentials zu den Schnittgrößen",
            "Contribution of each potential to the stress resultants",
        ),
        "",
        vec![
            Axis::new("Größe", "Quantity", RESULTANTS[first..first + p.rows.len()].to_vec()),
            roots(),
            parts_axis(),
        ],
        flat(p.rows.iter().flatten()),
    ));
}

/// Both terms of Radford's formula, taken apart.
pub fn spring_in(
    laminate: &CltLaminate,
    input: &SpringInInput,
) -> Result<Vec<Quantity>, SpringInError> {
    let result = spring_in::calculate(laminate, input)?;
    let alpha = alpha_global(laminate);
    let numerator = (result.alpha_circumferential - input.alphat_thick) * result.delta_t;
    let denominator = 1.0 + input.alphat_thick * result.delta_t;
    let mut out = vec![
        Quantity::new(
            "spring_in.alpha",
            "α",
            Text::new(
                "Wärmeausdehnungskoeffizienten des Laminats",
                "Thermal expansion coefficients of the laminate",
            ),
            "1/K",
            vec![Axis::new("Richtung", "Direction", ["x", "y", "xy"])],
            alpha[..3].to_vec(),
        ),
        Quantity::scalar(
            "spring_in.alpha_circumferential",
            "α_u",
            Text::new("Koeffizient in Umfangsrichtung", "Coefficient around the bend"),
            "1/K",
            result.alpha_circumferential,
        ),
        Quantity::scalar(
            "spring_in.delta_t",
            "ΔT",
            Text::new("Temperaturdifferenz", "Temperature difference"),
            "K",
            result.delta_t,
        ),
        Quantity::new(
            "spring_in.thermal",
            "Δφ/φ",
            Text::new(
                "Thermischer Anteil: (α_u − α_r) ΔT / (1 + α_r ΔT)",
                "Thermal part: (α_u − α_r) ΔT / (1 + α_r ΔT)",
            ),
            "",
            vec![Axis::new("Größe", "Quantity", ["Zähler/numerator", "Nenner/denominator", "Δφ/φ"])],
            vec![numerator, denominator, numerator / denominator],
        ),
    ];
    if let SpringInModel::EnhancedRadford { eps_circumferential, eps_thickness } = input.model {
        out.push(Quantity::new(
            "spring_in.chemical",
            "Δφ/φ",
            Text::new(
                "Chemischer Anteil: (ε_u − ε_r) / (1 + ε_r)",
                "Chemical part: (ε_u − ε_r) / (1 + ε_r)",
            ),
            "",
            vec![Axis::new("Größe", "Quantity", ["Zähler/numerator", "Nenner/denominator", "Δφ/φ"])],
            vec![
                eps_circumferential - eps_thickness,
                1.0 + eps_thickness,
                input.model.chemical_term(),
            ],
        ));
    }
    out.push(Quantity::new(
        "spring_in.angles",
        "Δφ",
        Text::new("Änderungen des Umlenkwinkels und Umlenkwinkel am Bauteil", "Changes of the turn angle and turn angle of the part"),
        "°",
        vec![Axis::new("Anteil", "Part", ["th", "ch", "Δφ", "φ + Δφ"])],
        vec![result.thermal_angle, result.chemical_angle, result.delta_angle, result.final_angle],
    ));
    Ok(out)
}

/// What every model gives for this pairing, the intermediate values of each,
/// and which one the material uses.
pub fn micromechanics(
    fibre: &Fibre,
    matrix: &MatrixMaterial,
    micro: &MicroMechanics,
) -> Vec<Quantity> {
    let phi = micro.phi;
    let predicting: Vec<Model> = Model::ALL.into_iter().filter(Model::predicts).collect();
    let mut out = vec![
        Quantity::scalar(
            "micro.matrix_g",
            "G_m",
            Text::new("Schubmodul der Matrix, E/(2(1+ν))", "Shear modulus of the matrix, E/(2(1+ν))"),
            "MPa",
            matrix.g(),
        ),
        Quantity::new(
            "micro.models",
            "",
            Text::new("Ergebnisse aller Modelle", "Results of every model"),
            "t/mm³ | MPa | MPa | – | MPa",
            vec![
                Axis::new("Modell", "Model", predicting.iter().map(|m| m.code())),
                Axis::new("Größe", "Quantity", ["ρ", "E∥", "E⊥", "ν∥⊥", "G∥⊥"]),
            ],
            predicting
                .iter()
                .flat_map(|m| {
                    [
                        m.rho(fibre, matrix, phi),
                        m.e_par(fibre, matrix, phi),
                        m.e_nor(fibre, matrix, phi),
                        m.nue12(fibre, matrix, phi),
                        m.g(fibre, matrix, phi),
                    ]
                    .map(|v| v.expect("only predicting models"))
                })
                .collect(),
        ),
        // The choice, as a matrix of the same shape: 1 where a model is used.
        Quantity::new(
            "micro.selected",
            "",
            Text::new(
                "Verwendetes Modell je Größe (1 = verwendet; keine 1 = Wert von Hand)",
                "Model used for each quantity (1 = used; no 1 = value typed in)",
            ),
            "",
            vec![
                Axis::new("Modell", "Model", predicting.iter().map(|m| m.code())),
                Axis::new("Größe", "Quantity", ["ρ", "E∥", "E⊥", "ν∥⊥", "G∥⊥"]),
            ],
            predicting
                .iter()
                .flat_map(|m| {
                    [
                        micro.rho_model,
                        micro.e_par_model,
                        micro.e_nor_model,
                        micro.nue12_model,
                        micro.g_model,
                    ]
                    .map(|chosen| f64::from(u8::from(chosen == *m)))
                })
                .collect(),
        ),
    ];
    for model in predicting {
        for (id, symbol, shear) in [("e_nor", "E⊥", false), ("g", "G∥⊥", true)] {
            let steps = model.steps(fibre, matrix, phi, shear);
            if steps.is_empty() {
                continue;
            }
            out.push(Quantity::new(
                &format!("micro.{id}.{}", model.code()),
                symbol,
                Text::new(
                    &format!("Zwischenwerte {symbol}, {}", model.code()),
                    &format!("Intermediate values {symbol}, {}", model.code()),
                ),
                "",
                vec![Axis::new("Größe", "Quantity", steps.iter().map(|(name, _)| *name))],
                steps.iter().map(|(_, value)| *value).collect(),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cutout::CutoutGeometry;
    use crate::model::{Laminate, Layer, Material};
    use std::collections::{HashMap, HashSet};

    fn laminate(symmetric: bool, angles: &[f64]) -> CltLaminate {
        let mut m = Material::new("m", "CFK", 141_000.0, 9_340.0, 0.35, 4_500.0, 1.7e-9);
        m.alpha_t_nor = 3e-5;
        let mut l = Laminate::new("l", "l");
        l.symmetric = symmetric;
        for (i, angle) in angles.iter().enumerate() {
            l.layers.push(Layer::new(format!("{i}"), "", "m", *angle, 0.125));
        }
        CltLaminate::new(&l, &HashMap::from([("m".to_string(), m)])).unwrap()
    }

    fn get<'a>(all: &'a [Quantity], id: &str) -> &'a Quantity {
        let ids: HashSet<_> = all.iter().map(|q| &q.id).collect();
        assert_eq!(ids.len(), all.len(), "doppelte Kennung");
        all.iter().find(|q| q.id == id).unwrap_or_else(|| panic!("{id} fehlt: {ids:?}"))
    }

    #[test]
    fn the_hole_carries_its_roots_and_a_free_edge() {
        let input = CutoutInput {
            geometry: CutoutGeometry::Elliptical { a: 6.0, b: 4.0 },
            n_xy: 0.5,
            m_y: 2.0,
            values: 37,
            ..Default::default()
        };
        for (plate, parts) in [
            (laminate(true, &[0.0, 30.0]), vec!["force", "moment"]),
            (laminate(false, &[0.0, 30.0]), vec!["coupled"]),
            (laminate(false, &[0.0, 45.0, -45.0, 90.0]), vec!["coupled_1", "coupled_2"]),
        ] {
            let raw = cutout(&plate, &input).unwrap();
            assert!((get(&raw, "cutout.mapping").values[0].0 - 0.2).abs() < 1e-15);
            for part in parts {
                let roots = get(&raw, &format!("cutout.{part}.roots"));
                assert!(roots.values.chunks(2).all(|s| s[1].0 > 0.0), "{part}: {roots:?}");
                get(&raw, &format!("cutout.{part}.edge_potential"));
            }
            for point in get(&raw, "cutout.edge.local").values.chunks(4) {
                assert!(point[1].0.abs() < 1e-6 && point[2].0.abs() < 1e-6, "{point:?}");
            }
        }
        assert!(cutout(&laminate(true, &[0.0]), &CutoutInput { values: 2, ..input }).is_err());
    }

    #[test]
    fn the_spring_in_parts_add_up() {
        let input = SpringInInput {
            model: SpringInModel::EnhancedRadford { eps_circumferential: -1e-3, eps_thickness: -9e-3 },
            ..Default::default()
        };
        let plate = laminate(true, &[0.0, 90.0]);
        let raw = spring_in(&plate, &input).unwrap();
        let relative = get(&raw, "spring_in.thermal").values[2].0
            + get(&raw, "spring_in.chemical").values[2].0;
        let expected = spring_in::calculate(&plate, &input).unwrap().delta_angle;
        assert!((relative * input.angle - expected).abs() < 1e-12);
    }

    /// The steps are written down a second time, so they are put together here
    /// and have to give what the model gives.
    #[test]
    fn the_steps_of_each_model_lead_to_its_value() {
        let fibre = Fibre {
            id: "f".into(),
            name: "f".into(),
            e_par: 230_000.0,
            e_nor: 15_000.0,
            nue12: 0.2,
            g: 50_000.0,
            g13: 0.0,
            g23: 0.0,
            rho: 1.8e-9,
            alpha_t_par: 0.0,
            alpha_t_nor: 0.0,
            beta_par: 0.0,
            beta_nor: 0.0,
        };
        let matrix = MatrixMaterial {
            id: "m".into(),
            name: "m".into(),
            e: 3500.0,
            nue: 0.35,
            rho: 1.2e-9,
            alpha: 0.0,
            beta: 0.0,
        };
        let phi = 0.6;
        for shear in [false, true] {
            let m = if shear { matrix.g() } else { matrix.e };
            for model in Model::ALL {
                let v: Vec<f64> =
                    model.steps(&fibre, &matrix, phi, shear).iter().map(|(_, v)| *v).collect();
                let value = match (model, shear) {
                    (Model::Manual | Model::RuleOfMixture | Model::Hsb3710202, _) => continue,
                    (Model::Abolinsh, true) => v[1] / v[2] * m,
                    (Model::Abolinsh, false) => v[1] / v[3],
                    (Model::Chamis, _) => m / v[1],
                    (Model::HopkinsChamis, _) => m * (1.0 - v[0] + v[0] / v[1]),
                    (Model::HalpinTsai, _) => m * (1.0 + v[1] * v[2] * phi) / (1.0 - v[2] * phi),
                    (Model::Puck, true) => m * v[0] / v[1],
                    (Model::Puck, false) => v[0] * v[1] / v[2],
                };
                let expected = if shear {
                    model.g(&fibre, &matrix, phi)
                } else {
                    model.e_nor(&fibre, &matrix, phi)
                }
                .unwrap();
                assert!((value / expected - 1.0).abs() < 1e-12, "{model:?} {shear}: {value} {expected}");
            }
        }

        let raw = micromechanics(&fibre, &matrix, &MicroMechanics { phi, ..Default::default() });
        assert_eq!(get(&raw, "micro.models").values.len(), 35);
        assert_eq!(get(&raw, "micro.selected").values.iter().map(|v| v.0).sum::<f64>(), 5.0);
        get(&raw, "micro.g.hsb_37102_02");
    }
}
