//! Project files that are broken, hostile or merely odd: the reader must say
//! no or give a project that can be used - never panic, never hang, never hand
//! out a number that is none.

#[path = "common/random_project.rs"]
mod random;

use elamx_core::failure::{default_additional_values, default_criterion_registry, DEFAULT_ADDITIONAL_VALUES};
use elamx_core::project::naming::additional_value_to_java;
use elamx_core::project::{
    read_elamx, read_elamxb, write_elamx, ImportNotice, Project, ReadError,
};
use random::{full_project, project, Random};
use std::time::{Duration, Instant};

fn golden(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR")))
        .unwrap()
        .replace("\r\n", "\n")
}

fn json(project: &Project) -> String {
    serde_json::to_string(&serde_json::to_value(project).unwrap()).unwrap()
}

/// Whatever was accepted has to survive JSON (where a NaN becomes `null` and
/// no longer reads as a number) and a save.
fn check(project: &Project, what: &str) {
    let text = serde_json::to_string(project).unwrap();
    let back: Project = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("{what}: das Projekt überlebt JSON nicht: {e}"));
    assert_eq!(json(&back), json(project), "{what}");
    let written = write_elamx(project);
    let again = read_elamx(&written)
        .unwrap_or_else(|e| panic!("{what}: Geschriebenes ist nicht lesbar: {e}"));
    assert_eq!(write_elamx(&again), written, "{what}: der zweite Rundlauf weicht ab");
}

#[test]
fn random_projects_survive_writing_and_reading() {
    for seed in 0..300 {
        let mut original = project(seed);
        let written = write_elamx(&original);
        // What is written goes by the content, see `project::version`.
        original.version = if written.contains("<elamx version=\"2\">") { "2".into() } else { "1".into() };
        let read = read_elamx(&written).unwrap_or_else(|e| panic!("Startwert {seed}: {e}"));
        assert!(read.import_notices.is_empty(), "Startwert {seed}: {:?}", read.import_notices);
        assert_eq!(json(&read), json(&original), "Startwert {seed}");
        assert_eq!(write_elamx(&read), written, "Startwert {seed}");
    }
}

/// The projects this test writes are the ones the Java batch was run over;
/// see the golden README. `ELAMX_WRITE_TO` names the directory.
#[test]
#[ignore = "schreibt Dateien für die Gegenprobe mit eLamX (Java)"]
fn write_projects_for_the_java_batch() {
    let to = std::env::var("ELAMX_WRITE_TO").expect("ELAMX_WRITE_TO fehlt");
    for seed in 0..20 {
        std::fs::write(format!("{to}/random{seed}.elamx"), write_elamx(&project(seed))).unwrap();
    }
    std::fs::write(format!("{to}/full.elamx"), write_elamx(&full_project(1))).unwrap();
    for name in std::env::var("ELAMX_REWRITE").unwrap_or_default().split(';') {
        if !name.is_empty() {
            let text = std::fs::read_to_string(name).unwrap();
            let file = std::path::Path::new(name).file_name().unwrap().to_str().unwrap();
            let read = if name.ends_with("b") { read_elamxb(&text) } else { read_elamx(&text) };
            std::fs::write(format!("{to}/{file}.elamx"), write_elamx(&read.unwrap())).unwrap();
        }
    }
}

#[test]
fn a_file_cut_off_anywhere_is_an_error() {
    let xml = golden("reference.elamx");
    let end = xml.trim_end().len();
    let r = &mut Random::new(1);
    for _ in 0..150 {
        let mut at = r.below(end);
        while !xml.is_char_boundary(at) {
            at -= 1;
        }
        assert!(read_elamx(&xml[..at]).is_err(), "bei {at}");
    }
}

