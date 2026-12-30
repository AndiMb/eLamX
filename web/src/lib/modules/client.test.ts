// The modules' client with a faked worker, and the real module in this thread.
import { drapingKind } from "../../store/analyses/draping";
import { defaultSandwichInput } from "../../store/analyses/sandwich";
import { afterEach, describe, expect, it, vi } from "vitest";
import { defaultMaterial } from "../constants";
import type { DrapingInput } from "../generated/DrapingInput";
import type { SandwichRequest } from "../generated/SandwichRequest";
import { ModuleCancelled, ModulesClient, type ModuleWorker } from "./client";
import { ModuleError, type ModuleRequest, type ModuleResponse } from "./protocol";

class FakeWorker implements ModuleWorker {
  onmessage: ((event: MessageEvent<ModuleResponse>) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readonly posted: ModuleRequest[] = [];
  terminated = false;

  postMessage(message: ModuleRequest) {
    this.posted.push(message);
  }

  terminate() {
    this.terminated = true;
  }

  answer(message: ModuleResponse) {
    this.onmessage?.({ data: message } as MessageEvent<ModuleResponse>);
  }
}

function fakeClient() {
  const workers: FakeWorker[] = [];
  const client = new ModulesClient({
    idleMs: 1000,
    createWorker: () => {
      workers.push(new FakeWorker());
      return workers[workers.length - 1];
    },
  });
  return { client, workers };
}

const input = (start_u: number): DrapingInput => ({
  body: "hemisphere",
  dimensions: [100],
  start_u,
  start_v: 0,
  warp_angle: 0,
  weave_angle: 90,
  spacing: 8,
  fabric: "woven",
  start_line: "geodesic",
});
const colors = { quantity: "shear" as const, limit: 45 };

afterEach(() => {
  vi.useRealTimers();
});

describe("the modules' client", () => {
  it("replaces a waiting call for the same slot and answers both callers", async () => {
    const { client, workers } = fakeClient();
    expect(client.alive).toBe(false);
    const first = client.call("drape", [input(0), colors, "fine"], { slot: "A" });
    const second = client.call("drape", [input(0.1), colors, "fine"], { slot: "A" });
    const other = client.call("drape", [input(0.5), colors, "fine"], { slot: "B" });
    const third = client.call("drape", [input(0.2), colors, "fine"], { slot: "A" });
    const [worker] = workers;
    expect(worker.posted).toHaveLength(1);
    worker.answer({ type: "done", id: 1, value: "first" });
    expect(worker.posted[1].args[0]).toEqual(input(0.2));
    worker.answer({ type: "done", id: 2, value: "third" });
    worker.answer({ type: "done", id: 3, value: "other" });
    expect(await Promise.all([first, second, other, third])).toEqual(["first", "third", "other", "third"]);
    expect(worker.posted).toHaveLength(3);
  });

  it("ends the worker to cancel a running call and goes on with a new one", async () => {
    const { client, workers } = fakeClient();
    const progress: number[] = [];
    const running = client.run("sandwich", [{} as SandwichRequest], { onProgress: (done) => progress.push(done) });
    const waiting = client.run("bodies", []);
    const next = client.run("sandwichInfo", []);
    workers[0].answer({ type: "progress", id: 1, done: 0.25 });
    waiting.cancel();
    running.cancel();
    running.cancel();
    await expect(running.promise).rejects.toBeInstanceOf(ModuleCancelled);
    await expect(waiting.promise).rejects.toBeInstanceOf(ModuleCancelled);
    expect(progress).toEqual([0.25]);
    expect(workers[0].terminated).toBe(true);
    expect(workers[1].posted.map((m) => m.fn)).toEqual(["sandwichInfo"]);
    // Too late: this worker has been ended
    workers[0].answer({ type: "done", id: 3, value: "wrong" });
    workers[1].answer({ type: "done", id: 3, value: "right" });
    expect(await next.promise).toBe("right");
  });

  it("passes reasons on and replaces a worker that failed internally", async () => {
    const { client, workers } = fakeClient();
    const refused = client.call("bodies", []);
    const failed = client.call("bodies", []);
    const lost = client.call("bodies", []);
    workers[0].answer({ type: "error", id: 1, error: { code: "value", field: "radius" }, message: "" });
    await expect(refused).rejects.toMatchObject({ reason: { code: "value", field: "radius" } });
    expect(workers).toHaveLength(1);
    workers[0].answer({ type: "error", id: 2, error: null, message: "unreachable" });
    await expect(failed).rejects.toMatchObject({ reason: null, message: "unreachable" });
    expect(workers[0].terminated).toBe(true);
    workers[1].onerror?.(new Event("error"));
    await expect(lost).rejects.toBeInstanceOf(ModuleError);
  });

  it("ends an idle worker", async () => {
    vi.useFakeTimers();
    const { client, workers } = fakeClient();
    const answer = client.call("bodies", []);
    workers[0].answer({ type: "done", id: 1, value: [] });
    await answer;
    vi.advanceTimersByTime(999);
    expect(client.alive).toBe(true);
    vi.advanceTimersByTime(1);
    expect(client.alive).toBe(false);
  });
});

describe("the module itself", () => {
  const client = new ModulesClient({ createWorker: () => null });

  it("drapes every body it offers", async () => {
    for (const { id, parameters } of await client.call("bodies", [])) {
      const dimensions = parameters.map((p) => p.initial);
      const body = await client.call("body", [id, dimensions]);
      expect(body.positions).toBeInstanceOf(Float32Array);
      expect(body.indices.length).toBe(6 * 48 * 48);
      const net = { ...input(0.1), body: id, dimensions, spacing: 0 };
      const drawn = await client.call("drape", [net, colors, "fine"]);
      expect(drawn.spacing).toBe(drawn.range.initial);
      const coarse = await client.call("drape", [net, colors, "coarse"]);
      expect(coarse.spacing).toBe(Math.min(drawn.range.maximum, 2 * drawn.spacing));
      expect(coarse.figures.cells).toBeLessThan(drawn.figures.cells);
      const corners = drawn.cells.length;
      expect([drawn.positions, drawn.normals, drawn.colors].map((a) => a.length)).toEqual(Array(3).fill(3 * corners));
      expect(drawn.pattern.length).toBe(2 * corners);
      expect(drawn.yarnPositions.length).toBe(6 * drawn.yarnStart.length);
      expect(drawn.figures.coverage).toBeGreaterThan(0.9);
    }
  });

  it("answers questions about a net", async () => {
    const cell = await client.call("cell", [input(0), 5, "fine"]);
    expect(cell).not.toBeNull();
    const [x, y] = cell!.pattern_point;
    expect(await client.call("cellAt", [input(0), x, y, "fine"])).toEqual(cell);
    expect(await client.call("cellAt", [input(0), 1e6, 0, "fine"])).toBeNull();
    expect(await client.call("cell", [input(0), 1e6, "fine"])).toBeNull();
    expect(await client.call("cellNear", [input(0), ...cell!.coordinates, "fine"])).toEqual(cell);
    const orange = await client.call("colors", [input(0), { quantity: "shear", limit: 0 }, "fine"]);
    expect(orange[0]).toBeGreaterThan(orange[2]);
    const raw = await client.call("drapingRaw", [input(0)]);
    expect(raw).toMatchObject({ format: "elamx-raw/1", method: "draping" });
    for (const q of raw.quantities) expect(q.values.length).toBe(q.axes.reduce((n, a) => n * a.labels.length, 1));
  });

  it("takes the nearest mesh size a body allows", async () => {
    const { spacing, range } = await client.call("drape", [{ ...input(0), spacing: 0.001 }, colors, "fine"]);
    expect(spacing).toBe(range.minimum);
  });

  it("starts a draping and a sandwich as the core does", async () => {
    const bodies = await client.call("bodies", []);
    for (const { body, dimensions } of drapingKind.defaultInput!().variants) {
      expect(dimensions).toEqual(bodies.find((b) => b.id === body)!.parameters.map((p) => p.initial));
    }
    expect(defaultSandwichInput()).toEqual((await client.call("sandwichInfo", [])).defaults);
  });

  it("names the number that is not possible", async () => {
    const wrong = { ...input(0), weave_angle: 1 };
    await expect(client.call("drape", [wrong, colors, "fine"])).rejects.toMatchObject({ reason: { code: "value", field: "weave_angle" } });
    await expect(client.call("body", ["hemisphere", [-1]])).rejects.toMatchObject({ reason: { code: "value", field: "radius" } });
    await expect(client.call("body", ["torus" as "plane", [1]])).rejects.toMatchObject({ reason: { code: "request" } });
  });

  it("calculates a sandwich and hands out its raw data", async () => {
    const { defaults, ranges, templates } = await client.call("sandwichInfo", []);
    expect(Object.keys(defaults)).toEqual(expect.arrayContaining(Object.keys(ranges)));
    const honeycomb = templates.find((t) => t.id === "aluminium_honeycomb")!.values;
    const material = { ...defaultMaterial(), id: "m" };
    const request = {
      input: { ...defaults, ...honeycomb, mesh: "coarse", nx: -10 },
      upper: {
        id: "l", name: "l", symmetric: false, with_middle_layer: false, invert_z: false, offset: 0,
        layers: [0, 90].map((angle) => ({ id: `${angle}`, name: "", angle, thickness: 0.25, material_id: "m", criterion_id: "puck", extra_criteria: [] })),
      },
      lower: null,
      materials: { m: material },
    } as unknown as SandwichRequest;
    const progress: number[] = [];
    const result = await client.call("sandwich", [request], { onProgress: (done) => progress.push(done) });
    expect(progress.length).toBeGreaterThan(10);
    const points = result.x.length * result.y.length;
    for (const field of result.fields) expect(field.length).toBe((result.x.length - 1) * (result.y.length - 1));
    for (const level of [...result.displacement, ...result.modes.flat()]) expect(level.length).toBe(3 * points);
    expect(result.modes.length).toBe(result.summary.eigenvalues.length);
    expect(result.summary.critical).not.toBeNull();
    const raw = await client.call("sandwichRaw", [request, { matrices: false, eigenvectors: false }]);
    expect(raw.quantities.map((q) => q.id)).toContain("sandwich.reaction");
    const wrong = { ...request, input: { ...request.input, core_thickness: 0 } };
    await expect(client.call("sandwich", [wrong])).rejects.toMatchObject({ reason: { code: "value", field: "core_thickness" } });
  });
});
