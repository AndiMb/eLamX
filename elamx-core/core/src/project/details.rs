//! `<boltedjoint>`, `<bondedjoint>`, `<profile>` and what `<cutout>` holds of
//! the notched strength.
//! Reference: eLamX2/{Joints_UI,Profile_UI,...}/...LoadSaveHook.java and
//! QuantityStorage.java
//!
//! Every value is optional: without its element it is at its default, one that
//! can be missing has none. An element with a value nothing can be calculated
//! with is an error, as in eLamX.

use roxmltree::Node;

use super::read::{attr, child, count, optional_number, read_all, text, ReadError, Result};
use super::write::{escape, num, tag};
use super::{NamedBoltedJoint, NamedBondedJoint, NamedCouponTest, NamedProfile};
use crate::detail::bolted_joint::{BoltedJointInput, BoltedPartner, Fastener, DEFAULT_PLATE};
use crate::detail::bonded_joint::{BondedJointInput, LapType};
use crate::detail::coupon::{self, CouponInput};
use crate::detail::notch::{NotchInput, NotchMethod};
use crate::detail::profile::{ProfileInput, ProfileShape};
use crate::detail::DetailError;
use crate::model::{Material, StrengthOrigin};

/// Reads the values of one element.
struct Reader<'a, 'c> {
    node: Node<'a, 'a>,
    context: &'c str,
}

impl Reader<'_, '_> {
    fn number(&self, tag: &str, default: f64) -> Result<f64> {
        Ok(self.optional(tag)?.unwrap_or(default))
    }

    fn optional(&self, tag: &str) -> Result<Option<f64>> {
        optional_number(self.node, tag, self.context)
    }

    fn count(&self, tag: &str, default: usize) -> Result<usize> {
        if text(self.node, tag).is_none() {
            return Ok(default);
        }
        count(self.node, tag, self.context)
    }

    /// The names are eLamX's constants, which it compares without case.
    fn code<T: Copy>(&self, tag: &str, all: &[T], code: fn(T) -> &'static str, default: T) -> Result<T> {
        let Some(text) = text(self.node, tag) else { return Ok(default) };
        all.iter().copied().find(|value| code(*value).eq_ignore_ascii_case(&text)).ok_or_else(|| ReadError::Unknown {
            context: format!("{}, <{tag}>", self.context),
            value: text.into_owned(),
        })
    }

    /// The laminate an element refers to, `None` for the same one.
    fn laminate(&self, tag: &str) -> Option<String> {
        let uuid = attr(child(self.node, tag)?, "uuid")?.trim();
        (!uuid.is_empty()).then(|| uuid.to_string())
    }

    fn checked(&self, check: std::result::Result<(), DetailError>) -> Result<()> {
        match check {
            Err(DetailError::Value { field }) => Err(ReadError::NotAllowed {
                context: format!("{}, <{field}>", self.context),
                text: text(self.node, &field).unwrap_or_default().into_owned(),
            }),
            _ => Ok(()),
        }
    }
}

pub(super) fn read_notch(node: Node, context: &str) -> Result<NotchInput> {
    // Most files have none of it.
    let value = |tag: &str| -> Result<Option<f64>> {
        let Some(value) = optional_number(node, tag, context)? else { return Ok(None) };
        if value > 0.0 {
            Ok(Some(value))
        } else {
            Err(ReadError::NotAllowed { context: format!("{context}, <{tag}>"), text: value.to_string() })
        }
    };
    Ok(NotchInput {
        strength0: value("notch_strength0")?,
        distance: value("notch_distance")?,
        width: value("notch_width")?,
        method: Reader { node, context }.code("notch_method", &NotchMethod::ALL, NotchMethod::code, NotchMethod::default())?,
    })
}

pub(super) fn write_notch(input: &NotchInput, out: &mut String) {
    optional(out, "notch_strength0", input.strength0);
    optional(out, "notch_distance", input.distance);
    optional(out, "notch_width", input.width);
    if input.method != NotchMethod::default() {
        tag(out, 16, "notch_method", input.method.code());
    }
}

