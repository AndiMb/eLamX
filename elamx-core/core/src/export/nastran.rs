//! Nastran: MAT1/MAT8 material cards and one PCOMP.
//! Reference: eLamX2/Export/src/de/elamx/export/Nastran/{NastranExport,NastranCardCreator,FixedFloat}.java
//!
//! A Nastran card is a grid: eight fields of eight characters, or five of
//! sixteen in the large format, continued onto as many lines as the data needs.
//! So the card is not written left to right - values are placed at a (line,
//! column) and the gaps are filled afterwards, which is what `Card` below does
//! and why it exists at all.

use super::java_number::{java_double, java_exponential_upper, pad_left, pad_right};
use super::{is_isotropic_enough, layer_order_comment, ExportOptions, Stack};
use crate::model::Material;
use serde::{Deserialize, Serialize};

/// Which field width to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(rename_all = "snake_case")]
pub enum NastranFormat {
    /// Eight characters per field.
    #[default]
    Small,
    /// Sixteen, for values that do not fit in eight.
    Large,
    /// Comma separated, a new line starting with `+`.
    Free,
}

/// One value at its place in the card's grid.
struct Entry {
    line: usize,
    column: usize,
    value: Value,
}

enum Value {
    Int(i64),
    Real(f64),
    Text(String),
}

/// A card under construction. Values may be added in any order; `finish` sorts
/// them and fills the gaps.
struct Card {
    name: String,
    format: NastranFormat,
    entries: Vec<Entry>,
}

impl Card {
    fn new(name: &str, format: NastranFormat) -> Self {
        Card {
            name: name.to_string(),
            format,
            entries: Vec::new(),
        }
    }

    fn int(&mut self, line: usize, column: usize, value: i64) {
        debug_assert!((2..10).contains(&column), "Nastran-Spalte liegt ausserhalb 2..9");
        self.entries.push(Entry { line, column, value: Value::Int(value) });
    }

    fn real(&mut self, line: usize, column: usize, value: f64) {
        debug_assert!((2..10).contains(&column), "Nastran-Spalte liegt ausserhalb 2..9");
        self.entries.push(Entry { line, column, value: Value::Real(value) });
    }

    #[allow(dead_code)]
    fn text(&mut self, line: usize, column: usize, value: &str) {
        let value = if value.len() > 8 { &value[..8] } else { value };
        self.entries.push(Entry {
            line,
            column,
            value: Value::Text(value.to_string()),
        });
    }

    fn finish(mut self) -> String {
        self.entries.sort_by_key(|e| (e.line, e.column));
        match self.format {
            NastranFormat::Large => self.large(),
            NastranFormat::Small => self.small(),
            NastranFormat::Free => self.free(),
        }
    }

    fn small(&self) -> String {
        let mut card = pad_right(&self.name, 8);
        let mut column = 2;
        let mut line = 1;

        for entry in &self.entries {
            if column == 10 {
                card.push_str("+\n+       ");
                column = 2;
                line += 1;
            }
            while column != entry.column || line != entry.line {
                card.push_str("        ");
                column += 1;
                if column == 10 {
                    card.push_str("+\n+       ");
                    column = 2;
                    line += 1;
                }
            }
            card.push_str(&entry.value.field(8));
            column += 1;
        }

        card
    }

    /// Fields separated by commas; empty ones at the end of a line are left out.
    fn free(&self) -> String {
        let mut card = self.name.clone();
        let mut column = 1;
        let mut line = 1;
        for entry in &self.entries {
            while line < entry.line {
                card.push_str("\n+");
                line += 1;
                column = 1;
            }
            while column < entry.column {
                card.push(',');
                column += 1;
            }
            card.push_str(entry.value.field(8).trim());
        }
        card
    }

    fn large(&self) -> String {
        // The name gets a star, and every field is sixteen wide - which means
        // one logical line of eight fields becomes two physical ones, hence the
        // doubling of the line number below.
        let mut card = if self.name.len() < 8 {
            pad_right(&format!("{}*", self.name), 8)
        } else {
            pad_right(&format!("{}*", &self.name[..7]), 8)
        };
        let mut column = 2;
        let mut line = 1;

        for entry in &self.entries {
            if column == 6 {
                card.push_str("*\n*       ");
                column = 2;
                line += 1;
            }
            let (entry_column, entry_line) = if entry.column < 6 {
                (entry.column, entry.line * 2 - 1)
            } else {
                (entry.column - 4, entry.line * 2)
            };
            while column != entry_column || line != entry_line {
                card.push_str("                ");
                column += 1;
                if column == 6 {
                    card.push_str("*\n*       ");
                    column = 2;
                    line += 1;
                }
            }
            card.push_str(&entry.value.field(16));
            column += 1;
        }

        // A large-format card always ends on an even physical line, so an odd
        // one is padded out and continued. The original leaves the dangling
        // continuation marker behind; so does this.
        if line % 2 > 0 {
            while column != 6 {
                card.push_str("                ");
                column += 1;
            }
            card.push_str("*\n*       ");
        }

        card
    }
}

