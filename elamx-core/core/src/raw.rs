//! The raw data of a calculation: everything it was given, everything it
//! worked out on the way, and which core did it.
//!
//! A normal answer carries what a screen shows. This is the other answer, made
//! only when someone asks for it: one shape for every method, so that a viewer
//! or a CSV export is written once and a new method needs no code in either.
//!
//! The shape is a list of [`Quantity`] - a named number, vector, matrix or
//! stack of matrices with its unit and the names of its rows and columns. The
//! names are given in German and English here rather than in the frontend,
//! because only the calculation knows what it calculated.
//!
//! JSON has no infinities, and `serde_json` writes one as `null` - which reads
//! as "nothing there". Raw data must not lose that, so [`Number`] writes them
//! as the strings `"Infinity"`, `"-Infinity"` and `"NaN"`.

use serde::{Serialize, Serializer};

/// The version of this shape. Raised when a reader of the old one would
/// misread the new one; additional quantities do not raise it.
pub const FORMAT: &str = "elamx-raw/1";

/// The version of eLamX (Java) whose methods this core follows.
pub const JAVA_REFERENCE: &str = "3.3.0";

/// Which core calculated.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CoreVersion {
    pub name: String,
    pub version: String,
    /// The eLamX (Java) release the methods correspond to.
    pub java_reference: String,
}

impl CoreVersion {
    pub fn current() -> Self {
        CoreVersion {
            name: "elamx-core".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            java_reference: JAVA_REFERENCE.to_string(),
        }
    }
}

/// A number that survives JSON: finite ones as numbers, the rest by name.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "RawNumber", export_to = "../../../web/src/lib/generated/", type = "number | \"Infinity\" | \"-Infinity\" | \"NaN\""))]
pub struct Number(pub f64);

impl Serialize for Number {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.is_finite() {
            serializer.serialize_f64(self.0)
        } else if self.0.is_nan() {
            serializer.serialize_str("NaN")
        } else if self.0 > 0.0 {
            serializer.serialize_str("Infinity")
        } else {
            serializer.serialize_str("-Infinity")
        }
    }
}

/// A text in the two languages of the interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "RawText", export_to = "../../../web/src/lib/generated/"))]
pub struct Text {
    pub de: String,
    pub en: String,
}

impl Text {
    pub fn new(de: &str, en: &str) -> Self {
        Text { de: de.to_string(), en: en.to_string() }
    }
}

/// One dimension of a quantity: what it runs over and what each step is called.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct Axis {
    pub name: Text,
    /// One label per entry. Neutral in both languages: symbols, numbers.
    pub labels: Vec<String>,
}

impl Axis {
    pub fn new<S: Into<String>>(de: &str, en: &str, labels: impl IntoIterator<Item = S>) -> Self {
        Axis { name: Text::new(de, en), labels: labels.into_iter().map(Into::into).collect() }
    }

    /// Labels `1..=count`.
    pub fn numbered(de: &str, en: &str, count: usize) -> Self {
        Axis::new(de, en, (1..=count).map(|i| i.to_string()))
    }
}

/// One quantity of the calculation.
///
/// `values` is row-major over `axes`: no axis is one number, one a vector, two
/// a matrix (rows first), three a stack of matrices. Its length is always the
/// product of the label counts; [`Quantity::new`] insists on that.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct Quantity {
    /// Stable and unique within one answer, e.g. `clt.abd`. For code; the name
    /// is for people.
    pub id: String,
    /// The formula symbol in plain Unicode, e.g. `Q̄`. May be empty.
    pub symbol: String,
    pub name: Text,
    /// In the units of the project (N, mm, MPa, t, s, K). Empty: dimensionless,
    /// or different per entry - then the labels say so.
    pub unit: String,
    pub axes: Vec<Axis>,
    pub values: Vec<Number>,
}

impl Quantity {
    /// Panics when the values do not fill the axes: that is a mistake in the
    /// code that built it, never in the input.
    pub fn new(id: &str, symbol: &str, name: Text, unit: &str, axes: Vec<Axis>, values: Vec<f64>) -> Self {
        let expected: usize = axes.iter().map(|axis| axis.labels.len()).product();
        assert_eq!(values.len(), expected, "raw quantity '{id}' does not fill its axes");
        Quantity {
            id: id.to_string(),
            symbol: symbol.to_string(),
            name,
            unit: unit.to_string(),
            axes,
            values: values.into_iter().map(Number).collect(),
        }
    }

    pub fn scalar(id: &str, symbol: &str, name: Text, unit: &str, value: f64) -> Self {
        Quantity::new(id, symbol, name, unit, Vec::new(), vec![value])
    }
}

/// What a calculation can be asked to add beyond its ordinary intermediate
/// results, because it is large.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct RawOptions {
    /// The assembled system matrices (K, Kg, M) and load vectors. With 30 x 30
    /// terms one matrix has 810 000 entries.
    pub matrices: bool,
    /// All eigenvectors rather than none.
    pub eigenvectors: bool,
}

/// The whole answer.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct RawData {
    /// Always [`FORMAT`].
    pub format: String,
    pub core: CoreVersion,
    /// The entry point, e.g. `compute_buckling`.
    pub method: String,
    /// The request as the core understood it, defaults filled in.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub input: serde_json::Value,
    /// The ordinary answer of the entry point, unchanged.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub result: serde_json::Value,
    pub quantities: Vec<Quantity>,
    /// Notes on the calculation that are not numbers: which way was taken,
    /// what was left out and why.
    pub notes: Vec<Text>,
}

impl RawData {
    pub fn new(method: &str, input: serde_json::Value, result: serde_json::Value) -> Self {
        RawData {
            format: FORMAT.to_string(),
            core: CoreVersion::current(),
            method: method.to_string(),
            input,
            result,
            quantities: Vec::new(),
            notes: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_json_cannot_hold_is_named_rather_than_nulled() {
        let quantity = Quantity::new(
            "t.v",
            "v",
            Text::new("Werte", "Values"),
            "",
            vec![Axis::numbered("Nr.", "No.", 4)],
            vec![0.1, f64::INFINITY, f64::NEG_INFINITY, f64::NAN],
        );
        let json = serde_json::to_string(&quantity.values).unwrap();
        assert_eq!(json, r#"[0.1,"Infinity","-Infinity","NaN"]"#);
    }

    #[test]
    #[should_panic(expected = "does not fill its axes")]
    fn a_quantity_fills_its_axes() {
        Quantity::new("t.v", "v", Text::new("", ""), "", vec![Axis::numbered("", "", 3)], vec![1.0]);
    }
}