pub(super) fn read_bolted_joint(node: Node, parent: &str) -> Result<NamedBoltedJoint> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let context = format!("{parent}, Bolzenverbindung '{name}'");
    let r = Reader { node, context: &context };
    let d = BoltedJointInput::default();
    let plate = (r.optional("partner_e")?, r.optional("partner_t")?);
    let input = BoltedJointInput {
        load: r.optional("load")?,
        diameter: r.number("diameter", d.diameter)?,
        pitch_width: r.number("pitch_width", d.pitch_width)?,
        edge_distance: r.number("edge_distance", d.edge_distance)?,
        pitch_length: r.number("pitch_length", d.pitch_length)?,
        // Its Young's modulus is what makes the second part a plate.
        partner: match (plate, r.laminate("partner")) {
            ((Some(e), t), _) => BoltedPartner::Plate { e, t: t.unwrap_or(DEFAULT_PLATE.1) },
            (_, Some(uuid)) => BoltedPartner::Laminate { uuid },
            (_, None) => BoltedPartner::Same,
        },
        bolt_e: r.number("bolt_e", d.bolt_e)?,
        allow_bolt_shear: r.optional("allow_bolt_shear")?,
        allow_tension: r.optional("allow_tension")?,
        allow_bearing: r.optional("allow_bearing")?,
        allow_shearout: r.optional("allow_shearout")?,
        relief_c: r.number("relief_c", d.relief_c)?,
        bolts: r.count("bolts", d.bolts)?,
        shear_planes: r.count("shear_planes", d.shear_planes)?,
        fastener: r.code("fastener", &Fastener::ALL, Fastener::code, d.fastener)?,
    };
    r.checked(input.check_values())?;
    Ok(NamedBoltedJoint { name, input, unknown: Default::default() })
}

pub(super) fn write_bolted_joint(joint: &NamedBoltedJoint, out: &mut String) {
    let i = &joint.input;
    open(out, "boltedjoint", &joint.name);
    optional(out, "load", i.load);
    tag(out, 16, "diameter", &num(i.diameter));
    tag(out, 16, "pitch_width", &num(i.pitch_width));
    tag(out, 16, "edge_distance", &num(i.edge_distance));
    tag(out, 16, "pitch_length", &num(i.pitch_length));
    if let BoltedPartner::Plate { e, t } = i.partner {
        tag(out, 16, "partner_e", &num(e));
        tag(out, 16, "partner_t", &num(t));
    }
    tag(out, 16, "bolt_e", &num(i.bolt_e));
    optional(out, "allow_bolt_shear", i.allow_bolt_shear);
    optional(out, "allow_tension", i.allow_tension);
    optional(out, "allow_bearing", i.allow_bearing);
    optional(out, "allow_shearout", i.allow_shearout);
    tag(out, 16, "relief_c", &num(i.relief_c));
    laminate(out, "partner", i.partner_uuid());
    tag(out, 16, "bolts", &i.bolts.to_string());
    tag(out, 16, "shear_planes", &i.shear_planes.to_string());
    tag(out, 16, "fastener", i.fastener.code());
    close(out, "boltedjoint");
}

pub(super) fn read_bonded_joint(node: Node, parent: &str) -> Result<NamedBondedJoint> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let context = format!("{parent}, Klebverbindung '{name}'");
    let r = Reader { node, context: &context };
    let d = BondedJointInput::default();
    let input = BondedJointInput {
        joint_type: r.code("joint_type", &LapType::ALL, LapType::code, d.joint_type)?,
        load: r.optional("load")?,
        overlap: r.number("overlap", d.overlap)?,
        bond_thickness: r.number("bond_thickness", d.bond_thickness)?,
        adhesive_e: r.optional("adhesive_e")?,
        adhesive_g: r.optional("adhesive_g")?,
        allow_shear: r.optional("allow_shear")?,
        allow_peel: r.optional("allow_peel")?,
        partner: r.laminate("partner"),
    };
    r.checked(input.check_values())?;
    Ok(NamedBondedJoint { name, input, unknown: Default::default() })
}

