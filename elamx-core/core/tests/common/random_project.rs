//! A small random generator and random projects, for the robustness tests.
//! Seeded, so a failure names the seed that reproduces it.

#![allow(dead_code)] // each test target uses a different part of this.

use elamx_core::clt::{LastPlyFailureInput, Loads, PressureVesselInput, RadiusType, Strains};
use elamx_core::cutout::{CutoutGeometry, CutoutInput};
use elamx_core::detail::bolted_joint::{BoltedJointInput, BoltedPartner, Fastener};
use elamx_core::detail::coupon::CouponInput;
use elamx_core::detail::bonded_joint::{BondedJointInput, LapType};
use elamx_core::detail::interlaminar::TransverseForces;
use elamx_core::detail::notch::{NotchInput, NotchMethod};
use elamx_core::detail::profile::{ProfileInput, ProfileShape};
use elamx_core::micromechanics::{self, Fibre, MatrixMaterial, MicroMechanics, Model};
use elamx_core::model::{Laminate, Layer, Material};
use elamx_core::optimization::{Constraint, OptimizationInput};
use elamx_core::plate::{
    Ansatz, BoundaryCondition, BucklingInput, DMatrixKind, DeformationInput, NamedLoad, Stiffener,
    StiffenerDirection, StiffenerGeometry, VibrationInput,
};
use elamx_core::project::*;
use elamx_core::sandwich::{EdgeSupport, SandwichInput, SandwichMesh, SandwichStructure};
use elamx_core::spring_in::{SpringInInput, SpringInModel};

/// SplitMix64. With `full` every choice of "may be there" falls on yes.
pub struct Random {
    state: u64,
    full: bool,
}

impl Random {
    pub fn new(seed: u64) -> Self {
        Random { state: seed, full: false }
    }