impl Value {
    fn field(&self, width: usize) -> String {
        match self {
            Value::Text(text) => pad_right(text, width),
            Value::Int(value) => pad_left(&value.to_string(), width),
            Value::Real(value) => fixed_float(*value, width),
        }
    }
}

/// A real number squeezed into `digits` characters, eLamX's way.
///
/// Transcribed from `FixedFloat`: a value that is too long is rounded, and one
/// below 1 loses its leading zero - which is the Nastran convention, and the
/// reason the function is not simply a format string.
fn fixed_float(value: f64, digits: usize) -> String {
    let plain = java_double(value);
    if plain.len() <= digits {
        return pad_left(&plain, digits);
    }

    if value < 0.0 {
        // The blanks go before the sign. eLamX leaves them behind it where the
        // digits round up to a shorter exponent (-9.9961E-10), and Nastran
        // cannot read "- 1.00-9".
        return pad_left(&format!("-{}", fixed_float(-value, digits - 1).trim_start()), digits);
    }

    if value >= 1.0 {
        // The largest value whose digits still fit: 10^(digits-1) - 1.
        let max_plain = 10f64.powi(digits as i32 - 1) - 1.0;
        // Java writes 1.0E7 and up with an exponent, which cutting off would
        // turn into another number.
        if value <= max_plain && !plain.contains('E') {
            let point = plain.find('.').expect("Java writes one");
            // 9.99... becomes 10.0..., whose last zero has no room.
            return rounded(&plain, digits - point - 1)[..digits].to_string();
        }
        return exponential(value, digits);
    }

    // Below one: fixed point without the leading zero.
    let fixed = format!("{value:.*}", digits - 1);
    let Some(fixed) = fixed.strip_prefix('0').map(str::to_string) else {
        // Rounded to 1.0.
        return fixed[..digits].to_string();
    };
    let zeros = fixed
        .chars()
        .skip(2)
        .take_while(|c| *c == '0')
        .count();
    if digits as i64 - zeros as i64 - 1 < digits as i64 + 1 - 5 || digits <= 8 && zeros > 1 {
        return exponential(value, digits);
    }
    fixed
}

/// A decimal number of at most 17 digits with fewer decimals, half of the last
/// one rounded up.
fn rounded(plain: &str, decimals: usize) -> String {
    let (whole, fraction) = plain.split_once('.').expect("has a point");
    let surplus = fraction.len() - decimals;
    let digits: u64 = format!("{whole}{fraction}").parse().expect("only digits");
    let step = 10u64.pow(surplus as u32);
    let digits = format!("{:0>1$}", (digits + step / 2) / step, decimals + 1);
    let point = digits.len() - decimals;
    format!("{}.{}", &digits[..point], &digits[point..])
}

/// With an exponent. Beside "E-06" a short field has room for one or two
/// decimals only, so there the exponent loses its leading zeros and, where that
/// is not enough, its E: Nastran reads 1.25-6 as 1.25E-6.
fn exponential(value: f64, digits: usize) -> String {
    if digits > 12 {
        let text = java_exponential_upper(value, digits - 6);
        if text.len() == digits {
            return text;
        }
    }
    let shortest = java_double(value);
    if shortest.contains('E') && shortest.len() <= digits {
        return pad_left(&shortest, digits);
    }
    for decimals in (0..=digits).rev() {
        let text = java_exponential_upper(value, decimals);
        // Neither NaN nor infinity has one, and no field a place for them.
        let Some((mantissa, exponent)) = text.split_once('E') else { break };
        let exponent: i32 = exponent.parse().expect("written as an integer");
        let point = if decimals == 0 { "." } else { "" };
        let text = format!("{mantissa}{point}{exponent:+}");
        if text.len() <= digits {
            return pad_left(&text, digits);
        }
    }
    shortest
}