pub(super) fn write_bonded_joint(joint: &NamedBondedJoint, out: &mut String) {
    let i = &joint.input;
    open(out, "bondedjoint", &joint.name);
    tag(out, 16, "joint_type", i.joint_type.code());
    optional(out, "load", i.load);
    tag(out, 16, "overlap", &num(i.overlap));
    tag(out, 16, "bond_thickness", &num(i.bond_thickness));
    optional(out, "adhesive_e", i.adhesive_e);
    optional(out, "adhesive_g", i.adhesive_g);
    optional(out, "allow_shear", i.allow_shear);
    optional(out, "allow_peel", i.allow_peel);
    // Also when a single lap does not use it, so that switching back finds it.
    laminate(out, "partner", i.partner.as_deref());
    close(out, "bondedjoint");
}

pub(super) fn read_profile(node: Node, parent: &str) -> Result<NamedProfile> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let context = format!("{parent}, Profil '{name}'");
    let r = Reader { node, context: &context };
    let d = ProfileInput::default();
    let input = ProfileInput {
        shape: r.code("shape", &ProfileShape::ALL, ProfileShape::code, d.shape)?,
        web_height: r.number("web_height", d.web_height)?,
        flange_width_top: r.number("flange_width_top", d.flange_width_top)?,
        flange_width_bottom: r.number("flange_width_bottom", d.flange_width_bottom)?,
        length: r.number("length", d.length)?,
        fixity: r.number("fixity", d.fixity)?,
        force_n: r.number("force_n", d.force_n)?,
        moment_y: r.number("moment_y", d.moment_y)?,
        moment_z: r.number("moment_z", d.moment_z)?,
        torque: r.number("torque", d.torque)?,
        flange: r.laminate("flange"),
    };
    r.checked(input.check_values())?;
    Ok(NamedProfile { name, input, unknown: Default::default() })
}

pub(super) fn write_profile(profile: &NamedProfile, out: &mut String) {
    let i = &profile.input;
    open(out, "profile", &profile.name);
    tag(out, 16, "shape", i.shape.code());
    for (name, value) in [
        ("web_height", i.web_height),
        ("flange_width_top", i.flange_width_top),
        ("flange_width_bottom", i.flange_width_bottom),
        ("length", i.length),
        ("fixity", i.fixity),
        ("force_n", i.force_n),
        ("moment_y", i.moment_y),
        ("moment_z", i.moment_z),
        ("torque", i.torque),
    ] {
        tag(out, 16, name, &num(value));
    }
    laminate(out, "flange", i.flange.as_deref());
    close(out, "profile");
}

fn open(out: &mut String, element: &str, name: &str) {
    out.push_str(&format!("            <{element} name=\"{}\">\n", escape(name)));
}

fn close(out: &mut String, element: &str) {
    out.push_str(&format!("            </{element}>\n"));
}

fn optional(out: &mut String, name: &str, value: Option<f64>) {
    if let Some(value) = value {
        tag(out, 16, name, &num(value));
    }
}

fn laminate(out: &mut String, name: &str, uuid: Option<&str>) {
    if let Some(uuid) = uuid {
        // With an end tag, so that what others put inside keeps its place.
        out.push_str(&format!("                <{name} uuid=\"{}\"></{name}>\n", escape(uuid)));
    }
}

/// Set where the list stands as typed, because it cannot be read.
pub(super) const AS_TYPED: &str = "astyped";

