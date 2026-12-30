import type { CoreVersion } from "./generated/CoreVersion";
import type { RawData } from "./generated/RawData";
import type { CltRequest } from "./types";
import type { StudyRun } from "../store/studyAtoms";
import type { useT } from "../i18n";
import type { PointTask, StudyOutput } from "./study/evaluate";
import { OUTPUT_INFO } from "./study/outputs";
import { withSmallestReserve } from "./rawReserve";
import { elamx } from "./wasm";

type Translate = ReturnType<typeof useT>;

// The raw data of what is calculated with several calls of the core: the
// comparison and the studies. The same `RawData` as of a single one, so the
// same view and the same files hold it.

/** Every column's own raw data, under the column's name. */
export async function rawComparison(columns: readonly { name: string; request: CltRequest }[]): Promise<RawData> {
  const each = await Promise.all(
    columns.map(async ({ request }) =>
      withSmallestReserve(JSON.parse(await elamx.compute_raw("compute_clt", JSON.stringify(request), {})) as RawData),
    ),
  );
  const names = columns.map(({ name }, i) => `${i + 1} ${name}`);
  const byName = (part: (raw: RawData) => unknown) => Object.fromEntries(each.map((raw, i) => [names[i], part(raw)]));
  return {
    format: each[0].format,
    core: each[0].core,
    method: "compare",
    input: byName((raw) => raw.input),
    result: byName((raw) => raw.result),
    quantities: each.flatMap((raw, i) =>
      raw.quantities.map((q) => ({
        ...q,
        id: `${i + 1}.${q.id}`,
        name: { de: `${names[i]}: ${q.name.de}`, en: `${names[i]}: ${q.name.en}` },
      })),
    ),
    notes: [],
  };
}

/** A study's points: what the core was asked, and the values it gave. */
export async function rawStudy(kind: string, points: readonly PointTask[], run: StudyRun, t: Translate): Promise<RawData> {
  const core = JSON.parse(await elamx.core_version()) as CoreVersion;
  const values = run.points.map((p) => (p?.ok ? p.values : {}));
  const outputs = [...new Set(values.flatMap((v) => Object.keys(v) as StudyOutput[]))];
  const labels = run.points.map((_, i) => String(i + 1));
  return {
    format: "elamx-raw/1",
    core,
    method: kind,
    input: { points },
    result: { points: run.points },
    quantities: outputs.map((id) => ({
      id,
      symbol: "",
      name: { de: t(OUTPUT_INFO[id].labelKey), en: t(OUTPUT_INFO[id].labelKey) },
      unit: OUTPUT_INFO[id].unit ?? (OUTPUT_INFO[id].category === "stiffness" ? "MPa" : ""),
      axes: [{ name: { de: "Punkt", en: "Point" }, labels }],
      values: values.map((v) => v[id] ?? "NaN"),
    })),
    notes: [],
  };
}
