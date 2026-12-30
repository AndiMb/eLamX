//! Everything a draping worked out, in the shape of [`crate::raw`].

use super::net::DrapedNet;
use crate::raw::{Axis, Quantity, RawData, RawOptions, Text};

/// The raw data of a net. `method` is the entry point.
pub fn raw_data(method: &str, net: &DrapedNet, _options: &RawOptions) -> RawData {
    let json = |value: Result<serde_json::Value, serde_json::Error>| value.unwrap_or(serde_json::Value::Null);
    let mut raw = RawData::new(method, json(serde_json::to_value(&net.input)), json(serde_json::to_value(net.figures())));
    let l = &net.lattice;
    let warp = || Axis::new("Knoten in Kettrichtung", "Node in warp direction", (0..l.ni).map(|i| (i as i64 - l.i0 as i64).to_string()));
    let weft = || Axis::new("Knoten in Schussrichtung", "Node in weft direction", (0..l.nj).map(|j| (j as i64 - l.j0 as i64).to_string()));
    let xyz = |labels: [&str; 3]| Axis::new("Koordinate", "Coordinate", labels);
    // Where there is no node there is no number either
    let valid = |values: &[[f64; 3]]| values.iter().zip(&l.valid).flat_map(|(v, valid)| if *valid { *v } else { [f64::NAN; 3] }).collect();
    raw.quantities.push(Quantity::new(
        "draping.nodes",
        "x, y, z",
        Text::new("Knoten des Netzes", "Nodes of the net"),
        "mm",
        vec![warp(), weft(), xyz(["x", "y", "z"])],
        valid(&l.nodes),
    ));
    raw.quantities.push(Quantity::new(
        "draping.normals",
        "n",
        Text::new("Äußere Normale an den Knoten", "Outer normal at the nodes"),
        "",
        vec![warp(), weft(), xyz(["nx", "ny", "nz"])],
        valid(&l.normals),
    ));
    raw.quantities.push(Quantity::new(
        "draping.pattern",
        "X, Y",
        Text::new("Knoten im ebenen Zuschnitt", "Nodes in the flat pattern"),
        "mm",
        vec![warp(), weft(), Axis::new("Koordinate", "Coordinate", ["X", "Y"])],
        net.pattern.iter().zip(&l.valid).flat_map(|(v, valid)| if *valid { *v } else { [f64::NAN; 2] }).collect(),
    ));
    let columns = ["i", "j", "γ [°]", "Δφ₁ [°]", "Δφ₂ [°]", "A [mm²]", "t/t₀"];
    raw.quantities.push(Quantity::new(
        "draping.cells",
        "",
        Text::new(
            "Maschen: Nummer in Kett- und Schussrichtung, Scherwinkel, Abweichung von Kette und Schuss, Fläche auf dem Bauteil, Dicke zur Ausgangsdicke",
            "Cells: number in warp and weft direction, shear angle, deviation of warp and weft, area on the body, thickness over the initial one",
        ),
        "",
        vec![Axis::numbered("Masche", "Cell", net.len()), Axis::new("Größe", "Quantity", columns)],
        (0..net.len())
            .flat_map(|c| {
                let [i, j] = net.number(c).map(f64::from);
                let [shear, warp, weft] = [net.shear(), net.warp_deviation(), net.weft_deviation()].map(|v| f64::from(v[c]));
                [i, j, shear, warp, weft, net.area()[c], net.thickness_factor(c)]
            })
            .collect(),
    ));
    // Polygons of different lengths, so one row for each corner
    let cut: Vec<usize> = (0..net.len()).filter(|c| !net.is_complete(*c)).collect();
    let corners: Vec<f64> = cut.iter().flat_map(|c| net.outline(*c).iter().flat_map(move |p| [*c as f64 + 1.0, p[0], p[1]])).collect();
    raw.quantities.push(Quantity::new(
        "draping.outline",
        "ξ, η",
        Text::new(
            "Ecken der am Rand beschnittenen Maschen in den Koordinaten der Masche, 0 bis 1",
            "Corners of the cells cut off at the edge, in the coordinates of the cell, 0 to 1",
        ),
        "",
        vec![Axis::numbered("Ecke", "Corner", corners.len() / 3), Axis::new("Größe", "Quantity", ["Nr./No.", "ξ", "η"])],
        corners,
    ));
    raw.notes.push(Text::new(
        "Wo das Netz keinen Knoten hat, steht NaN. Kette ist bei einer UD-Lage die Faserrichtung; einen Schuss hat sie nicht.",
        "NaN where the net has no node. In a unidirectional ply the warp is the fibre direction; it has no weft.",
    ));
    raw
}