/// `<coupontests>` of the project. A list that cannot be read stays as it is,
/// the evaluation says what is wrong with it.
pub(super) fn read_coupon_tests(root: Node) -> Result<Vec<NamedCouponTest>> {
    read_all(root, "coupontests", "coupontest", |node| {
        let values = text(node, "values").unwrap_or_default();
        Ok(NamedCouponTest {
            name: attr(node, "name").unwrap_or_default().to_string(),
            input: CouponInput {
                values: if node.has_attribute(AS_TYPED) { values.into_owned() } else { coupon::from_file(&values) },
                unit: attr(node, "unit").unwrap_or("MPa").to_string(),
                modified_cv: attr(node, "modifiedcv").is_some_and(|v| v.eq_ignore_ascii_case("true")),
                decimal: None,
            },
            unknown: Default::default(),
        })
    })
}

pub(super) fn write_coupon_test(test: &NamedCouponTest, out: &mut String) {
    let CouponInput { unit, modified_cv, .. } = &test.input;
    let (values, as_typed) = coupon::to_file(&test.input);
    let as_typed = if as_typed { format!(" {AS_TYPED}=\"true\"") } else { String::new() };
    let name = escape(&test.name);
    out.push_str(&format!("        <coupontest name=\"{name}\" unit=\"{}\" modifiedcv=\"{modified_cv}\"{as_typed}>\n", escape(unit)));
    tag(out, 12, "values", &escape(&values));
    out.push_str("        </coupontest>\n");
}

/// The strengths a value can come from tests for, and how eLamX names them.
const STRENGTHS: [(&str, &str); 8] = [
    ("r_par_ten", "RParTen"),
    ("r_par_com", "RParCom"),
    ("r_nor_ten", "RNorTen"),
    ("r_nor_com", "RNorCom"),
    ("r_shear", "RShear"),
    ("r13", "de.elamx.laminate.Interlaminar.r13"),
    ("r23", "de.elamx.laminate.Interlaminar.r23"),
    ("r33t", "de.elamx.laminate.Interlaminar.r33t"),
];

/// `source="RShear: Shear test, B 129.290 MPa x 0.8, n = 18; …"` and `basis`
/// alike. Attributes, because older web versions cannot open elements with a
/// text they do not know.
pub(super) fn read_origins(node: Node, material: &Material) -> Vec<StrengthOrigin> {
    let mut origins: Vec<StrengthOrigin> = Vec::new();
    for (basis, list) in [(false, attr(node, "source")), (true, attr(node, "basis"))] {
        for part in list.unwrap_or_default().split("; ").filter(|part| !part.is_empty()) {
            let known = STRENGTHS.iter().find_map(|(name, java)| Some((*name, part.strip_prefix(java)?.strip_prefix(": ")?)));
            let (strength, text) = known.unwrap_or(("", part));
            let same = |origin: &StrengthOrigin| basis && origin.strength == strength && origin.basis.is_empty();
            let index = match origins.iter().position(same) {
                Some(index) => index,
                None => {
                    let value = material.strength(strength).unwrap_or(0.0);
                    origins.push(StrengthOrigin { strength: strength.into(), value, source: String::new(), basis: String::new() });
                    origins.len() - 1
                }
            };
            let slot = &mut origins[index];
            *if basis { &mut slot.basis } else { &mut slot.source } = text.to_string();
        }
    }
    origins
}

/// The attributes of what still holds, each with a space before it.
pub(super) fn origin_attributes(material: &Material) -> String {
    let list = |text: fn(&StrengthOrigin) -> &String| {
        let part = |origin: &StrengthOrigin| match STRENGTHS.iter().find(|(name, _)| *name == origin.strength) {
            Some((_, java)) => format!("{java}: {}", text(origin)),
            None => text(origin).clone(),
        };
        material.valid_origins().filter(|origin| !text(origin).is_empty()).map(part).collect::<Vec<_>>().join("; ")
    };
    let mut attributes = String::new();
    for (name, value) in [("source", list(|origin| &origin.source)), ("basis", list(|origin| &origin.basis))] {
        if !value.is_empty() {
            attributes.push_str(&format!(" {name}=\"{}\"", escape(&value)));
        }
    }
    attributes
}