pub(super) fn export(
    stack: &Stack,
    materials: &[&Material],
    options: ExportOptions,
    format: NastranFormat,
) -> String {
    let mut out = String::new();
    for (index, material) in materials.iter().enumerate() {
        out.push_str(&material_card(material, index + 1, options, format));
        out.push('\n');
    }
    out.push_str(&layer_order_comment("$"));
    out.push_str(&pcomp(stack, format));
    out.push('\n');
    out
}

fn material_card(
    material: &Material,
    number: usize,
    options: ExportOptions,
    format: NastranFormat,
) -> String {
    let number = number as i64;
    let isotropic = if options.hygrothermal {
        // With expansion in the deck, a material that expands differently along
        // and across is anisotropic whatever its stiffness says.
        is_isotropic_enough(material)
            && material.alpha_t_par == material.alpha_t_nor
            && material.beta_par == material.beta_nor
    } else {
        is_isotropic_enough(material)
    };

    let mut card = Card::new(if isotropic { "MAT1" } else { "MAT8" }, format);
    if isotropic {
        card.int(1, 2, number);
        card.real(1, 3, material.e_par);
        // Field 4 is G, which eLamX leaves empty on purpose - Nastran derives
        // it from E and NU, and the commented-out line in the original says so.
        card.real(1, 5, material.nue12);
        card.real(1, 6, material.rho);
        if options.hygrothermal {
            card.real(1, 7, material.alpha_t_par);
        }
    } else {
        card.int(1, 2, number);
        card.real(1, 3, material.e_par);
        card.real(1, 4, material.e_nor);
        card.real(1, 5, material.nue12);
        card.real(1, 6, material.g);
        if material.g13 != 0.0 {
            card.real(1, 7, material.g13);
        }
        if material.g23 != 0.0 {
            card.real(1, 8, material.g23);
        }
        card.real(1, 9, material.rho);
        if options.hygrothermal {
            card.real(2, 2, material.alpha_t_par);
            card.real(2, 3, material.alpha_t_nor);
        }
    }

    if options.strength {
        if isotropic {
            card.real(2, 2, material.r_par_ten);
            card.real(2, 3, material.r_par_com);
            card.real(2, 4, material.r_shear);
        } else {
            card.real(2, 5, material.r_par_ten);
            card.real(2, 6, material.r_par_com);
            card.real(2, 7, material.r_nor_ten);
            card.real(2, 8, material.r_nor_com);
            card.real(2, 9, material.r_shear);
        }
    }

    card.finish()
}

fn pcomp(stack: &Stack, format: NastranFormat) -> String {
    let mut card = Card::new("PCOMP", format);
    card.int(1, 2, 1);
    if stack.offset != 0.0 {
        // Z0, the underside of the stack.
        card.real(1, 3, stack.offset - stack.thickness / 2.0);
    }

    // Four fields per ply - material, thickness, angle, and the stress-output
    // flag eLamX leaves empty - starting on the card's second line.
    let mut line = 2;
    let mut column = 2;
    for layer in &stack.layers {
        if column == 10 {
            line += 1;
            column = 2;
        }
        card.int(line, column, layer.material_number as i64);
        card.real(line, column + 1, layer.thickness);
        card.real(line, column + 2, layer.angle_deg);
        column += 4;
    }

    card.finish()
}

#[cfg(test)]
mod tests {
    use super::super::tests::laminate_and_materials;
    use super::super::{export as export_deck, ExportOptions, ExportTarget};
    use super::*;

    fn deck(format: NastranFormat, options: ExportOptions) -> String {
        let (laminate, materials) = laminate_and_materials();
        export_deck(
            &laminate,
            &materials,
            ExportTarget::Nastran { format },
            options,
        )
        .unwrap()
    }

    fn parse(text: &str) -> f64 {
        let text = text.trim();
        // Nastran reads 1.25-6 as 1.25E-6.
        match text.rfind(['+', '-']).filter(|at| *at > 0 && !text.contains('E')) {
            Some(at) => format!("{}E{}", &text[..at], &text[at..]).parse().unwrap(),
            None => text.parse().unwrap(),
        }
    }