/// Random damage of the kinds a broken disk, a merge conflict or a careless
/// script leaves behind.
#[test]
fn damaged_files_are_refused_or_usable() {
    let sources = [golden("reference.elamx"), write_elamx(&project(7)), golden("reduced.elamxb")];
    let odd = [
        "NaN", "Infinity", "-Infinity", "1e999", "", " ", "-1", "0", "1e308", "-0.0", "abc",
        "9999999999999999999", "0x10", "1,5", "true",
    ];
    let mut accepted = 0;
    let started = Instant::now();
    for seed in 0..1500 {
        let r = &mut Random::new(seed);
        let reduced = seed % 5 == 4;
        let source = if reduced { &sources[2] } else { &sources[r.below(2)] };
        let mut lines: Vec<String> = source.lines().map(str::to_string).collect();
        for _ in 0..1 + r.below(3) {
            let i = r.below(lines.len());
            match r.below(6) {
                0 => {
                    lines.remove(i);
                }
                1 => {
                    let line = lines[i].clone();
                    lines.insert(r.below(lines.len()), line);
                }
                2 => {
                    let j = r.below(lines.len());
                    lines.swap(i, j);
                }
                3 => {
                    // Another value for whatever stands there.
                    let line = &lines[i];
                    if let (Some(a), Some(b)) = (line.find('>'), line.rfind("</")) {
                        if a < b {
                            lines[i] = format!("{}{}{}", &line[..=a], r.pick(&odd), &line[b..]);
                        }
                    }
                }
                4 => {
                    // One character changed.
                    let mut chars: Vec<char> = lines[i].chars().collect();
                    if !chars.is_empty() {
                        let at = r.below(chars.len());
                        chars[at] = r.pick(&['<', '>', '&', '"', 'x', '9', '\u{1}', 'ü']);
                        lines[i] = chars.into_iter().collect();
                    }
                }
                _ => lines[i] = format!("<fremd a=\"1\"><tief>{}</tief></fremd>", r.pick(&odd)),
            }
            if lines.is_empty() {
                break;
            }
        }
        let text = lines.join("\n");
        let read = if reduced { read_elamxb(&text) } else { read_elamx(&text) };
        if let Ok(project) = read {
            accepted += 1;
            check(&project, &format!("Startwert {seed}"));
        }
    }
    assert!(accepted > 100, "nur {accepted} Dateien angenommen: die Beschädigungen sind zu grob");
    assert!(started.elapsed() < Duration::from_secs(60), "{:?}", started.elapsed());
}

#[test]
fn numbers_that_are_none_are_refused() {
    let xml = golden("reference.elamx");
    for text in ["NaN", "Infinity", "-Infinity", "inf", "1e999"] {
        for tag in ["Epar", "thickness", "n_x", "length", "RParTen", "epsilon_crit"] {
            let start = xml.find(&format!("<{tag}>")).unwrap() + tag.len() + 2;
            let end = start + xml[start..].find('<').unwrap();
            let bad = format!("{}{text}{}", &xml[..start], &xml[end..]);
            assert!(
                matches!(read_elamx(&bad), Err(ReadError::NotANumber { .. })),
                "<{tag}>{text}"
            );
        }
    }
}

/// A comment in the middle of a value leaves two pieces of text.
#[test]
fn a_comment_inside_a_value_does_not_cut_it() {
    let xml = golden("reference.elamx").replacen(
        "<thickness>0.125</thickness>",
        "<thickness>0.1<!-- zwei Teile -->25</thickness>",
        1,
    );
    assert_eq!(read_elamx(&xml).unwrap().laminates[0].laminate.layers[0].thickness, 0.125);
}

const MATERIAL: &str = "<Epar>1</Epar><Enor>1</Enor><nue12>0.3</nue12><G>1</G><rho>0</rho>";

fn file(materials: &str, laminates: &str, rest: &str) -> String {
    format!(
        "<elamx version=\"1\"><laminates>{laminates}</laminates><materials>{materials}</materials>{rest}</elamx>"
    )
}

fn laminate(id: &str, name: &str, layers: &str) -> String {
    format!("<laminate uuid=\"{id}\" name=\"{name}\">{layers}</laminate>")
}

/// The notices but the one that [`MATERIAL`] is short of parameters.
fn others(project: &Project) -> Vec<ImportNotice> {
    let short = |n: &&ImportNotice| !matches!(n, ImportNotice::MissingParameters { .. });
    project.import_notices.iter().filter(short).cloned().collect()
}

const LAYER: &str = "<layer uuid=\"l\" name=\"L\"><thickness>1</thickness><angle>0</angle><material>m</material></layer>";

#[test]
fn ids_that_are_missing_or_taken() {
    let one = format!("<material uuid=\"m\" name=\"A\">{MATERIAL}</material>");
    let other = one.replace("<Epar>1<", "<Epar>2<");

    // The same material twice is one; two different ones are ambiguous.
    let twice = read_elamx(&file(&format!("{one}{one}"), &laminate("a", "A", LAYER), "")).unwrap();
    assert_eq!(twice.materials.len(), 1);
    assert_eq!(
        read_elamx(&file(&format!("{one}{other}"), "", "")).unwrap_err(),
        ReadError::DuplicateId { kind: "Material", id: "m".into() }
    );

    // Two laminates of one id: both stay, the second under a new one.
    let both = format!("{}{}", laminate("a", "A", LAYER), laminate("a", "B", &LAYER.repeat(2)));
    let read = read_elamx(&file(&one, &both, "")).unwrap();
    assert_eq!(read.laminates[0].laminate.id, "a");
    assert_ne!(read.laminates[1].laminate.id, "a");
    let layers = &read.laminates[1].laminate.layers;
    assert_ne!(layers[0].id, layers[1].id);
    assert_eq!(others(&read), [ImportNotice::DuplicateLaminateId { laminate: "B".into() }]);

    // None at all: each gets one of its own.
    let nameless = format!("<material name=\"A\">{MATERIAL}</material>").repeat(2);
    let read = read_elamx(&file(&nameless, &laminate("", "A", ""), "")).unwrap();
    assert_eq!(read.materials.len(), 2);
    assert_ne!(read.materials[0].id, read.materials[1].id);
    assert!(!read.laminates[0].laminate.id.is_empty());
}

