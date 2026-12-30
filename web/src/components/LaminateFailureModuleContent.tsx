import { useMemo } from "react";
import { envelopeRayFormula, howProps } from "../lib/formulas";
import { useAtom, useAtomValue } from "jotai";
import {
  ENVELOPE_RESOLUTIONS,
  envelopeChoiceFamily,
  laminateEnvelopeKey,
  laminateEnvelopeRayKey,
  loadableLaminateEnvelopeFamily,
  loadableLaminateEnvelopeRayFamily,
  type EnvelopeResolutionId,
  type RayCase,
} from "../store/laminateEnvelopeAtoms";
import type { LaminateEnvelopeRay } from "../lib/generated/LaminateEnvelopeRay";
import { LoadCaseBar } from "./LoadCaseBar";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { failureMetricAtom } from "../store/settingsAtoms";
import { METRIC_LABEL_KEYS, toMetric } from "../lib/failureMetric";
import type { StressMarker } from "./charts/FailureBody3D";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { LAMINATE_FAILURE_KINDS, type LaminateFailureKindId } from "../lib/types";
import { FailureBody3D, type FailureBodySurface } from "./charts/FailureBody3D";
import { downloadVtk, gridToQuads, quadsToVtk } from "../lib/vtkExport";
import { ChartLegend } from "./charts/ChartLegend";
import { ResponsiveTable, type ResponsiveTableColumn } from "./ResponsiveTable";
import { BackLink } from "./BackLink";
import { Sym } from "./Sym";
import { useChartColors } from "../lib/chartColors";
import { formatReserve, formatSignificant } from "../lib/numberFormat";
import { Panel } from "./Panel";
import { TableActions } from "./TableActions";
import { recordsTableModel } from "../lib/export/records";
import { useLocale, useT } from "../i18n";

// Which load flows this stacking sequence can carry - the original's
// "Laminat-Versagenskörper".
//
// The material failure body next door is about one ply and one criterion. This
// is about the stack: every point on the surface is a combination of n_x, n_y
// and n_xy at which the laminate fails, and the colour says WHICH ply gives
// out there. That last part is what turns it from a picture into an answer -
// a surface that is pinched in shear because one 90 degree ply governs tells
// you what to change.

const AXES: [string, string, string] = ["n_x", "n_y", "n_xy"];

const RESERVE = { decimals: 3, notation: "fixed" } as const;

