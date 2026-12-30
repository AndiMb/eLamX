//! Everything a sandwich calculation worked out, in the shape of [`crate::raw`].

use super::calculate::{position, SandwichSolution};
use super::{SandwichRequest, SandwichStructure};
use crate::raw::{Axis, Quantity, RawData, RawOptions, Text};

const DISPLACEMENTS: [&str; 3] = ["u", "v", "w"];
const FORCES: [&str; 3] = ["Fx", "Fy", "Fz"];
const FACES: [&str; 2] = ["z-", "z+"];
const STATIONS: [&str; 3] = ["-t/2", "0", "+t/2"];

/// The raw data of a finished calculation. `method` is the entry point.
pub fn raw_data(method: &str, request: &SandwichRequest, solution: &SandwichSolution, options: &RawOptions) -> RawData {
    let json = |value: Result<serde_json::Value, serde_json::Error>| value.unwrap_or(serde_json::Value::Null);
    let mut raw = RawData::new(method, json(serde_json::to_value(request)), json(serde_json::to_value(&solution.summary)));
    let out = &solution.output;
    let [x, y] = &solution.mesh;
    let points = out.face_strain.len() / 18;
    let core_layers = out.core_stress.len() / (points * 9).max(1);

    let nodes = || Axis::numbered("Knoten", "Node", out.raw.nodes.len() / 3);
    let elements = || Axis::numbered("Element", "Element", out.raw.elements.len() / 20);
    let point = || Axis::numbered("Integrationspunkt", "Integration point", points);
    let faces = || Axis::new("Deckschicht", "Face", FACES);
    let stations = |de: &str, en: &str| Axis::new(de, en, STATIONS);
    let of = |de: &str, en: &str, labels: &[&str]| Axis::new(de, en, labels.iter().copied());
    let numbers = |values: &[f64]| values.iter().map(|v| v.to_string()).collect::<Vec<_>>();

    let mut add = |id: &str, symbol: &str, de: &str, en: &str, unit: &str, axes: Vec<Axis>, values: Vec<f64>| {
        raw.quantities.push(Quantity::new(&format!("sandwich.{id}"), symbol, Text::new(de, en), unit, axes, values));
    };

    let matrices = solution.stiffness.iter().flatten().flatten().flatten().copied().collect();
    let kinds = Axis::new("Matrix", "Matrix", ["A [N/mm]", "B [N]", "D [N mm]"]);
    let xyz = || of("Komponente", "Component", &["x", "y", "xy"]);
    add(
        "face_stiffness",
        "A, B, D",
        "Steifigkeiten der Deckschichten um ihre eigene Mittelebene",
        "Stiffness of the faces about their own middle",
        "",
        vec![faces(), kinds, xyz(), xyz()],
        matrices,
    );
    add("mesh_x", "x", "Netzlinien in x", "Mesh lines in x", "mm", vec![Axis::numbered("Linie", "Line", x.len())], x.clone());
    add("mesh_y", "y", "Netzlinien in y", "Mesh lines in y", "mm", vec![Axis::numbered("Linie", "Line", y.len())], y.clone());
    add(
        "nodes",
        "x, y, z",
        "Knoten des FE-Netzes, z = 0 in der Mitte des Kerns",
        "Nodes of the finite element mesh, z = 0 in the middle of the core",
        "mm",
        vec![nodes(), of("Koordinate", "Coordinate", &["x", "y", "z"])],
        out.raw.nodes.clone(),
    );
    add(
        "elements",
        "",
        "Knotennummern je Element: Ecken unten, Ecken oben, Kantenmitten unten, oben, senkrecht",
        "Node numbers of each element: lower corners, upper corners, middles of the lower, upper and upright edges",
        "",
        vec![elements(), Axis::numbered("Knoten im Element", "Node in the element", 20)],
        // Numbered from 1 like the axis of the nodes
        out.raw.elements.iter().map(|n| f64::from(*n) + 1.0).collect(),
    );
    add(
        "load",
        "f",
        "Knotenlasten",
        "Nodal loads",
        "N",
        vec![nodes(), of("Richtung", "Direction", &FORCES)],
        out.raw.load.clone(),
    );
    add(
        "displacement",
        "u",
        "Knotenverschiebungen durch Druck und Stempellasten",
        "Nodal displacements from pressure and pad loads",
        "mm",
        vec![nodes(), of("Richtung", "Direction", &DISPLACEMENTS)],
        out.raw.displacement.clone(),
    );
    add(
        "reaction",
        "r = K u - f",
        "Reaktionskräfte der Lager je Knoten",
        "Reaction forces of the supports at each node",
        "N",
        vec![nodes(), of("Richtung", "Direction", &FORCES)],
        out.raw.reaction.clone(),
    );
    add("residual", "|K u - f| / |f|", "Relativer Fehler der Lösung", "Relative error of the solution", "", vec![], vec![out.residual]);
    add(
        "membrane_strain",
        "ε⁰",
        "Gleichmäßige Dehnung durch die Lasten in der Ebene",
        "Uniform strain from the loads in the plane",
        "",
        vec![of("Komponente", "Component", &["εx", "εy", "γxy"])],
        out.strain.to_vec(),
    );
    add(
        "points",
        "x, y",
        "Integrationspunkte in der Ebene",
        "Integration points in the plane",
        "mm",
        vec![point(), of("Koordinate", "Coordinate", &["x", "y"])],
        (0..points).flat_map(|p| position(x, y, p)).collect(),
    );
    add(
        "face_strain",
        "ε",
        "Verzerrungen der Deckschichten aus der Biegung, ohne die gleichmäßige Dehnung",
        "Strains of the faces from bending, without the uniform strain",
        "",
        vec![faces(), point(), stations("Höhe in der Deckschicht", "Height in the face"), of("Komponente", "Component", &["εx", "εy", "γxy"])],
        out.face_strain.clone(),
    );
    add(
        "core_stress",
        "σ, τ",
        "Spannungen im Kern im Koordinatensystem der Platte",
        "Stresses in the core in the axes of the plate",
        "MPa",
        vec![
            Axis::numbered("Kernlage von unten", "Core layer from below", core_layers),
            point(),
            stations("Höhe in der Lage", "Height in the layer"),
            of("Komponente", "Component", &["σz", "τyz", "τxz"]),
        ],
        out.core_stress.clone(),
    );
    let centres = |lines: &[f64]| numbers(&lines.windows(2).map(|p| (p[0] + p[1]) / 2.0).collect::<Vec<_>>());
    add(
        "field_reserve",
        "RF",
        "Kleinster Reservefaktor über die Dicke je Feld",
        "Smallest reserve factor through the thickness for each field",
        "",
        vec![
            of("Teil", "Part", &["z-", "0", "z+"]),
            Axis::new("Feldmitte x [mm]", "Centre of the field x [mm]", centres(&solution.x)),
            Axis::new("Feldmitte y [mm]", "Centre of the field y [mm]", centres(&solution.y)),
        ],
        solution.fields.concat(),
    );
    let modes = out.eigenvalues.len();
    if modes > 0 {
        let axis = || Axis::numbered("Beulform", "Buckling mode", modes);
        add("eigenvalues", "λ", "Beulfaktoren", "Buckling factors", "", vec![axis()], out.eigenvalues.clone());
        if options.eigenvectors {
            add(
                "modes",
                "φ",
                "Beulformen auf Unterseite, Mittelebene und Oberseite, größte Verschiebung 1",
                "Buckling modes on the lower side, the middle and the upper side, largest displacement 1",
                "",
                vec![
                    axis(),
                    of("Fläche", "Surface", &["z-", "0", "z+"]),
                    Axis::new("x [mm]", "x [mm]", numbers(&solution.x)),
                    Axis::new("y [mm]", "y [mm]", numbers(&solution.y)),
                    of("Richtung", "Direction", &DISPLACEMENTS),
                ],
                out.modes.concat(),
            );
        }
    }
    if !solution.strips.is_empty() {
        let columns = [
            "φ [°]", "n [N/mm]", "L [mm]", "nₑ", "n_dof", "λ", "n_face/n", "n_crit [N/mm]",
        ];
        let or_nan = |v: Option<f64>| v.unwrap_or(f64::NAN);
        add(
            "wrinkling_strip",
            "",
            "FE-Streifen für das Knittern: Richtung und Größe der Druckkraft, Länge, Elemente, Unbekannte, Eigenwert, Lastanteil der Deckschicht, kritische Kraft",
            "Finite element strips for wrinkling: direction and size of the compression, length, elements, unknowns, eigenvalue, share of the face, critical force",
            "",
            vec![
                of("Deckschicht", "Face", &solution.strips.iter().map(|s| if s.check == super::SandwichCheck::WrinklingTop { "z+" } else { "z-" }).collect::<Vec<_>>()),
                of("Größe", "Quantity", &columns),
            ],
            solution
                .strips
                .iter()
                .flat_map(|s| {
                    [s.angle.to_degrees(), s.force, s.length, s.elements as f64, s.unknowns as f64, or_nan(s.eigenvalue), s.share, or_nan(s.critical)]
                })
                .collect(),
        );
    }

    if options.matrices {
        raw.notes.push(Text::new(
            &format!("Die Steifigkeitsmatrix fehlt: Sie hat {0} x {0} Einträge und liegt nur zerlegt vor.", out.unknowns),
            &format!("The stiffness matrix is missing: it has {0} x {0} entries and exists only factorised.", out.unknowns),
        ));
    } else {
        raw.notes.push(Text::new("Die Steifigkeitsmatrix ist nicht enthalten.", "The stiffness matrix is not included."));
    }
    if modes > 0 && !options.eigenvectors {
        raw.notes.push(Text::new("Die Beulformen sind nicht enthalten.", "The buckling modes are not included."));
    }
    if request.input.structure == SandwichStructure::Bending {
        raw.notes.push(Text::new(
            "Die Verschiebungen zählen ab den Auflagern (Mittelebene, Probenmitte). Die Auflager drücken gleichmäßig über die Stempelbreite; ihre Kräfte stehen bei den Reaktionskräften.",
            "The displacements count from the supports (middle surface, centre line). The supports press evenly over the pad width; their forces are among the reaction forces.",
        ));
    }
    raw.notes.push(Text::new(
        "Lasten in der Ebene gehen als gleichmäßige Dehnung ein und stehen nicht in den Knotenlasten.",
        "Loads in the plane enter as a uniform strain and are not among the nodal loads.",
    ));
    raw
}