/// Unknown sections and modules come back byte for byte; an unknown field
/// inside something this crate reads is kept too (`keep_unknown.rs`) and
/// reported, once.
#[test]
fn foreign_elements_are_kept_and_reported() {
    let one = format!("<material uuid=\"m\" name=\"A\">{MATERIAL}</material>");
    let section = "<kommendes a='1'><!-- bleibt --><teil name=\"S\"><![CDATA[a<b]]> c &amp; d</teil></kommendes>";
    let module = "<neu>\n  <calculation>x</calculation>\n</neu>";
    let buckling = golden("reference.elamx");
    let start = buckling.find("<buckling ").unwrap();
    let end = start + buckling[start..].find("</buckling>").unwrap();
    let known = format!("{}<kommt_neu>1</kommt_neu></buckling>", &buckling[start..end]);

    let xml = file(
        &one,
        &laminate("a", "A", &format!("{LAYER}{module}{known}{known}")),
        &format!("{section}<x:fern xmlns:x=\"urn:x\"><x:t/></x:fern>"),
    );
    let read = read_elamx(&xml).unwrap();
    assert_eq!(read.unsupported_sections[0].xml, section);
    assert_eq!(read.laminates[0].unsupported_modules[0].xml, module);
    assert_eq!(
        others(&read),
        [ImportNotice::KeptElement { parent: "buckling".into(), element: "kommt_neu".into() }]
    );
    check(&read, "fremde Elemente");

    // A prefix declared on the root is still declared once the section stands
    // alone.
    let prefixed = "<elamx xmlns:p=\"urn:p\"><p:teil p:a=\"1\"><p:x/></p:teil></elamx>";
    let read = read_elamx(prefixed).unwrap();
    assert!(read.unsupported_sections[0].xml.contains("xmlns:p=\"urn:p\""));
    check(&read, "Namensraum");
}

#[test]
fn second_sections_count_as_in_elamx() {
    let one = format!("<material uuid=\"m\" name=\"A\">{MATERIAL}</material>");
    let more = format!(
        "<materials><material uuid=\"n\" name=\"B\">{MATERIAL}</material></materials><laminates>{}</laminates>",
        laminate("b", "B", "")
    );
    let read = read_elamx(&file(&one, &laminate("a", "A", ""), &more)).unwrap();
    assert_eq!(read.materials.len(), 2);
    assert_eq!(read.laminates.len(), 2);
}

/// Deep, wide and long documents: an answer in bounded time, and no stack
/// overflow, which nothing could catch.
#[test]
fn huge_documents_take_bounded_time() {
    let started = Instant::now();
    for depth in [63, 64, 65, 100_000] {
        let deep = format!("<elamx>{}{}</elamx>", "<a>".repeat(depth), "</a>".repeat(depth));
        assert_eq!(read_elamx(&deep).is_ok(), depth <= 63, "{depth}");
    }

    // 60 000 layers over 2 000 materials, in 200 laminates.
    let materials: String =
        (0..2000).map(|i| format!("<material uuid=\"m{i}\" name=\"A\">{MATERIAL}</material>")).collect();
    let laminates: String = (0..200)
        .map(|l| {
            let layers: String = (0..300)
                .map(|i| {
                    LAYER
                        .replace("uuid=\"l\"", &format!("uuid=\"{l}-{i}\""))
                        .replace(">m<", &format!(">m{}<", (l * 300 + i) % 2000))
                })
                .collect();
            laminate(&format!("a{l}"), "A", &layers)
        })
        .collect();
    let read = read_elamx(&file(&materials, &laminates, "")).unwrap();
    assert_eq!(read.laminates.len(), 200);
    assert_eq!(read_elamx(&write_elamx(&read)).unwrap().materials.len(), 2000);

    // One value of ten million characters, and one attribute.
    let long = "9".repeat(10_000_000);
    let one = format!("<material uuid=\"m\" name=\"A\">{}</material>", MATERIAL.replace(">1<", &format!(">{long}<")));
    assert!(read_elamx(&file(&one, "", "")).is_err());
    let named = format!("<material uuid=\"m\" name=\"{long}\">{MATERIAL}</material>");
    assert_eq!(read_elamx(&file(&named, "", "")).unwrap().materials[0].name.len(), long.len());

    assert!(started.elapsed() < Duration::from_secs(30), "{:?}", started.elapsed());
}

