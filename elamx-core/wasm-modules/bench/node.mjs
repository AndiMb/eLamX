// Times and memory of the modules in Node: node bench/node.mjs [fine]
// Wall time and processor time; on a busy machine only the latter means much.
import { readFile } from "node:fs/promises";
import init, { DrapingBody, draping_bodies, calculate_sandwich, sandwich_info } from "../../../web/src/modules-pkg/elamx_modules_wasm.js";

const wasm = await init({ module_or_path: await readFile(new URL("../../../web/src/modules-pkg/elamx_modules_wasm_bg.wasm", import.meta.url)) });

function measure(run, repeats) {
  const walls = [];
  const start = process.threadCpuUsage();
  for (let k = 0; k < repeats; k++) {
    const t = performance.now();
    run();
    walls.push(performance.now() - t);
  }
  const { user, system } = process.threadCpuUsage(start);
  walls.sort((a, b) => a - b);
  return { median: +walls[repeats >> 1].toFixed(2), cpu: +((user + system) / 1000 / repeats).toFixed(2) };
}

console.log("draping, ms: net, triangles, yarns, colours and figures at the usual mesh size");
for (const { id, parameters } of JSON.parse(draping_bodies())) {
  const dimensions = parameters.map((p) => p.initial);
  const body = new DrapingBody(id, dimensions);
  const spacing = JSON.parse(body.spacing_range()).initial;
  const line = {};
  for (const fabric of ["woven", "unidirectional"]) {
    const input = { body: id, dimensions, start_u: 0, start_v: 0, warp_angle: 30, weave_angle: 90, spacing, fabric, start_line: "geodesic" };
    const once = () => {
      input.warp_angle += 0.1;
      const ply = body.drape(JSON.stringify(input));
      const parts = [ply.positions, ply.normals, ply.pattern, ply.cells, ply.yarn_positions, ply.yarn_pattern, ply.yarn_start, ply.colors("shear", 45), ply.figures()];
      ply.free();
      return parts;
    };
    measure(once, 100);
    const { median, cpu } = measure(once, 100);
    line[fabric] = `${median} (cpu ${cpu})`;
  }
  body.free();
  console.log(id.padEnd(14), line);
}

console.log("sandwich, ms; memory after it, MB");
const none = { g13: 0, g23: 0, alpha_t_par: 0, alpha_t_nor: 0, beta_par: 0, beta_nor: 0 };
const puck = { "puck.p_spd": 0.3, "puck.p_spz": 0.35, "puck.a0": 0.5, "puck.lambda_min": 0.5 };
const material = { ...none, additional_values: puck, id: "m", name: "m", e_par: 140000, e_nor: 9000, nue12: 0.3, g: 4600, rho: 1.6e-9, r_par_ten: 1500, r_par_com: 900, r_nor_ten: 50, r_nor_com: 170, r_shear: 70 };
const upper = { id: "l", name: "l", symmetric: false, with_middle_layer: false, invert_z: false, offset: 0, layers: [0, 45, -45, 90].map((angle, i) => ({ id: `${i}`, name: `${i}`, material_id: "m", angle, thickness: 0.125, criterion_id: "puck" })) };
const { defaults } = JSON.parse(sandwich_info());
for (const mesh of ["coarse", "medium", ...(process.argv[2] ? ["fine"] : [])]) {
  for (const nx of [0, -50]) {
    const request = JSON.stringify({ input: { ...defaults, mesh, nx }, upper, lower: null, materials: { m: material } });
    const { median, cpu } = measure(() => calculate_sandwich(request).free(), mesh === "coarse" ? 5 : 1);
    console.log(mesh.padEnd(8), nx ? "with buckling" : "pressure only", median, `(cpu ${cpu})`, Math.round(wasm.memory.buffer.byteLength / 1048576));
  }
}
