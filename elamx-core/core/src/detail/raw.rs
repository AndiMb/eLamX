//! Raw data of the details, with the same ids, rows and columns as eLamX
//! (Java) 3.3 writes; see [`crate::raw`].

use super::bolted_joint::{BoltCheck, BoltedJointInput, BoltedJointResult, BoltedPartner};
use super::bonded_joint::{self, BondedJointInput, BondedJointResult, LapType};
use super::corner::{CornerResult, Smeared};
use super::interlaminar::{InterlaminarResult, TransverseForces};
use super::coupon::{CouponInput, CouponResult};
use super::notch::{NotchMethod, NotchResult};
use super::ply_thickness::{PlyThicknessInput, PlyThicknessResult};
use super::profile::{ProfileInput, ProfileResult, ProfileSide};
use super::strength::{PlyPosition, StrengthResult};
use super::tube::{TubeResult, TubeSide, KNOCK_DOWN_PRESSURE, KNOCK_DOWN_TORSION};
use crate::clt::{CltLaminate, LayerResult, PressureVesselInput, RadiusType};
use crate::cutout::CutoutInput;
use crate::raw::{Axis, Quantity, Text};

/// Id, symbol, name in German and English, unit.
type Label = (&'static str, &'static str, &'static str, &'static str, &'static str);

/// Collects the quantities under the prefix of a method.
struct Out {
    prefix: &'static str,
    quantities: Vec<Quantity>,
}

impl Out {
    fn new(prefix: &'static str) -> Self {
        Out { prefix, quantities: Vec::new() }
    }

    fn add(&mut self, (id, symbol, de, en, unit): Label, axes: Vec<Axis>, values: Vec<f64>) {
        self.quantities.push(Quantity::new(&format!("{}.{id}", self.prefix), symbol, Text::new(de, en), unit, axes, values));
    }

    fn one(&mut self, label: Label, value: impl Into<Option<f64>>) {
        if let Some(value) = value.into() {
            self.add(label, Vec::new(), vec![value]);
        }
    }

    /// Two columns: the place and the value there.
    fn curve(&mut self, label: Label, columns: [&str; 2], x: &[f64], y: &[f64]) {
        let axes = vec![Axis::numbered("Stelle", "Point", x.len()), Axis::new("Größe", "Quantity", columns)];
        self.add(label, axes, x.iter().zip(y).flat_map(|(x, y)| [*x, *y]).collect());
    }
}

pub(super) fn notch(input: &CutoutInput, result: &NotchResult) -> Vec<Quantity> {
    let mut out = Out::new("notch");
    out.one(("diameter", "D", "Lochdurchmesser", "Hole diameter", "mm"), input.geometry.a());
    let distance = match input.notch.method {
        NotchMethod::Psc => ("distance_d0", "d₀", "Abstand der Punktspannung", "Distance of the point stress", "mm"),
        NotchMethod::Asc => ("distance_a0", "a₀", "Länge der Mittelspannung", "Length of the average stress", "mm"),
    };
    out.one(distance, result.distance);
    out.one(("width", "w", "Plattenbreite", "Plate width", "mm"), input.notch.width);
    out.one(("strength0", "σ₀", "Festigkeit ohne Loch", "Strength without hole", "MPa"), input.notch.strength0);
    out.one(("stress", "σ", "Spannung fern vom Loch", "Stress far away from the hole", "MPa"), result.stress);
    out.one(("kt", "K_t", "Kerbfaktor am Lochrand", "Stress concentration at the edge of the hole", ""), result.kt);
    out.one(("peak_factor", "", "Größte Spannung am Lochrand, bezogen auf die bei 90°", "Largest stress at the edge of the hole, relative to the one at 90°", ""), result.peak_factor);
    out.one(("peak_angle", "α", "Ort der größten Spannung am Lochrand, Winkel zur Last", "Place of the largest stress at the edge of the hole, angle to the load", "°"), result.peak_angle);
    out.one(("width_factor", "K_w", "Beiwert für die Plattenbreite", "Factor for the plate width", ""), result.width_factor);
    out.one(("ratio", "σ_N/σ₀", "Verhältnis der Festigkeiten, unendliche Platte", "Ratio of the strengths, infinite plate", ""), result.ratio);
    out.one(("sigma_n", "σ_N", "Kerbfestigkeit", "Notched strength", "MPa"), result.strength);
    out.one(("rf", "RF", "Reservefaktor", "Reserve factor", ""), result.reserve_factor);
    out.curve(
        ("stress_ahead", "σ_x/σ_∞", "Spannung vor dem Loch in MPa je MPa über dem Randabstand in mm", "Stress ahead of the hole in MPa per MPa over the distance from its edge in mm", ""),
        ["y - R", "sigma/sigma_inf"],
        &result.positions,
        &result.stresses,
    );
    out.curve(
        ("ratio_over_radius", "σ_N/σ₀", "Verhältnis der Festigkeiten über dem Lochradius in mm", "Ratio of the strengths over the radius of the hole in mm", ""),
        ["R", "sigma_N/sigma_0"],
        &result.radii,
        &result.ratios,
    );
    out.quantities
}

pub(super) fn bolted_joint(input: &BoltedJointInput, result: &BoltedJointResult) -> Vec<Quantity> {
    let steps = &result.steps;
    let mut out = Out::new("bolt");
    out.one(("input.load", "P", "Last je Bolzenteilung", "Load per bolt pitch", "N"), input.load);
    out.one(("input.diameter", "d", "Durchmesser", "Diameter", "mm"), input.diameter);
    out.one(("input.pitch_width", "w", "Teilung quer zur Last", "Pitch across the load", "mm"), input.pitch_width);
    out.one(("input.edge_distance", "e", "Randabstand", "Edge distance", "mm"), input.edge_distance);
    out.one(("input.pitch_length", "p", "Teilung in Lastrichtung", "Pitch along the load", "mm"), input.pitch_length);
    if let BoltedPartner::Plate { e, t } = input.partner {
        out.one(("input.partner_e", "E₂", "E-Modul der Platte", "Young's modulus of the plate", "MPa"), e);
        out.one(("input.partner_t", "t₂", "Dicke der Platte", "Thickness of the plate", "mm"), t);
    }
    out.one(("input.bolt_e", "E_b", "E-Modul des Bolzens", "Young's modulus of the bolt", "MPa"), input.bolt_e);
    out.one(("input.allow_bolt_shear", "τ_zul", "Zulässige Schubspannung des Bolzens", "Allowable bolt shear stress", "MPa"), input.allow_bolt_shear);
    out.one(("input.allow_tension", "σ_t", "Zugfestigkeit des Laminats", "Tensile strength of the laminate", "MPa"), input.allow_tension);
    out.one(("input.allow_bearing", "σ_b", "Lochleibungsfestigkeit", "Bearing strength", "MPa"), input.allow_bearing);
    out.one(("input.allow_shearout", "τ_s", "Festigkeit gegen Scherausriss", "Shear-out strength", "MPa"), input.allow_shearout);
    out.one(("input.relief_c", "C", "Beiwert des Spannungsabbaus", "Stress relief coefficient", ""), input.relief_c);
    out.one(("input.shear_planes", "n", "Scherflächen", "Shear planes", ""), input.shear_planes as f64);

    let parts = || vec![Axis::numbered("Teil", "Part", 2)];
    out.add(
        ("huth", "a, b", "Beiwerte nach Huth", "Huth's coefficients", ""),
        vec![Axis::new("Beiwert", "Coefficient", ["a", "b"])],
        input.fastener.coefficients().to_vec(),
    );
    out.add(("ex", "E_x", "E-Modul in Lastrichtung", "Young's modulus along the load", "MPa"), parts(), steps.ex.to_vec());
    out.add(("thickness", "t", "Dicke", "Thickness", "mm"), parts(), steps.thickness.to_vec());
    out.one(("flexibility", "C", "Nachgiebigkeit eines Bolzens", "Flexibility of a bolt", "mm/N"), steps.flexibility);
    out.add(
        ("plate_stiffness", "k", "Steifigkeit zwischen zwei Bolzen", "Stiffness between two bolts", "N/mm"),
        parts(),
        steps.plate_stiffness.to_vec(),
    );
    let count = result.loads.len();
    let bolts = || Axis::numbered("Bolzen", "Bolt", count);
    out.add(("load", "P_i", "Last je Bolzen", "Load of each bolt", "N"), vec![bolts()], result.loads.clone());
    out.add(("bypass", "P_u", "Vorbeigeleitete Last", "Bypass load", "N"), vec![bolts()], result.bypass.clone());
    out.one(("kte_loaded", "K_te", "Elastischer Kerbfaktor am belasteten Loch", "Elastic stress concentration at the loaded hole", ""), steps.kte_loaded);
    out.one(("kte_open", "K_te", "Elastischer Kerbfaktor am offenen Loch", "Elastic stress concentration at the open hole", ""), steps.kte_open);
    out.add(
        ("ktc", "K_tc", "Kerbfaktor beim Versagen", "Stress concentration at failure", ""),
        vec![Axis::new("Loch", "Hole", ["loaded", "open"])],
        steps.ktc.to_vec(),
    );
    for check in &result.checks {
        let label = match check.check {
            BoltCheck::NetTension => ("stress_net", "σ_n", "Spannung im Nettoquerschnitt", "Net tension stress", "MPa"),
            BoltCheck::Bearing => ("stress_bearing", "σ_b", "Lochleibung", "Bearing stress", "MPa"),
            BoltCheck::Shearout => ("stress_shearout", "τ_s", "Schubspannung am Ausriss", "Shear-out stress", "MPa"),
            BoltCheck::BoltShear => ("stress_shear", "τ_b", "Schubspannung im Bolzen", "Bolt shear stress", "MPa"),
        };
        out.add(label, vec![bolts()], check.stresses.clone());
    }
    let known: Vec<(&str, &Vec<f64>)> =
        result.checks.iter().filter_map(|c| Some((c.check.code(), c.reserve_factors.as_ref()?))).collect();
    if !known.is_empty() {
        out.add(
            ("rf", "RF", "Reservefaktoren", "Reserve factors", ""),
            vec![bolts(), Axis::new("Nachweis", "Check", known.iter().map(|(code, _)| *code))],
            (0..count).flat_map(|i| known.iter().map(move |(_, factors)| factors[i])).collect(),
        );
    }
    out.quantities
}

pub(super) fn bonded_joint(input: &BondedJointInput, result: &BondedJointResult) -> Vec<Quantity> {
    let mut out = Out::new("bond");
    out.one(("input.load", "P", "Last je Breite", "Load per width", "N/mm"), input.load);
    out.one(("input.overlap", "L", "Überlappungslänge", "Overlap length", "mm"), input.overlap);
    out.one(("input.bond_thickness", "η", "Dicke der Klebschicht", "Thickness of the adhesive", "mm"), input.bond_thickness);
    out.one(("input.adhesive_e", "E_a", "E-Modul des Klebstoffs", "Young's modulus of the adhesive", "MPa"), input.adhesive_e);
    out.one(("input.adhesive_g", "G_a", "Schubmodul des Klebstoffs", "Shear modulus of the adhesive", "MPa"), input.adhesive_g);
    out.one(("input.allow_shear", "τ_zul", "Zulässige Schubspannung", "Allowable shear stress", "MPa"), input.allow_shear);
    out.one(("input.allow_peel", "σ_zul", "Zulässige Schälspannung", "Allowable peel stress", "MPa"), input.allow_peel);
    match &result.steps {
        bonded_joint::Steps::Single { a11, d11, e, xi, m0, v, beta, chi } => {
            out.one(("a11", "a₁₁", "Dehnnachgiebigkeit eines Teils", "Extensional compliance of a part", "mm/N"), *a11);
            out.one(("d11", "D₁₁", "Biegesteifigkeit eines Teils", "Bending stiffness of a part", "Nmm"), *d11);
            out.one(("e", "e", "Hebelarm der Last", "Lever arm of the load", "mm"), *e);
            out.one(("xi", "ξ", "Beiwert der Biegelinie", "Parameter of the deflection curve", "1/mm"), *xi);
            out.one(("k", "k", "Momentenfaktor", "Moment factor", ""), result.moment_factor);
            out.one(("m0", "M₀", "Moment am Überlappungsende", "Moment at the end of the overlap", "N"), *m0);
            out.one(("v", "V", "Querkraft am Überlappungsende", "Shear force at the end of the overlap", "N/mm"), *v);
            out.one(("beta", "β", "Abklingbeiwert der Schubspannung", "Decay parameter of the shear stress", "1/mm"), *beta);
            out.one(("chi", "χ", "Abklingbeiwert der Schälspannung", "Decay parameter of the peel stress", "1/mm"), *chi);
        }
        bonded_joint::Steps::Double { stiffness, beta } => {
            debug_assert_eq!(input.joint_type, LapType::Double);
            out.add(
                ("stiffness", "E t", "Dehnsteifigkeit eines äußeren und des halben mittleren Teils", "Extensional stiffness of an outer part and of half the middle one", "N/mm"),
                vec![Axis::new("Teil", "Part", ["lap", "half middle"])],
                stiffness.to_vec(),
            );
            out.one(("beta", "β", "Abklingbeiwert der Schubspannung", "Decay parameter of the shear stress", "1/mm"), *beta);
        }
    }
    out.curve(("tau", "τ", "Schubspannung längs der Überlappung", "Shear stress along the overlap", ""), ["s [mm]", "tau [MPa]"], &result.positions, &result.shear);
    if let Some(peel) = &result.peel {
        out.curve(("sigma", "σ", "Schälspannung längs der Überlappung", "Peel stress along the overlap", ""), ["s [mm]", "sigma [MPa]"], &result.positions, peel);
    }
    out.one(("tau_mean", "τ_m", "Mittlere Schubspannung", "Mean shear stress", "MPa"), result.mean_shear);
    out.one(("tau_max", "τ_max", "Größte Schubspannung", "Largest shear stress", "MPa"), result.max_shear);
    out.one(("sigma_max", "σ_max", "Größte Schälspannung", "Largest peel stress", "MPa"), result.max_peel);
    out.one(("rf_shear", "RF", "Reservefaktor Schub", "Reserve factor, shear", ""), result.shear_reserve);
    out.one(("rf_peel", "RF", "Reservefaktor Schälen", "Reserve factor, peel", ""), result.peel_reserve);
    out.quantities
}

pub(super) fn profile(input: &ProfileInput, result: &ProfileResult) -> Vec<Quantity> {
    let mut out = Out::new("profile");
    out.one(("input.web_height", "h", "Steghöhe", "Web height", "mm"), input.web_height);
    out.one(("input.flange_width_top", "b_o", "Flanschbreite oben", "Upper flange width", "mm"), input.flange_width_top);
    out.one(("input.flange_width_bottom", "b_u", "Flanschbreite unten", "Lower flange width", "mm"), input.flange_width_bottom);
    out.one(("input.length", "L", "Länge", "Length", "mm"), input.length);
    out.one(("input.fixity", "C", "Beiwert der Lagerung", "Fixity factor", ""), input.fixity);
    out.one(("input.force_n", "N", "Normalkraft", "Normal force", "N"), input.force_n);
    out.one(("input.moment_y", "M_y", "Moment um y", "Moment about y", "Nmm"), input.moment_y);
    out.one(("input.moment_z", "M_z", "Moment um z", "Moment about z", "Nmm"), input.moment_z);
    out.one(("input.torque", "T", "Torsionsmoment", "Torque", "Nmm"), input.torque);

    let walls = || Axis::new("Wand", "Wall", result.walls.iter().map(|w| w.part.code()));
    let columns = |labels: &[&str]| vec![walls(), Axis::new("Größe", "Quantity", labels.iter().copied())];
    let given = |value: Option<f64>| value.unwrap_or(f64::NAN);
    out.add(
        ("wall", "", "Wände: Endpunkte und Dicke in mm, Nachgiebigkeiten in mm/N und 1/(N mm)", "Walls: end points and thickness in mm, compliances in mm/N and 1/(N mm)", ""),
        columns(&["y1", "z1", "y2", "z2", "t", "a11", "a66", "d11", "d66"]),
        result.walls.iter().zip(&result.steps).flat_map(|(w, s)| [w.y1, w.z1, w.y2, w.z2, w.thickness, s.a11, s.a66, s.d11, s.d66]).collect(),
    );
    out.one(("ea", "EA", "Dehnsteifigkeit", "Extensional stiffness", "N"), result.ea);
    out.add(
        ("centroid", "y_s, z_s", "Schwerpunkt", "Center of gravity", "mm"),
        vec![Axis::new("Richtung", "Direction", ["y", "z"])],
        vec![result.y, result.z],
    );
    out.one(("ei_y", "EI_y", "Biegesteifigkeit um y", "Bending stiffness about y", "Nmm^2"), result.ei_y);
    out.one(("ei_z", "EI_z", "Biegesteifigkeit um z", "Bending stiffness about z", "Nmm^2"), result.ei_z);
    out.one(("ei_yz", "EI_yz", "Gemischte Biegesteifigkeit", "Mixed bending stiffness", "Nmm^2"), result.ei_yz);
    out.one(("ei_min", "EI_min", "Kleinste Biegesteifigkeit", "Smallest bending stiffness", "Nmm^2"), result.ei_min);
    out.one(("gj", "GJ", "Torsionssteifigkeit", "Torsional stiffness", "Nmm^2"), result.gj);
    out.one(("mass", "m", "Masse je Länge", "Mass per length", "t/mm"), result.mass);
    out.one(("p_column", "P_k", "Knicklast", "Column buckling load", "N"), result.column_load);
    out.add(
        ("n_local", "n_cr", "Beullast der Wände, mit und ohne D₁₆ und D₂₆", "Buckling load of the walls, with and without D₁₆ and D₂₆", "N/mm"),
        columns(&["n_local", "d16_d26_neglected"]),
        result.walls.iter().zip(&result.steps).flat_map(|(w, s)| [given(w.buckling_load), given(s.orthotropic)]).collect(),
    );
    out.add(
        ("wall_load", "n", "Kräfte je Breite in den Wänden", "Forces per width in the walls", "N/mm"),
        columns(&["n1", "n2", "shear"]),
        result.walls.iter().flat_map(|w| [w.n1, w.n2, w.shear]).collect(),
    );
    out.one(("rf_column", "RF", "Reservefaktor Knicken", "Reserve factor, column buckling", ""), result.column_reserve);
    out.add(
        ("rf", "RF", "Reservefaktoren der Wände", "Reserve factors of the walls", ""),
        columns(&["local_buckling", "strength"]),
        result.walls.iter().flat_map(|w| [given(w.buckling_reserve), given(w.strength_reserve)]).collect(),
    );
    let s = &result.stiffener;
    out.add(
        ("stiffener", "", "Ersatzwerte als Steife in N, mm und t", "Values as a stiffener in N, mm and t", ""),
        vec![Axis::new(
            "Größe",
            "Quantity",
            ["E", "G", "A", "I_own", "I_lower_side", "I_upper_side", "J", "rho", "z_lower_side", "z_upper_side"],
        )],
        vec![s.e, s.g, s.a, s.i_own, s.i(ProfileSide::Lower), s.i(ProfileSide::Upper), s.j, s.rho, s.lower, s.upper],
    );
    out.quantities
}

fn plies(numbers: impl Iterator<Item = usize>) -> Axis {
    Axis::new("Lage", "Ply", numbers.map(|n| n.to_string()))
}

fn place<const N: usize>(columns: [&str; N]) -> Axis {
    Axis::new("Stelle", "Place", columns)
}

/// `laminate` tells which of its criteria governs a place.
pub(super) fn strength(laminate: &CltLaminate, result: &StrengthResult) -> Vec<Quantity> {
    let mut out = Out::new("strength");
    let rows = || plies(result.layers.iter().map(|l| l.layer_number));
    let each = |value: &dyn Fn(usize, &LayerResult, PlyPosition) -> f64| -> Vec<f64> {
        let all = result.layers.iter().enumerate();
        all.flat_map(|(i, layer)| PlyPosition::ALL.map(|position| value(i, layer, position))).collect()
    };
    let number = |i: usize, layer: &LayerResult, position: PlyPosition| {
        let ply = &laminate.layers()[i];
        let checks = ply.checks(ply.criterion_id().unwrap_or(crate::failure::PUCK_ID));
        let governing = position.of(layer).map(|(_, id, level)| (id, level));
        checks.iter().position(|check| Some(*check) == governing).map_or(f64::NAN, |n| (n + 1) as f64)
    };
    let columns = || place(["top", "middle", "bottom"]);
    out.add(("criterion", "", "Nummer des maßgebenden Kriteriums der Lage", "Number of the governing criterion of the ply", ""), vec![rows(), columns()], each(&number));
    let level = |_: usize, layer: &LayerResult, position: PlyPosition| position.of(layer).map_or(f64::NAN, |(_, _, level)| level);
    out.add(("level", "j", "Lastniveau des maßgebenden Kriteriums", "Load level of the governing criterion", ""), vec![rows(), columns()], each(&level));
    for (position, id, de, en) in [
        (PlyPosition::Top, "rf_top", "Reservefaktor oben", "Reserve factor at the top"),
        (PlyPosition::Middle, "rf_mid", "Reservefaktor in der Mitte", "Reserve factor in the middle"),
        (PlyPosition::Bottom, "rf_bottom", "Reservefaktor unten", "Reserve factor at the bottom"),
    ] {
        let values = result.layers.iter().map(|l| position.of(l).map_or(f64::NAN, |(rf, _, _)| rf.minimal_reserve_factor)).collect();
        out.add((id, "RF", de, en, ""), vec![rows()], values);
    }
    out.one(("rf_min", "RF", "Kleinster Reservefaktor", "Smallest reserve factor", ""), result.critical.reserve_factor.minimal_reserve_factor);
    out.quantities
}

pub(super) fn interlaminar(forces: &TransverseForces, result: &InterlaminarResult) -> Vec<Quantity> {
    let mut out = Out::new("ilss");
    let rows = || plies(result.plies.iter().map(|p| p.layer_number));
    let direction = || Axis::new("Richtung", "Direction", ["x", "y"]);
    out.add(("q", "Q", "Querkraft", "Transverse shear force", "N/mm"), vec![direction()], vec![forces.q_x, forces.q_y]);
    let columns = ["top", "middle", "bottom"].into_iter().flat_map(|place| (0..9).map(move |i| format!("{place} {}{}", i / 3 + 1, i % 3 + 1)));
    out.add(
        ("f_matrix", "F", "Schubspannung je Momentenänderung; Zeile: Spannung x, y, xy, Spalte: Moment x, y, xy", "Shear stress per change of the moment; row: stress x, y, xy, column: moment x, y, xy", "1/mm"),
        vec![rows(), Axis::new("Stelle und Element", "Place and element", columns)],
        result.flow.iter().flatten().flatten().flatten().copied().collect(),
    );
    type Stress = fn(&super::interlaminar::InterlaminarPly) -> super::interlaminar::ShearStress;
    let stresses: [(&str, &str, Stress); 4] =
        [("tau_xz", "τ_xz", |p| p.tau_xz), ("tau_yz", "τ_yz", |p| p.tau_yz), ("tau_13", "τ₁₃", |p| p.tau_13), ("tau_23", "τ₂₃", |p| p.tau_23)];
    for (id, symbol, stress) in stresses {
        let values = result.plies.iter().map(stress).flat_map(|s| [s.top, s.middle, s.bottom, s.extreme]).collect();
        out.add((id, symbol, "Interlaminare Schubspannung", "Interlaminar shear stress", "MPa"), vec![rows(), place(["top", "middle", "bottom", "max"])], values);
    }
    if let (Some(h), Some(k)) = (result.stiffness, result.correction) {
        let index = || Axis::new("Index", "Index", ["1", "2"]);
        out.add(("h_matrix", "H", "Schubsteifigkeit", "Shear stiffness", "N/mm"), vec![index(), index()], h.concat());
        out.add(("k", "k", "Schubkorrekturfaktoren", "Shear correction factors", ""), vec![index()], k.to_vec());
    }
    if result.plies.iter().any(|p| p.reserve_factor.is_some()) {
        let row = |p: &super::interlaminar::InterlaminarPly| match (p.reserve_factor, p.critical_z) {
            (Some(rf), Some(z)) => [rf, z],
            _ if p.strength_missing => [f64::NAN, p.z],
            _ => [f64::INFINITY, p.z - 0.5 * p.thickness],
        };
        out.add(("rf", "RF", "Reservefaktor gegen interlaminaren Schub und seine Höhe z in mm", "Reserve factor against interlaminar shear and its height z in mm", ""), vec![rows(), Axis::new("Größe", "Quantity", ["rf", "z"])], result.plies.iter().flat_map(row).collect());
    }
    out.quantities
}

pub(super) fn corner(moment: f64, smeared: &Smeared, result: &CornerResult) -> Vec<Quantity> {
    let mut out = Out::new("corner");
    let (inner, outer) = (result.inner_radius, result.outer_radius);
    out.one(("opening_moment", "M", "Öffnendes Moment je Breite", "Opening moment per width", "N"), moment);
    out.add(("radius", "r", "Radius", "Radius", "mm"), vec![place(["inner", "outer"])], vec![inner, outer]);
    out.one(("e_theta", "E_θ", "Biegemodul in Umfangsrichtung, verschmiert", "Flexural modulus around the corner, smeared", "MPa"), smeared.e_theta);
    out.one(("e_r", "E_r", "Modul der weichsten Lage quer zur Faser", "Transverse modulus of the softest ply", "MPa"), smeared.e_r);
    out.one(("kappa", "κ", "√(E_θ/E_r)", "√(E_θ/E_r)", ""), smeared.kappa);
    out.one(("g", "g", "Beiwert der verschmierten Lösung", "Coefficient of the smeared solution", ""), smeared.g);
    let curve = result.radii.iter().zip(&result.stresses).flat_map(|(r, s)| [*r, *s, smeared.stress(*r)]).collect();
    let axes = vec![Axis::numbered("Stelle", "Point", result.radii.len()), Axis::new("Größe", "Quantity", ["r", "layered", "smeared"])];
    out.add(("sigma_r", "σ_r", "Spannung quer zu den Lagen über dem Radius in mm, lagenweise und verschmiert", "Stress across the plies over the radius in mm, ply by ply and smeared", "MPa"), axes, curve);
    out.one(("sigma_r_max", "σ_r,max", "Größte Zugspannung quer zu den Lagen", "Largest tensile stress across the plies", "MPa"), result.maximum);
    if let Some(radius) = result.radius {
        out.one(("sigma_r_max_radius", "r", "Radius der größten Zugspannung", "Radius of the largest tensile stress", "mm"), radius);
        out.one(("sigma_r_max_smeared", "σ_r,max", "Größte Zugspannung der verschmierten Lösung; bei Lagenblöcken zu klein", "Largest tensile stress of the smeared solution; too small for blocks of plies", "MPa"), smeared.peak());
        let estimate = 1.5 * moment / ((outer - inner) * (inner * outer).sqrt());
        out.one(("sigma_r_max_estimate", "σ_r,max", "Näherung 3M/(2t√(r_i r_a))", "Estimate 3M/(2t√(r_i r_o))", "MPa"), estimate);
    }
    out.one(("rf", "RF", "Reservefaktor gegen Aufreißen", "Reserve factor against unfolding", ""), result.reserve_factor);
    out.quantities
}

pub(super) fn tube(input: &PressureVesselInput, result: &TubeResult) -> Vec<Quantity> {
    let mut out = Out::new("tube");
    let rows = |labels: &[&str]| vec![Axis::new("Größe", "Quantity", labels.iter().copied())];
    let compared = || rows(&["coupled", "a16_a26_b16_b26_d16_d26_neglected"]);
    let radius_type = match input.radius_type {
        RadiusType::Inner => 1.0,
        RadiusType::Mean => 2.0,
        RadiusType::Outer => 4.0,
    };
    out.one(("input.pressure", "p", "Druck, innen positiv", "Pressure, positive inside", "MPa"), input.pressure);
    out.one(("input.radius", "r", "Eingegebener Radius", "Radius as entered", "mm"), input.radius);
    out.one(("input.radiustype", "", "Art des Radius: 1 innen, 2 Mitte, 4 außen", "Kind of radius: 1 inner, 2 mean, 4 outer", ""), radius_type);
    out.one(("input.axial_force", "F", "Axialkraft, Zug positiv", "Axial force, tension positive", "N"), input.axial_force);
    out.one(("input.bending_moment", "M_b", "Biegemoment", "Bending moment", "Nmm"), input.bending_moment);
    out.one(("input.torque", "T", "Torsionsmoment", "Torque", "Nmm"), input.torque);
    out.one(("input.length", "L", "Länge zwischen den gelenkigen Rändern", "Length between the simply supported edges", "mm"), input.length);
    out.one(("input.end_caps", "", "Deckel leiten den Druck in die Wand: 1 ja, 0 nein", "End caps lead the pressure into the wall: 1 yes, 0 no", ""), f64::from(u8::from(input.end_caps)));
    out.one(("mean_radius", "r_m", "Mittlerer Radius", "Mean radius", "mm"), result.mean_radius);
    let details = &result.details;
    out.add(("n", "n", "Kraftflüsse", "Forces per width", "N/mm"), rows(&["nx_force", "nx_bending", "nx_pressure", "ny_pressure", "nxy_torque"]), details.flows.to_vec());
    out.add(("stiffness", "", "Steifigkeiten des Rohres", "Stiffnesses of the tube", ""), rows(&["EA [N]", "EI [Nmm^2]", "GJ [Nmm^2]"]), vec![result.ea, result.ei, result.gj]);
    out.one(("twist", "ϑ'", "Verdrehung je Länge", "Twist per length", "rad/mm"), result.twist);
    if let Some(b) = &details.buckling {
        out.add(("gamma", "γ", "Abminderung; phi ist ihr Parameter", "Knock-down; phi is its parameter", ""), rows(&["phi", "axial", "bending", "pressure", "torsion"]), vec![b.phi, b.gamma_axial, b.gamma_bending, KNOCK_DOWN_PRESSURE, KNOCK_DOWN_TORSION]);
        if let Some(loads) = b.axial {
            out.add(("n_classic", "N_kl", "Klassische axiale Beullast", "Classical axial buckling load", "N/mm"), compared(), loads.to_vec());
        }
        if let Some(torsion) = &b.torsion {
            out.one(("t_validity", "", "Gültigkeit der Formel für Torsion, ab 500", "Validity of the formula for torsion, from 500 on", ""), torsion.validity);
            out.add(("t_allowable", "T", "Ertragbares Torsionsmoment", "Allowable torque", "Nmm"), rows(&["used", "shell_theory", "sp8007"]), torsion.allowable.to_vec());
        }
        if let Some(loads) = b.pressure {
            out.add(("p_classic", "p_kl", "Klassischer Beuldruck", "Classical buckling pressure", "MPa"), compared(), loads.to_vec());
        }
        let names: Vec<&str> = b.modes.iter().map(|(name, _, _)| *name).collect();
        let waves = vec![Axis::new("Last", "Load", names), Axis::new("Wellen", "Waves", ["m", "n"])];
        out.add(("modes", "", "Halbwellen über die Länge m und Wellen am Umfang n", "Half waves over the length m and waves around the tube n", ""), waves, b.modes.iter().flat_map(|(_, m, n)| [*m as f64, *n as f64]).collect());
        let kinds: Vec<&str> = result.shares.iter().map(|share| share.kind.code()).collect();
        out.add(("ratio", "", "Ausnutzung je Last", "Share of each load", ""), rows(&kinds), result.shares.iter().map(|share| share.ratio).collect());
        out.add(("rf_buckling", "RF", "Reservefaktor gegen Beulen", "Reserve factor against buckling", ""), compared(), vec![result.buckling_reserve_factor.unwrap_or(f64::NAN), b.simple]);
    }
    let strains = &result.tension.strains;
    out.add(("strain", "ε", "Dehnungen", "Strains", ""), rows(&["epsilon_x", "epsilon_y"]), vec![strains.epsilon_x, strains.epsilon_y]);
    let mut layers = |id: &'static str, de: &'static str, en: &'static str, side: &TubeSide| {
        let labels = side.layers.iter().flat_map(|l| ["upper", "lower"].map(|place| format!("{} {place}", l.layer_number)));
        let axes = vec![Axis::new("Lage", "Ply", labels), Axis::new("Größe", "Quantity", ["sigma_par [MPa]", "sigma_nor [MPa]", "tau [MPa]", "rf"])];
        let values = side.layers.iter().flat_map(|l| {
            [(&l.sss_upper, &l.rr_upper), (&l.sss_lower, &l.rr_lower)]
                .map(|(state, factor)| [state.stress[0], state.stress[1], state.stress[2], factor.minimal_reserve_factor])
        });
        out.add((id, "", de, en, ""), axes, values.flatten().collect());
    };
    match &result.compression {
        None => layers("layers", "Spannungen und Reservefaktoren der Lagen", "Stresses and reserve factors of the plies", &result.tension),
        Some(compression) => {
            layers("layers_tension_side", "Lagen auf der Zugseite der Biegung", "Plies where bending pulls", &result.tension);
            layers("layers_compression_side", "Lagen auf der Druckseite der Biegung", "Plies where bending compresses", compression);
        }
    }
    out.one(("rf_strength", "RF", "Reservefaktor der Festigkeit", "Reserve factor of the strength", ""), result.strength_reserve_factor);
    out.quantities
}