    /// Every order of magnitude with both signs, and the neighbours of the
    /// powers of ten, where rounding needs one digit more.
    #[test]
    fn every_number_can_be_read_back() {
        let mut state = 5u64;
        let mut random = |n: u64| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 20) % n
        };
        for digits in [8usize, 16] {
            for exponent in -30i32..=30 {
                for i in 0..200 {
                    let any = 1.0 + 9.0 * random(1 << 40) as f64 / (1u64 << 40) as f64;
                    let mantissa = match i % 4 {
                        0 => any,
                        1 => 10.0 - 10f64.powi(-(random(16) as i32)),
                        2 => 1.0 + 10f64.powi(-(random(16) as i32)),
                        _ => (10.0 * any).round() / 10.0,
                    };
                    let value = if random(2) == 0 { mantissa } else { -mantissa } * 10f64.powi(exponent);
                    let text = fixed_float(value, digits);
                    assert_eq!(text.len(), digits, "{value}: {text}");
                    // To the right, without a blank inside and with a point:
                    // Nastran reads anything else as another number.
                    let trimmed = text.trim_start();
                    assert!(!trimmed.contains(' ') && trimmed.contains('.'), "{value}: {text}");
                    let without_exponent = value.abs() >= 1.0 && value.abs() < 10f64.powi(digits as i32 - 2).min(1e7);
                    let tolerance = if without_exponent {
                        // Each digit of the field counts.
                        let signs = if value < 0.0 { 3 } else { 2 };
                        0.501 * 10f64.powi(exponent + signs - digits as i32) / value.abs()
                    } else if digits == 8 {
                        5.1e-3
                    } else {
                        5.1e-9
                    };
                    let error = (parse(&text) - value).abs() / value.abs();
                    assert!(error <= tolerance + 1e-14, "{value}: {text}");
                }
            }
        }
        assert_eq!(fixed_float(-9.996e-10, 8), " -1.00-9");
        assert_eq!(fixed_float(0.99999999, 8), "1.000000");
        assert_eq!(fixed_float(9.99999999, 8), "10.00000");
    }

    /// The format's own rule, checked rather than assumed: a small-field card
    /// is a name and then fields of exactly eight characters, and a card that
    /// breaks the grid is read WRONGLY by Nastran rather than rejected by it.
    /// The trailing marker is the continuation flag, which sits beyond the
    /// eight data fields.
    #[test]
    fn every_field_is_eight_characters_wide() {
        let text = deck(NastranFormat::Small, ExportOptions::default());
        for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('$')) {
            let data = line.strip_suffix('+').unwrap_or(line);
            assert_eq!(data.len() % 8, 0, "{line:?} ist kein Vielfaches von acht");
            assert!(data.len() <= 72, "{line:?} ist laenger als eine Nastran-Zeile");
        }
    }

    #[test]
    fn every_large_field_is_sixteen_characters_wide() {
        let text = deck(NastranFormat::Large, ExportOptions::default());
        for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('$')) {
            let data = line.strip_suffix('*').unwrap_or(line);
            assert_eq!((data.len() - 8) % 16, 0, "{line:?}");
            assert!(data.len() <= 72, "{line:?}");
        }
    }

    /// Any number fits its field and reads back: in a short one to four digits,
    /// or three beside a sign and an exponent of two digits.
    #[test]
    fn numbers_read_back_from_their_fields() {
        let mut state = 1u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let parse = |text: &str| -> f64 {
            let text = text.trim();
            let at = text.rfind(['+', '-']).filter(|i| *i > 0 && !text.contains('E'));
            match at {
                Some(i) => format!("{}E{}", &text[..i], &text[i..]).parse().unwrap_or_else(|_| panic!("{text:?}")),
                None => text.parse().unwrap_or_else(|_| panic!("{text:?}")),
            }
        };
        for (digits, tolerance) in [(8, 5.1e-3), (16, 1e-8)] {
            for _ in 0..100_000 {
                let sign = if next() < 0.5 { -1.0 } else { 1.0 };
                let value = sign * 10f64.powf(30.0 * next() - 15.0);
                let text = fixed_float(value, digits);
                assert_eq!(text.len(), digits, "{value}: {text:?}");
                assert!((parse(&text) - value).abs() <= value.abs() * tolerance, "{value}: {text:?}");
            }
            for value in [1e300, -1.234_567_890_123e-300, f64::MIN_POSITIVE, f64::MAX, 0.0, -0.0] {
                assert_eq!(fixed_float(value, digits).len(), digits, "{value}");
            }
        }
        assert_eq!(fixed_float(-1.2501e-6, 8), "-1.250-6");
        assert_eq!(fixed_float(4.51234567e9, 8), "4.5123+9");
        assert_eq!(fixed_float(-1.25e-6, 8), "-1.25E-6");
        assert_eq!(fixed_float(-9.9961234e-10, 8), " -1.00-9");
    }

    /// The whole small-format deck, written out.
    ///
    /// An anisotropic material becomes MAT8 and an isotropic one MAT1; the two
    /// empty fields on the MAT8 line are the transverse shear moduli these
    /// materials do not have; and the PCOMP carries five plies, two per line,
    /// because the stored three are symmetric with a middle layer and each ply
    /// takes four fields of which eLamX fills three.
    ///
    /// Read against the Java a second time rather than produced by it: the
    /// export is a GUI action there, so unlike every calculating module it
    /// cannot be run from the batch mode. What CAN be checked independently is
    /// the format itself, and the two tests above do that.
    #[test]
    fn the_deck_reads_as_nastran_expects_it() {
        let text = deck(NastranFormat::Small, ExportOptions::default());
        let expected = "\
MAT8           1141000.0  9340.0    0.35  4500.0                  1.7E-9
MAT1           2 70000.0            0.25  2.7E-9
$ Layers from bottom to top. The element normal must point along the z axis of eLamX,
$ whose first layer is the top one.
PCOMP          1                                                        +
+              1   0.125     0.0               1   0.125    45.0        +
+              2    0.25   -45.0               1   0.125    45.0        +
+              1   0.125     0.0
";
        assert_eq!(text, expected);
    }

    #[test]
    fn the_free_format_separates_its_fields_with_commas() {
        let text = deck(NastranFormat::Free, ExportOptions::default());
        assert!(text.starts_with("MAT8,1,141000.0,9340.0,0.35,4500.0,,,1.7E-9\n"), "{text}");
        assert!(text.contains("PCOMP,1\n+,1,0.125,0.0,,1,0.125,45.0\n"), "{text}");
    }

    /// Z0 is the underside, and is only written when the laminate has an
    /// offset.
    #[test]
    fn the_offset_reaches_the_pcomp() {
        let mid = deck(NastranFormat::Small, ExportOptions::default());
        assert!(mid.contains("PCOMP          1        "), "{mid}");

        let (mut laminate, materials) = laminate_and_materials();
        laminate.offset = -0.375;
        let target = ExportTarget::Nastran { format: NastranFormat::Small };
        let top = export_deck(&laminate, &materials, target, ExportOptions::default()).unwrap();
        assert!(top.contains("PCOMP          1   -0.75"), "{top}");
    }

    /// Expansion turns the aluminium's card from an eight-field MAT1 into one
    /// carrying A, and the strengths follow it.
    #[test]
    fn expansion_and_strength_reach_the_material_cards() {
        let text = deck(
            NastranFormat::Small,
            ExportOptions { hygrothermal: true, strength: true },
        );
        assert!(text.contains(" 2.3E-5"), "{text}");
        assert!(text.contains("  300.0"), "{text}");
        assert!(text.contains(" 2000.0"), "{text}");

        // Strength alone writes them as well (6c7352c).
        let strength_only = deck(
            NastranFormat::Small,
            ExportOptions { strength: true, ..Default::default() },
        );
        assert!(strength_only.contains("  300.0"), "{strength_only}");
        assert!(!strength_only.contains(" 2.3E-5"), "{strength_only}");
    }

    /// `FixedFloat` is the reason a Nastran field is readable at all, and each
    /// of its branches does something different enough to be worth stating.
    #[test]
    fn a_real_is_squeezed_into_its_field_the_way_nastran_wants() {
        // Fits as it stands, right-aligned.
        assert_eq!(fixed_float(0.35, 8), "    0.35");
        assert_eq!(fixed_float(141000.0, 8), "141000.0");
        // A value that already fits is written as it stands - the branches
        // below only run when Java's own notation is too long for the field.
        assert_eq!(fixed_float(0.125, 8), "   0.125");
        // Below one and too long: the leading zero goes, which buys a digit.
        assert_eq!(fixed_float(1.0 / 3.0, 8), ".3333333");
        // Too long above one: rounded.
        assert_eq!(fixed_float(123456.789, 8), "123456.8");
        // Java's own notation when it is shorter than the field.
        assert_eq!(fixed_float(1.7e-9, 8), "  1.7E-9");
        // Negative values lose a character to the sign.
        assert_eq!(fixed_float(-45.0, 8), "   -45.0");
        assert_eq!(fixed_float(-1.0 / 3.0, 8), "-.333333");
        // From 1E7 on Java writes an exponent, and it has to stay (f9569d9).
        assert_eq!(fixed_float(12_345_678.9, 16), "    1.23456789E7");
        assert_eq!(fixed_float(12_345_678.912_345_67, 16), "1.2345678912E+07");
        // Three digits of exponent still fit the field.
        assert_eq!(fixed_float(1.234_567_8e-105, 8).len(), 8);
    }
}