/// Entity bombs and external entities need a DTD, and there is none here.
#[test]
fn a_document_type_is_refused() {
    let bomb = "<!DOCTYPE elamx [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;\">]><elamx>&b;</elamx>";
    assert!(matches!(read_elamx(bomb), Err(ReadError::Xml(_))));
    assert!(matches!(read_elamxb(bomb), Err(ReadError::Xml(_))));
}

/// What the web app sends to be saved is JSON, and JSON can say anything.
#[test]
fn keys_that_are_no_element_names_do_not_spoil_the_file() {
    let mut project = project(3);
    project.materials[0].additional_values.insert("a b<".into(), 1.0);
    project.materials[0].notes.insert("".into(), "x".into());
    project.laminates[0].laminate.name = "Null\u{0}Zeichen".into();
    let read = read_elamx(&write_elamx(&project)).unwrap();
    assert_eq!(read.laminates[0].laminate.name, "NullZeichen");
}

/// The reduced input as eLamX 3.3 reads it (bd8e500, b43e1ae, f319d85).
#[test]
fn the_reduced_input_reads_the_new_fields_and_refuses_gaps() {
    let xml = "<elamx version=\"1\">
      <material name=\"M\"><Epar>1e5</Epar><Enor>1e4</Enor><nue12>0.3</nue12><G>5e3</G><rho>0</rho>
        <alphaTPar>1e-6</alphaTPar><alphaTNor>3e-5</alphaTNor><betaPar>0.1</betaPar><betaNor>0.2</betaNor>
        <thickness>0.25</thickness><tippfehler>1</tippfehler></material>
      <laminate name=\"L\"><layer name=\"1\"><angle>0</angle><material>M</material></layer>
        <loadcase name=\"A\"><n_x>1</n_x><n_y>0</n_y><n_xy>0</n_xy><m_x>0</m_x><m_y>0</m_y><m_xy>0</m_xy>
          <deltaT>-100</deltaT><deltaH>0.01</deltaH><keepHygrothermalConstant>true</keepHygrothermalConstant></loadcase>
        <calculation name=\"C\"><loadcase>A</loadcase></calculation>
        <buckling name=\"B\"><loadcase>A</loadcase><length>1</length><width>1</width><bcx>0</bcx><bcy>0</bcy><n>4</n><ansatz>legendre</ansatz></buckling>
        <lastplyfailure name=\"F\"><loadcase>A</loadcase><degradationFactor>0.1</degradationFactor><epsilon_crit>0.003</epsilon_crit></lastplyfailure>
      </laminate></elamx>";
    let read = read_elamxb(xml).unwrap();
    assert_eq!(read.materials[0].alpha_t_nor, 3e-5);
    assert_eq!(read.materials[0].beta_par, 0.1);
    let entry = &read.laminates[0];
    assert!(entry.calculations[0].keep_hygrothermal_constant);
    let lpf = &entry.last_ply_failures[0].input;
    assert_eq!((lpf.loads.delta_t, lpf.loads.delta_h), (-100.0, 0.01));
    assert!(lpf.keep_hygrothermal_constant);
    assert_eq!(entry.bucklings[0].input.ansatz, elamx_core::plate::Ansatz::Legendre);
    assert_eq!(
        read.import_notices,
        [ImportNotice::IgnoredElement { parent: "material".into(), element: "tippfehler".into() }]
    );

    for gone in [
        "<rho>0</rho>", "<thickness>0.25</thickness>", "<angle>0</angle>", "<m_y>0</m_y>",
        "<length>1</length>", "<n>4</n>", "<epsilon_crit>0.003</epsilon_crit>",
    ] {
        let result = read_elamxb(&xml.replacen(gone, "", 1));
        assert!(matches!(result, Err(ReadError::Missing { .. })), "ohne {gone}: {result:?}");
    }
    assert!(read_elamxb(&xml.replace(">true<", ">ja<")).is_err());
}

