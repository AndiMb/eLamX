// The calculations the benchmarks time, each as the app would ask for it: a
// 16-ply carbon/epoxy laminate and the module's usual settings.

const material = {
  id: "mat", name: "UD", e_par: 141000, e_nor: 9340, nue12: 0.35, g: 4500, g13: 4500, g23: 3000, rho: 1.7e-9,
  alpha_t_par: -3e-7, alpha_t_nor: 3e-5, beta_par: 0, beta_nor: 0,
  r_par_ten: 2000, r_par_com: 1200, r_nor_ten: 50, r_nor_com: 150, r_shear: 70, 
  additional_values: { "puck.p_spd": 0.3, "puck.p_spz": 0.35, "puck.a0": 0.5, "puck.lambda_min": 0.5 },
};
const materials = { mat: material };

const laminate = (criterion = "puck", angles = [45, -45, 0, 90, 0, 45, -45, 90], symmetric = true) => ({
  id: "lam", name: "bench", symmetric, with_middle_layer: false, invert_z: false, offset: 0,
  layers: angles.map((angle, i) => ({
    id: `l${i}`, name: `${angle}`, angle, thickness: 0.125, material_id: "mat", criterion_id: criterion,
  })),
});

const loads = (n) => ({
  n_x: 0, n_y: 0, n_xy: 0, m_x: 0, m_y: 0, m_xy: 0, delta_t: 0, delta_h: 0,
  nt_x: 0, nt_y: 0, nt_xy: 0, mt_x: 0, mt_y: 0, mt_xy: 0, ...n,
});
const strains = { epsilon_x: 0, epsilon_y: 0, gamma_xy: 0, kappa_x: 0, kappa_y: 0, kappa_xy: 0 };

// The version before eLamX 3.3 ignores `ansatz` and `shapes`: beam functions
// with 10 terms were its default, polynomials with 20 are today's.
const plate = (terms, ansatz, extra = {}) => ({
  length: 500, width: 400, bc_x: "SS", bc_y: "CC", m: terms, n: terms, d_matrix: "standard", stiffeners: [], ansatz, ...extra,
});
const buckling = (terms, ansatz, extra) => plate(terms, ansatz, { n_x: -100, n_y: -20, n_xy: 30, ...extra });

const constraint = {
  clt: { kind: "clt", loads: loads({ n_x: 900, n_xy: 200 }) },
  buckling: (terms, ansatz) => ({ kind: "buckling", input: buckling(terms, ansatz, { n_x: -20, n_y: -5, n_xy: 5 }) }),
};
const search = (optimizer, constraints, extra = {}) => ({
  materials,
  optimizer,
  budget: 100000000,
  genetic: { parents: 60, children: 60, max_generations: 60, restart_after_unchanged: 400, delta_max_layers: 0, mutation_probability: 0.3, shift_probability: 0.2, seed: 1, ...extra.genetic },
  input: {
    material_id: "mat", criterion_id: "puck", thickness: 0.125, angles: [0, 45, -45, 90], symmetric: true,
    max_layers: 60, constraints, n_candidates: 1,
  },
});

/** `live`: recalculated while typing, so it must be quick; the others report
 *  their progress and can be stopped. */