    /// How many of something: up to `most`, and all of them with `full`.
    pub fn some(&mut self, most: usize) -> usize {
        let n = self.below(most + 1);
        if self.full { most } else { n }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    pub fn yes(&mut self) -> bool {
        let yes = self.next() & 1 == 1;
        yes || self.full
    }

    pub fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// Names a person or another program might give, the awkward ones included.
const NAMES: [&str; 8] = [
    "Laminat 1",
    "Größe & Co. <2>",
    "\"zitiert\" 'einfach'",
    "",
    "  Rand  ",
    "Zeile\nzwei\tTab",
    "日本語 😀",
    "]]> <!-- x -->",
];

const CRITERIA: [&str; 4] = ["puck", "tsai_wu", "max_stress", "hashin"];

fn uuid(r: &mut Random) -> String {
    let (a, b) = (r.next(), r.next());
    format!("{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}", a >> 32, a & 0xffff, b >> 52, b & 0xfff, (b >> 8) & 0xffff_ffff_ffff)
}

pub fn material(r: &mut Random, id: String) -> Material {
    let mut m = Material::new(
        id,
        r.pick(&NAMES),
        r.between(20_000.0, 250_000.0),
        r.between(2_000.0, 15_000.0),
        r.between(0.1, 0.4),
        r.between(1_000.0, 8_000.0),
        r.between(1e-9, 3e-9),
    );
    if r.yes() {
        m.g13 = m.g;
        m.g23 = m.g * 0.6;
    }
    m.alpha_t_par = r.between(-1e-6, 1e-5);
    m.alpha_t_nor = r.between(1e-5, 5e-5);
    m.beta_par = r.between(0.0, 0.01);
    m.beta_nor = r.between(0.1, 0.5);
    m.r_par_ten = r.between(500.0, 3000.0);
    m.r_par_com = r.between(500.0, 2000.0);
    m.r_nor_ten = r.between(20.0, 100.0);
    m.r_nor_com = r.between(100.0, 300.0);
    m.r_shear = r.between(40.0, 150.0);
    m.additional_values = elamx_core::failure::default_additional_values();
    if r.yes() {
        m.notes.insert("source".into(), r.pick(&["Datenblatt <A> & B", "Zeile 1\nZeile 2"]).into());
        m.notes.insert("basis".into(), "mean".into());
        m.notes.insert("condition".into(), "70 °F (21 °C), dry".into());
    }
    m
}

fn loads(r: &mut Random) -> Loads {
    Loads {
        n_x: r.between(-500.0, 500.0),
        n_y: r.between(-200.0, 200.0),
        n_xy: r.between(-100.0, 100.0),
        m_x: r.between(-10.0, 10.0),
        m_y: r.between(-10.0, 10.0),
        m_xy: r.between(-5.0, 5.0),
        delta_t: if r.yes() { r.between(-150.0, 100.0) } else { 0.0 },
        delta_h: if r.yes() { r.between(0.0, 0.01) } else { 0.0 },
        ..Default::default()
    }
}

fn strains(r: &mut Random) -> Strains {
    Strains {
        epsilon_x: r.between(-1e-3, 1e-3),
        epsilon_y: r.between(-1e-3, 1e-3),
        gamma_xy: r.between(-1e-3, 1e-3),
        kappa_x: r.between(-1e-4, 1e-4),
        kappa_y: r.between(-1e-4, 1e-4),
        kappa_xy: r.between(-1e-4, 1e-4),
    }
}

fn stiffeners(r: &mut Random) -> Vec<Stiffener> {
    (0..r.some(2))
        .map(|i| Stiffener {
            name: r.pick(&NAMES).to_string(),
            direction: r.pick(&[StiffenerDirection::X, StiffenerDirection::Y]),
            position: 100.0 + 50.0 * i as f64,
            geometry: match r.below(3) {
                0 => StiffenerGeometry::Direct {
                    e: 70_000.0,
                    i: r.between(10.0, 5000.0),
                    g: 26_000.0,
                    j: r.between(1.0, 100.0),
                    a: r.between(5.0, 80.0),
                    rho: 2.7e-9,
                },
                1 => StiffenerGeometry::IProfile { w1: 20.0, t1: 2.0, e: 7e4, g: 2.6e4, rho: 2.7e-9 },
                _ => StiffenerGeometry::TProfile {
                    w1: 20.0,
                    t1: 2.0,
                    w2: 15.0,
                    t2: 1.5,
                    e: 7e4,
                    g: 2.6e4,
                    rho: 2.7e-9,
                },
            },
        })
        .collect()
}

fn ansatz(r: &mut Random) -> Ansatz {
    if r.yes() { Ansatz::Legendre } else { Ansatz::Beam }
}

fn buckling(r: &mut Random) -> BucklingInput {
    BucklingInput {
        length: r.between(200.0, 800.0),
        width: r.between(200.0, 800.0),
        n_x: r.between(-2.0, 1.0),
        n_y: r.between(-2.0, 1.0),
        n_xy: r.between(-1.0, 1.0),
        bc_x: r.pick(&BoundaryCondition::ALL),
        bc_y: r.pick(&BoundaryCondition::ALL),
        m: 2 + r.below(5),
        n: 2 + r.below(5),
        d_matrix: r.pick(&DMatrixKind::ALL),
        stiffeners: stiffeners(r),
        ansatz: ansatz(r),
        stiffeners_carry_load: r.yes(),
    }
}

fn deformation(r: &mut Random) -> DeformationInput {
    let mut loads = vec![NamedLoad::surface(r.pick(&NAMES), r.between(0.001, 0.1))];
    if r.yes() {
        loads.push(NamedLoad::point("F", 100.0, 80.0, r.between(-10.0, 10.0)));
    }
    DeformationInput {
        length: r.between(200.0, 800.0),
        width: r.between(200.0, 800.0),
        bc_x: r.pick(&BoundaryCondition::ALL),
        bc_y: r.pick(&BoundaryCondition::ALL),
        m: 2 + r.below(5),
        n: 2 + r.below(5),
        d_matrix: r.pick(&DMatrixKind::ALL),
        loads,
        stiffeners: stiffeners(r),
        ansatz: ansatz(r),
        max_displacement_z: r.between(0.0, 5.0),
    }
}

fn pressure_vessel(r: &mut Random) -> PressureVesselInput {
    PressureVesselInput {
        pressure: r.between(0.1, 20.0),
        radius: r.between(50.0, 1000.0),
        radius_type: r.pick(&[RadiusType::Inner, RadiusType::Mean, RadiusType::Outer]),
        ..Default::default()
    }
}

/// More than a vessel has.
fn tube(r: &mut Random) -> PressureVesselInput {
    PressureVesselInput {
        axial_force: r.pick(&[0.0, -1500.5]),
        bending_moment: r.pick(&[0.0, 2.0e6]),
        torque: r.pick(&[0.0, -3.0e5]),
        length: r.yes().then(|| r.between(10.0, 1e4)),
        end_caps: false,
        ..pressure_vessel(r)
    }
}

/// A project with some of everything the format knows.
pub fn project(seed: u64) -> Project {
    build(&mut Random::new(seed))
}

/// Every module and every optional field at once, none at its default.
pub fn full_project(seed: u64) -> Project {
    build(&mut Random { state: seed, full: true })
}

fn build(r: &mut Random) -> Project {
    let fibre = Fibre {
        id: uuid(r),
        name: "Faser".into(),
        e_par: 230_000.0,
        e_nor: r.between(5_000.0, 80_000.0),
        nue12: 0.25,
        g: r.between(5_000.0, 30_000.0),
        g13: 0.0,
        g23: 0.0,
        rho: 1.8e-9,
        alpha_t_par: -5e-7,
        alpha_t_nor: 1e-5,
        beta_par: 0.0,
        beta_nor: 0.0,
    };
    let matrix = MatrixMaterial {
        id: uuid(r),
        name: "Harz".into(),
        e: r.between(2_000.0, 5_000.0),
        nue: 0.35,
        rho: 1.2e-9,
        alpha: 5e-5,
        beta: 0.3,
    };
    let mut materials: Vec<Material> = (0..1 + r.below(3))
        .map(|_| {
            let id = uuid(r);
            material(r, id)
        })
        .collect();
    let id = uuid(r);
    let mut micro = material(r, id);
    micro.micro = Some(MicroMechanics {
        fibre_id: fibre.id.clone(),
        matrix_id: matrix.id.clone(),
        phi: r.between(0.2, 0.7),
        rho_model: r.pick(&Model::ALL),
        e_par_model: r.pick(&Model::ALL),
        e_nor_model: r.pick(&Model::ALL),
        nue12_model: r.pick(&Model::ALL),
        g_model: r.pick(&Model::ALL),
    });
    materials.push(micro);
    let (fibres, matrices) = (vec![fibre], vec![matrix]);
    micromechanics::resolve(&mut materials, &fibres, &matrices).unwrap();

    let laminates: Vec<ProjectLaminate> = (0..1 + r.below(3))
        .map(|l| {
            let mut laminate = Laminate::new(uuid(r), format!("{} {l}", r.pick(&NAMES)));
            laminate.symmetric = r.yes();
            laminate.with_middle_layer = r.yes();
            laminate.invert_z = r.yes();
            laminate.offset = if r.yes() { r.between(-2.0, 2.0) } else { 0.0 };
            for i in 0..2 + r.below(8) {
                let material_id = materials[r.below(materials.len())].id.clone();
                let mut layer = Layer::new(
                    uuid(r),
                    format!("Lage {i}"),
                    material_id,
                    r.pick(&[0.0, 45.0, -45.0, 90.0, 17.25]),
                    r.between(0.1, 0.3),
                );
                layer.criterion_id = Some(r.pick(&CRITERIA).to_string());
                layer.criterion_level = r.pick(&[1.0, 0.6]);
                for _ in 0..r.below(4) {
                    layer.extra_criteria.push(r.pick(&CRITERIA).to_string());
                }
                if r.yes() && !layer.extra_criteria.is_empty() {
                    layer.extra_levels = vec![0.75; layer.extra_criteria.len()];
                }
                laminate.layers.push(layer);
            }
            ProjectLaminate {
                laminate,
                calculations: (0..r.some(2))
                    .map(|i| NamedCalculation {
unknown: Default::default(),
                        name: format!("B{i}"),
                        loads: loads(r),
                        strains: strains(r),
                        use_strain: std::array::from_fn(|_| r.below(4) == 0 || r.full),
                        keep_hygrothermal_constant: r.yes(),
                        transverse: TransverseForces { q_x: r.pick(&[0.0, 12.5]), q_y: r.pick(&[0.0, -3.0]) },
                    })
                    .collect(),
                bucklings: (0..r.some(1))
                    .map(|i| NamedBuckling { unknown: Default::default(),name: format!("Beulen {i}"), input: buckling(r) })
                    .collect(),
                last_ply_failures: (0..r.some(1))
                    .map(|i| NamedLastPlyFailure {
unknown: Default::default(),
                        name: format!("LPF {i}"),
                        input: LastPlyFailureInput {
                            loads: loads(r),
                            degradation_factor: 1e-3,
                            epsilon_crit: 0.003,
                            j_a: r.between(0.5, 1.0),
                            degrade_all_on_fibre_failure: r.yes(),
                            keep_hygrothermal_constant: r.yes(),
                        },
                    })
                    .collect(),
                pressure_vessels: (0..r.some(2))
                    .map(|i| NamedPressureVessel { unknown: Default::default(),name: "Tank".into(), input: if i == 1 { tube(r) } else { pressure_vessel(r) } })
                    .collect(),
                deformations: (0..r.some(1))
                    .map(|_| NamedDeformation { unknown: Default::default(),name: "Verformung".into(), input: deformation(r) })
                    .collect(),
                vibrations: (0..r.some(1))
                    .map(|_| NamedVibration {
unknown: Default::default(),
                        name: "Schwingung".into(),
                        input: VibrationInput {
                            m: 2 + r.below(5),
                            n: 2 + r.below(5),
                            bc_x: r.pick(&BoundaryCondition::ALL),
                            stiffeners: stiffeners(r),
                            ansatz: ansatz(r),
                            ..Default::default()
                        },
                    })
                    .collect(),
                spring_ins: (0..r.some(1))
                    .map(|_| NamedSpringIn {
unknown: Default::default(),
                        name: "Spring-In".into(),
                        input: SpringInInput {
                            model: if r.yes() {
                                SpringInModel::SimpleRadford
                            } else {
                                SpringInModel::EnhancedRadford {
                                    eps_circumferential: r.between(-0.01, 0.0),
                                    eps_thickness: r.between(-0.02, 0.0),
                                }
                            },
                            angle: r.between(10.0, 170.0),
                            zero_deg_as_circum_dir: r.yes(),
                            opening_moment: r.pick(&[0.0, 100.0]),
                            ..Default::default()
                        },
                    })
                    .collect(),
                cutouts: (0..r.some(1))
                    .map(|_| {
                        let (a, b) = (r.between(1.0, 20.0), r.between(1.0, 20.0));
                        NamedCutout {
unknown: Default::default(),
                            name: "Loch".into(),
                            input: CutoutInput {
                                geometry: r.pick(&[
                                    CutoutGeometry::Circular { a },
                                    CutoutGeometry::Elliptical { a, b },
                                    CutoutGeometry::Square { a, terms: 5 },
                                    CutoutGeometry::Rectangular { a, b, terms: 7 },
                                ]),
                                n_x: r.between(-100.0, 100.0),
                                n_y: r.between(-100.0, 100.0),
                                n_xy: r.between(-100.0, 100.0),
                                m_x: r.between(-10.0, 10.0),
                                m_y: r.between(-10.0, 10.0),
                                m_xy: r.between(-10.0, 10.0),
                                values: 1 + r.below(800),
                                notch: NotchInput {
                                    strength0: optional(r),
                                    method: r.pick(&NotchMethod::ALL),
                                    distance: optional(r),
                                    width: optional(r),
                                },
                            },
                        }
                    })
                    .collect(),
                bolted_joints: (0..r.some(1)).map(|_| bolted_joint(r)).collect(),
                bonded_joints: (0..r.some(1)).map(|_| bonded_joint(r)).collect(),
                profiles: (0..r.some(1)).map(|_| profile(r)).collect(),
                unsupported_modules: Vec::new(),
            }
        })
        .collect();

    let optimizations: Vec<_> = (0..r.some(1))
        .map(|_| {
            let constraints = vec![
                Constraint::Clt {
                    loads: loads(r),
                    strains: strains(r),
                    use_strain: std::array::from_fn(|_| r.below(4) == 0 || r.full),
                    keep_hygrothermal_constant: r.yes(),
                    transverse: TransverseForces { q_x: r.pick(&[0.0, 12.5]), q_y: r.pick(&[0.0, -3.0]) },
                },
                Constraint::Buckling { input: buckling(r) },
                Constraint::Deformation { input: deformation(r) },
                Constraint::PressureVessel { input: pressure_vessel(r) },
                Constraint::Tube { input: tube(r) },
            ];
            NamedOptimization {
unknown: Default::default(),
                name: r.pick(&NAMES).to_string(),
                optimizer: r.pick(&["sequential", "genetic", "exhaustive", "todoroki"]).to_string(),
                angle_type: 0,
                input: OptimizationInput {
                    angles: vec![0.0, 45.0, -45.0, 90.0],
                    thickness: 0.125,
                    material_id: materials[0].id.clone(),
                    criterion_id: "puck".into(),
                    constraints,
                    symmetric: r.yes(),
                    ..Default::default()
                },
            }
        })
        .collect();

    // Only what eLamX has no place for needs the extension.
    let extended = laminates.iter().any(|l| l.laminate.layers.iter().any(|layer| layer.extra_criteria.len() > 1))
        || optimizations.iter().any(|o| {
            o.input.constraints.iter().any(|c| matches!(c, Constraint::Clt { transverse, .. } if !transverse.is_zero()))
        });
    let sandwiches = (0..r.some(2))
        .map(|_| NamedSandwich {
            name: r.pick(&NAMES).into(),
            input: SandwichPanel {
                upper_laminate: laminates.first().map(|l: &ProjectLaminate| l.laminate.id.clone()),
                lower_laminate: r.yes().then(|| uuid(r)),
                mirrored: r.next() & 1 == 1,
                values: SandwichInput {
                    structure: r.pick(&[SandwichStructure::Plate, SandwichStructure::Bending]),
                    mesh: r.pick(&[SandwichMesh::Coarse, SandwichMesh::Medium, SandwichMesh::Fine]),
                    edges: std::array::from_fn(|_| {
                        r.pick(&[EdgeSupport::Free, EdgeSupport::Simple, EdgeSupport::Clamped])
                    }),
                    length: r.between(100.0, 1000.0),
                    core_thickness: r.between(5.0, 50.0),
                    nx: r.between(-100.0, 100.0),
                    ..Default::default()
                },
            },
            unknown: Default::default(),
        })
        .collect();

    Project {
        version: "1".into(),
        web_extension: extended.then(WebExtension::new),
        sandwiches,
        materials,
        fibres,
        matrices,
        laminates,
        optimizations,
        coupon_tests: (0..r.some(2)).map(|_| coupon_test(r)).collect(),
        ..Default::default()
    }
}

fn optional(r: &mut Random) -> Option<f64> {
    r.yes().then(|| r.between(0.1, 5000.0))
}

fn other_laminate(r: &mut Random) -> Option<String> {
    r.yes().then(|| format!("anderes {}", r.below(100)))
}

fn bolted_joint(r: &mut Random) -> NamedBoltedJoint {
    let partner = match r.below(3) {
        0 => BoltedPartner::Same,
        1 => BoltedPartner::Laminate { uuid: "x & \"y\"".into() },
        _ => BoltedPartner::Plate { e: r.between(1.0, 2e5), t: r.between(0.1, 10.0) },
    };
    let input = BoltedJointInput {
        load: r.yes().then(|| r.between(-1e4, 1e4)),
        diameter: r.between(1.0, 10.0),
        pitch_width: r.between(1.0, 50.0),
        edge_distance: r.between(1.0, 50.0),
        pitch_length: r.between(1.0, 50.0),
        partner,
        bolt_e: r.between(1e4, 2e5),
        allow_bolt_shear: optional(r),
        allow_tension: optional(r),
        allow_bearing: optional(r),
        allow_shearout: optional(r),
        relief_c: r.between(0.0, 1.0),
        bolts: 1 + r.below(10),
        shear_planes: 1 + r.below(2),
        fastener: r.pick(&Fastener::ALL),
    };
    NamedBoltedJoint { name: "Bolzen <1>".into(), input, unknown: Default::default() }
}

fn bonded_joint(r: &mut Random) -> NamedBondedJoint {
    let input = BondedJointInput {
        joint_type: r.pick(&LapType::ALL),
        load: r.yes().then(|| r.between(-1e3, 1e3)),
        overlap: r.between(1.0, 100.0),
        bond_thickness: r.between(0.01, 5.0),
        adhesive_e: optional(r),
        adhesive_g: optional(r),
        allow_shear: optional(r),
        allow_peel: optional(r),
        partner: other_laminate(r),
    };
    NamedBondedJoint { name: "Klebung".into(), input, unknown: Default::default() }
}

fn profile(r: &mut Random) -> NamedProfile {
    let input = ProfileInput {
        shape: r.pick(&ProfileShape::ALL),
        web_height: r.between(1.0, 100.0),
        flange_width_top: r.between(1.0, 100.0),
        flange_width_bottom: r.between(1.0, 100.0),
        length: r.between(1.0, 5000.0),
        fixity: r.between(0.2, 4.0),
        force_n: r.between(-1e5, 1e5),
        moment_y: r.between(-1e5, 1e5),
        moment_z: r.between(-1e5, 1e5),
        torque: r.between(-1e5, 1e5),
        flange: other_laminate(r),
    };
    NamedProfile { name: "Profil".into(), input, unknown: Default::default() }
}

fn coupon_test(r: &mut Random) -> NamedCouponTest {
    let values: Vec<String> = (0..r.below(8)).map(|_| format!("{:?}", 1.0 + r.below(100_000) as f64 / 100.0)).collect();
    NamedCouponTest {
        name: r.pick(&NAMES).to_string(),
        input: CouponInput { values: values.join(" "), unit: r.pick(&["MPa", "ksi", "N/mm²"]).to_string(), modified_cv: r.yes(), decimal: None },
        unknown: Default::default(),
    }
}