export function LaminateFailureModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const colors = useChartColors();
  const [{ kind, resolution }, setChoice] = useAtom(envelopeChoiceFamily(laminateId));
  const setKind = (next: LaminateFailureKindId) => setChoice((c) => ({ ...c, kind: next }));
  const setResolution = (next: EnvelopeResolutionId) => setChoice((c) => ({ ...c, resolution: next }));
  const plies = useAtomValue(layerContributionsFamily(laminateId));

  const state = useAtomValue(
    loadableLaminateEnvelopeFamily(laminateEnvelopeKey(laminateId, kind, resolution)),
  );
  const envelope = state.state === "hasData" ? state.data : null;
  const rayState = useAtomValue(loadableLaminateEnvelopeRayFamily(laminateEnvelopeRayKey(laminateId, kind)));
  const rayData = rayState.state === "hasData" ? rayState.data : null;
  const metric = useAtomValue(failureMetricAtom);

  // The active load case on the surface (F2.4): the load as a point, the ray
  // from the origin through it to the surface, and the load factor where
  // they meet. Straight from the core (N4); only its display follows the
  // metric setting.
  const markers: StressMarker[] = useMemo(() => {
    if (!rayData?.ray || rayData.rayCase.kind !== "ray") return [];
    const { ray, rayCase } = rayData;
    const shown = formatReserve(toMetric(ray.rf, metric), RESERVE, locale);
    return [
      {
        stress: rayCase.load,
        reserveFactor: ray.rf,
        label: rayCase.loadCase.name,
        // Where the surface is open there is nothing for the ray to meet.
        ...(ray.failure_load && {
          hull: {
            point: ray.failure_load as [number, number, number],
            label: `${t(METRIC_LABEL_KEYS[metric])} = ${shown}`,
          },
        }),
      },
    ];
  }, [rayData, metric, locale, t]);

  // One colour per ply, so the same ply keeps its colour as the reader
  // switches between the two failure definitions.
  const plyColor = useMemo(
    () => (index: number) => colors.series[index % colors.series.length],
    [colors],
  );

  const bodies: FailureBodySurface[] = useMemo(() => {
    if (!envelope) return [];
    const points = envelope.points.map((row) => row.map((p) => p.load));
    // A cell takes the colour of the ply governing at its first corner: the
    // grid is fine enough that the boundary between two plies' regions is a
    // line, not a patchwork.
    const cellColors = envelope.points
      .slice(0, -1)
      .map((row) => row.slice(0, -1).map((p) => (p.layer === null ? null : plyColor(p.layer))));
    return [{ key: "laminate", points, cellColors }];
  }, [envelope, plyColor]);

  const governing = useMemo(() => {
    if (!envelope) return [];
    const seen = new Set<number>();
    for (const row of envelope.points) {
      for (const point of row) if (point.layer !== null) seen.add(point.layer);
    }
    return [...seen].sort((a, b) => a - b);
  }, [envelope]);

  const axisRows = useMemo(() => {
    if (!envelope) return [];
    const [nxMax, nxMin, nyMax, nyMin, nxyMax, nxyMin] = envelope.axis_intersections;
    // `null` where the surface is open: no load in that direction leads to
    // failure.
    return [
      { key: "n_x", sub: "x", positive: nxMax, negative: nxMin },
      { key: "n_y", sub: "y", positive: nyMax, negative: nyMin },
      { key: "n_xy", sub: "xy", positive: nxyMax, negative: nxyMin },
    ];
  }, [envelope]);

  const axisColumns: ResponsiveTableColumn<(typeof axisRows)[number]>[] = [
    {
      key: "flow",
      label: t("laminateFailure.axes.flow"),
      render: (row) => <Sym base="n" sub={row.sub} />,
      value: (row) => `n${row.sub}`,
    },
    {
      key: "positive",
      label: t("laminateFailure.axes.positive"),
      numeric: true,
      render: (row) => (row.positive === null ? "∞" : formatSignificant(row.positive, 5, locale)),
      value: (row) => row.positive,
    },
    {
      key: "negative",
      label: t("laminateFailure.axes.negative"),
      numeric: true,
      render: (row) => (row.negative === null ? "−∞" : formatSignificant(row.negative, 5, locale)),
      value: (row) => row.negative,
    },
  ];

  return (
    <>
      <BackLink to={`/laminates/${laminateId}`} label={t("nav.laminate")} />
      <p className="hint">{t("laminateFailure.intro")}</p>
      <LoadCaseBar laminateId={laminateId} />

      {/* The body and the table of its axis intersections side by side: the
          table is three rows of two numbers, and below a full-width 3D view
          it stood alone in a card of its own width. */}
      <div className="dash">
      <Panel
        className="span-8"
        title={t("laminateFailure.title")}
      >

        <div className="field-grid">
          <label className="wide">
            <span className="field-label">{t("laminateFailure.kind")}</span>
            <select
              value={kind}
              onChange={(e) => setKind(e.target.value as LaminateFailureKindId)}
            >
              {LAMINATE_FAILURE_KINDS.map((option) => (
                <option key={option.id} value={option.id}>
                  {t(option.labelKey)}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="field-label">{t("laminateFailure.resolution")}</span>
            <select
              value={resolution}
              onChange={(e) => setResolution(e.target.value as EnvelopeResolutionId)}
            >
              {(Object.keys(ENVELOPE_RESOLUTIONS) as EnvelopeResolutionId[]).map((id) => (
                <option key={id} value={id}>
                  {t(`laminateFailure.resolution.${id}`)}
                </option>
              ))}
            </select>
          </label>
        </div>
        <p className="hint">{t(`laminateFailure.kind.hint.${kind}`)}</p>

        {state.state === "hasError" && (
          <p className="error">{t("laminateFailure.error", { message: String(state.error) })}</p>
        )}
        {state.state === "loading" && <p className="hint">{t("laminateFailure.computing")}</p>}

        {envelope && (
          <>
            <ChartLegend
              items={governing.map((index) => ({
                key: String(index),
                label: t("laminateFailure.ply", {
                  nr: index + 1,
                  angle: formatSignificant(plies?.[index]?.angle_deg ?? 0, 4, locale),
                }),
                color: plyColor(index),
                shape: "swatch",
              }))}
            />
            <FailureBody3D
              bodies={bodies}
              markers={markers}
              axisLabels={AXES}
              exports={[
                {
                  key: "vtk",
                  label: t("failureBody.export.vtk"),
                  run: () =>
                    downloadVtk(
                      quadsToVtk(bodies.flatMap((body) => body.quads ?? gridToQuads(body.points ?? []))),
                      `laminatversagenskoerper-${laminateId}`,
                    ),
                },
              ]}
            />
            <RayNote data={rayData} />
            <p className="hint">{t("laminateFailure.hint")}</p>
          </>
        )}
      </Panel>

      {envelope && (
        <Panel
          className="span-4"
          title={t("laminateFailure.axes.title")}
          tools={
            <TableActions
              table={() => recordsTableModel(t("laminateFailure.axes.title"), axisColumns, axisRows)}
              name="laminatversagen-achsen"
            />
          }
        >
          <ResponsiveTable
            variant="records"
            columns={axisColumns}
            rows={axisRows}
            rowKey={(row) => row.key}
          />
          <p className="hint">{t("laminateFailure.axes.hint")}</p>
        </Panel>
      )}
      </div>
    </>
  );
}

/** What the marker in the view says, in words - or why there is none. */
function RayNote({
  data,
}: {
  data: { ray: LaminateEnvelopeRay | null; rayCase: RayCase } | null;
}) {
  const t = useT();
  const locale = useLocale();
  const metric = useAtomValue(failureMetricAtom);
  if (!data) return null;
  const { ray, rayCase } = data;
  if (rayCase.kind === "unsupported") {
    return (
      <p className="hint ray-note unsupported">
        {t(`laminateFailure.ray.unsupported.${rayCase.reason}`, { name: rayCase.loadCase.name })}
      </p>
    );
  }
  if (!ray) return null;
  return (
    <div className="ray-note">
      <p>
        {t("laminateFailure.ray.summary", {
          name: rayCase.loadCase.name,
          metric: t(METRIC_LABEL_KEYS[metric]),
          value: formatReserve(toMetric(ray.rf, metric), RESERVE, locale),
          nr: ray.layer === null ? "–" : ray.layer + 1,
        })}
      </p>
      {rayCase.hygrothermal && <p className="hint">{t("laminateFailure.ray.hygrothermal")}</p>}
      <HowWasThisComputed
        {...howProps(envelopeRayFormula(ray, rayCase.load, { t, locale }))}
      >
        <p className="hint">{t("laminateFailure.ray.howHint")}</p>
      </HowWasThisComputed>
    </div>
  );
}