pub(super) fn coupon(input: &CouponInput, result: &CouponResult) -> Vec<Quantity> {
    let mut out = Out::new("coupon");
    let mut one = |id: &str, symbol: &str, de: &str, en: &str, unit: &str, value: f64| {
        out.quantities.push(Quantity::new(&format!("coupon.{id}"), symbol, Text::new(de, en), unit, Vec::new(), vec![value]));
    };
    let unit = input.unit.as_str();
    let or_nan = |value: Option<f64>| value.unwrap_or(f64::NAN);
    one("n", "n", "Anzahl", "Number", "", result.values.len() as f64);
    one("mean", "x̄", "Mittelwert", "Mean", unit, result.mean);
    one("stdev", "s", "Standardabweichung", "Standard deviation", unit, result.deviation);
    one("cv", "CV", "Variationskoeffizient", "Coefficient of variation", "", result.cv);
    if input.modified_cv {
        one("cv_modified", "CV*", "Angehobener Variationskoeffizient", "Modified coefficient of variation", "", result.used_cv);
        one("stdev_modified", "s*", "Angehobene Standardabweichung", "Modified standard deviation", unit, result.used_deviation);
    }
    one("k_b", "k_B", "Faktor für den B-Wert", "Factor for the B-basis", "", result.k_b);
    one("k_a", "k_A", "Faktor für den A-Wert", "Factor for the A-basis", "", result.k_a);
    one("b_basis", "B", "B-Wert (90 % / 95 %)", "B-basis value (90 % / 95 %)", unit, or_nan(result.b_basis));
    one("a_basis", "A", "A-Wert (99 % / 95 %)", "A-basis value (99 % / 95 %)", unit, or_nan(result.a_basis));
    one("ad", "A²", "Statistik nach Anderson und Darling", "Anderson-Darling statistic", "", or_nan(result.statistic));
    one("ad_corrected", "A*", "Statistik, für die Anzahl korrigiert", "Statistic corrected for the number", "", or_nan(result.corrected));
    one("osl", "OSL", "Beobachtetes Signifikanzniveau", "Observed significance level", "", or_nan(result.significance));
    let axis = Axis::numbered("Probe", "Specimen", result.values.len());
    let values = Quantity::new("coupon.values", "x", Text::new("Einzelwerte", "Values"), unit, vec![axis], result.values.clone());
    out.quantities.insert(0, values);
    out.quantities
}

pub(super) fn ply(input: &PlyThicknessInput, result: &PlyThicknessResult) -> Vec<Quantity> {
    let mut out = Out::new("ply");
    out.one(("areal_weight", "m_f", "Flächengewicht der Fasern", "Areal weight of the fibres", "g/m²"), input.areal_weight);
    out.one(("resin_content", "w_r", "Harzmassenanteil", "Resin mass content", ""), result.resin_content);
    out.one(("phi", "φ", "Faservolumenanteil", "Fibre volume fraction", ""), result.phi);
    out.one(("thickness", "t", "Lagendicke", "Ply thickness", "mm"), result.thickness);
    out.one(("density", "ρ", "Dichte der Lage", "Density of the ply", "t/mm³"), result.density);
    out.quantities
}