export const cases = [
  { name: "laminate, 16 plies", fn: "compute_clt", live: true, request: { laminate: laminate(), materials, loads: loads({ n_x: 400, n_xy: 100, m_x: 20, delta_t: -100 }), strains, use_strain: Array(6).fill(false) } },
  { name: "angle sweep, 5°", fn: "compute_angle_sweep", live: true, extra: [5], request: { laminate: laminate(), materials } },
  { name: "last ply failure", fn: "compute_last_ply_failure", live: true, request: { laminate: laminate(), materials, input: { loads: loads({ n_x: 400, n_xy: 100 }), degradation_factor: 1e-6, epsilon_crit: 0.003, j_a: 1, degrade_all_on_fibre_failure: true } } },
  { name: "buckling, beam 10×10", fn: "compute_buckling", live: true, request: { laminate: laminate(), materials, input: buckling(10, "beam"), shapes: 10 } },
  { name: "buckling, Legendre 12×12", fn: "compute_buckling", live: true, request: { laminate: laminate(), materials, input: buckling(12, "legendre"), shapes: 10 } },
  { name: "buckling, Legendre 20×20", fn: "compute_buckling", live: true, request: { laminate: laminate(), materials, input: buckling(20, "legendre"), shapes: 10 } },
  { name: "buckling, Legendre 20×20, SS-SC", fn: "compute_buckling", live: true, request: { laminate: laminate(), materials, input: buckling(20, "legendre", { bc_y: "SC" }), shapes: 10 } },
  { name: "buckling, accuracy", fn: "compute_buckling_accuracy", request: { laminate: laminate(), materials, input: buckling(20, "legendre"), critical_factor: 1 } },
  { name: "buckling, accuracy, SS-SC", fn: "compute_buckling_accuracy", request: { laminate: laminate(), materials, input: buckling(20, "legendre", { bc_y: "SC" }), critical_factor: 1 } },
  { name: "vibration, Legendre 20×20", fn: "compute_vibration", live: true, request: { laminate: laminate(), materials, input: plate(20, "legendre"), shapes: 10 } },
  { name: "deformation, Legendre 20×20", fn: "compute_deformation", live: true, request: { laminate: laminate(), materials, input: plate(20, "legendre", { loads: [{ kind: "Surface", name: "q", force: 0.01 }] }) } },
  { name: "cutout, circle", fn: "compute_cutout", live: true, request: { laminate: laminate(), materials, input: { geometry: { shape: "circular", a: 10 }, n_x: 100, n_y: 0, n_xy: 0, m_x: 0, m_y: 0, m_xy: 0, values: 360 } } },
  { name: "cutout, rectangle", fn: "compute_cutout", live: true, request: { laminate: laminate(), materials, input: { geometry: { shape: "rectangular", a: 20, b: 10, terms: 4 }, n_x: 100, n_y: 0, n_xy: 0, m_x: 0, m_y: 0, m_xy: 0, values: 360 } } },
  { name: "pressure vessel", fn: "compute_pressure_vessel", live: true, request: { laminate: laminate(), materials, input: { pressure: 1, radius: 500, radius_type: "Mean" } } },
  { name: "carpet plot", fn: "compute_carpet_plot", live: true, request: { material, value: "ex" } },
  { name: "failure body, material", fn: "compute_failure_envelope", live: true, request: { material, criterion_id: "puck", quality: 1 } },
  { name: "failure body, laminate 40×80", fn: "compute_laminate_envelope", live: true, request: { laminate: laminate(), materials, input: { kind: "first_ply", alpha_steps: 40, beta_steps: 80 } } },
  { name: "failure body, laminate final 40×80", fn: "compute_laminate_envelope", live: false, request: { laminate: laminate(), materials, input: { kind: "final", alpha_steps: 40, beta_steps: 80 } } },
  { name: "sequential, buckling beam 10×10", fn: "optimize", live: false, request: search("sequential", [constraint.clt, constraint.buckling(10, "beam")]) },
  { name: "branch and bound, buckling beam 10×10", fn: "optimize", live: false, request: search("exhaustive", [constraint.buckling(10, "beam")]) },
  { name: "genetic, laminate loads", fn: "optimize", live: false, request: search("genetic", [constraint.clt]) },
  { name: "genetic, buckling Legendre 20×20", fn: "optimize", live: false, request: search("genetic", [constraint.buckling(20, "legendre")], { genetic: { max_generations: 10 } }) },
];

const median = (values) => values.sort((a, b) => a - b)[values.length >> 1];

/** Median and least milliseconds of one case - the least is what a machine busy
 *  with other things disturbs least - and the size of its answer. A first call
 *  over two seconds stays the only one. */
export function time(core, { fn, request, extra = [] }, budget = 400) {
  const json = JSON.stringify(request);
  const run = () => {
    const start = performance.now();
    const text = core[fn](json, ...extra);
    JSON.parse(text);
    return [performance.now() - start, text.length];
  };
  const [first, bytes] = run();
  if (first > 2000) return { first, ms: first, least: first, bytes };
  const times = [];
  for (let spent = 0; times.length < 5 || (spent < budget && times.length < 200); spent += times.at(-1)) times.push(run()[0]);
  return { first, ms: median(times), least: times[0], bytes };
}