/// What eLamX 3.3 writes that its predecessors did not, by name: a rename on
/// either side would otherwise survive a round trip through this crate alone.
#[test]
fn the_names_are_those_of_elamx() {
    let written = (0..40).map(|seed| write_elamx(&project(seed))).collect::<String>();
    for element in [
        "<ansatz>LEGENDRE</ansatz>",
        "<stiffenerLoad>true</stiffenerLoad>",
        "<keepHygrothermalConstant>true</keepHygrothermalConstant>",
        "<Rho_micromechmodel>",
        "<useStrain0>",
        "<epsilon_x>",
        "<deltat>",
        "<source>Datenblatt &lt;A&gt; &amp; B</source>",
        "<source>Zeile 1&#10;Zeile 2</source>",
    ] {
        assert!(written.contains(element), "{element}");
    }
}

/// eLamX moved this class in 3.3 (0fac04c). Files keep the old name; the new
/// one is understood as well.
#[test]
fn a_moved_class_is_read_under_both_names() {
    let xml = (0..40)
        .map(|seed| write_elamx(&project(seed)))
        .find(|xml| xml.contains("de.elamx.clt.optimization.MinimalReserveFactorImplementation"))
        .expect("ein Projekt mit Optimierung");
    let moved = xml.replace(
        "de.elamx.clt.optimization.MinimalReserveFactorImplementation",
        "de.elamx.clt.reservefactor.MinimalReserveFactorImplementation",
    );
    assert_eq!(json(&read_elamx(&moved).unwrap()), json(&read_elamx(&xml).unwrap()));
}

/// eLamX gives a new material every parameter at its default and reads over it
/// what the file has. A project from before a criterion existed opens the same
/// way here, and the user is told.
#[test]
fn missing_parameters_get_the_defaults_of_elamx() {
    let material = |name: &str, extra: &str| {
        format!(
            r#"<material class="de.elamx.laminate.DefaultMaterial" name="{name}" uuid="{name}"><Epar>141000.0</Epar><Enor>9340.0</Enor><nue12>0.35</nue12><G>4500.0</G><rho>1.7E-9</rho><RParTen>2000.0</RParTen><RParCom>1200.0</RParCom><RNorTen>50.0</RNorTen><RNorCom>150.0</RNorCom><RShear>70.0</RShear>{extra}</material>"#
        )
    };
    let complete: String = DEFAULT_ADDITIONAL_VALUES
        .iter()
        .map(|(key, value)| {
            let tag = additional_value_to_java(key).unwrap();
            format!("<{tag}>{value}</{tag}>")
        })
        .collect();
    let pspd = additional_value_to_java("puck.p_spd").unwrap();
    // What eLamX itself does not read either is nothing to tell the user about.
    let larc = additional_value_to_java("ansys_larc03.g1c").unwrap();
    let without = |tag: &str| {
        let start = complete.find(&format!("<{tag}>")).unwrap();
        let end = complete.find(&format!("</{tag}>")).unwrap() + tag.len() + 3;
        format!("{}{}", &complete[..start], &complete[end..])
    };
    let xml = format!(
        r#"<elamx version="1"><materials>{}{}{}{}{}</materials></elamx>"#,
        material("old", &format!("<{pspd}>0.27</{pspd}>")),
        material("complete", &complete),
        material("older", &format!("<{pspd}>0.25</{pspd}>")),
        material("puck", &without(pspd)),
        material("larc", &without(larc)),
    );
    let project = read_elamx(&xml).unwrap();
    let mut expected = default_additional_values();
    expected.insert("puck.p_spd".to_string(), 0.27);
    assert_eq!(project.materials[0].additional_values, expected);
    for i in [1, 3, 4] {
        assert_eq!(project.materials[i].additional_values, default_additional_values());
    }

    let [ImportNotice::MissingParameters { materials, criteria }, ImportNotice::MissingParameters { materials: puck, criteria: only_puck }] =
        project.import_notices.as_slice()
    else {
        panic!("{:?}", project.import_notices)
    };
    assert_eq!(materials, &["old", "older"]);
    assert!(criteria.contains(&"puck".to_string()) && criteria.contains(&"rotem".to_string()), "{criteria:?}");
    let registry = default_criterion_registry();
    assert!(criteria.iter().all(|id| registry.contains_key(id)), "{criteria:?}");
    assert_eq!((puck.as_slice(), only_puck.as_slice()), (&["puck".to_string()][..], &["puck".to_string()][..]));

    // Saved once, the file is complete.
    let again = read_elamx(&write_elamx(&project)).unwrap();
    assert_eq!(again.import_notices, []);
    assert_eq!(again.materials, project.materials);
}
