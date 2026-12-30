import { Symbols } from "../Symbols";
import { useEffect, useState } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { Calculator, History, Square, TriangleAlert } from "lucide-react";
import type { RawData } from "../../lib/generated/RawData";
import type { SandwichInfo } from "../../lib/generated/SandwichInfo";
import type { SandwichMesh } from "../../lib/generated/SandwichMesh";
import type { SandwichReserve } from "../../lib/generated/SandwichReserve";
import { sandwichClient } from "../../lib/modules/client";
import { ModuleError } from "../../lib/modules/protocol";
import { formatFixed, formatSignificant } from "../../lib/numberFormat";
import { missingCoreStrengths, missingStability, sandwichVerdict } from "../../lib/sandwich/verdict";
import { useIsNarrow } from "../../lib/useIsMobile";
import { useLocale, useT } from "../../i18n";
import { activeAnalysisIndex } from "../../store/analysisAtoms";
import { hasInvalidInputAtom } from "../../store/inputAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import {
  calculateSandwichAtom,
  cancelOutdatedSandwichAtom,
  sandwichFailureAtom,
  sandwichInputFamily,
  sandwichResultsAtom,
  sandwichRunAtom,
  sandwichTaskFamily,
  wasCancelled,
  type SandwichResult,
} from "../../store/sandwichAtoms";
import { InvalidInputNote } from "../InvalidInputNote";
import { ModuleRawData } from "../ModuleRawData";
import { Panel } from "../Panel";
import { ProjectModuleHeader } from "../ProjectModuleHeader";
import { QuantityDisplay } from "../QuantityDisplay";
import { ResponsiveTable, type ResponsiveTableColumn } from "../ResponsiveTable";
import { ResultLine } from "../ResultLine";
import { TableActions } from "../TableActions";
import { recordsTableModel } from "../../lib/export/records";
import { SandwichInputs } from "./SandwichInputs";
import { SandwichPicture } from "./SandwichPicture";
import { detailText, errorText, fieldText, missingText, warningText, type Texts } from "./texts";
import "./sandwich.css";

let infoCall: Promise<SandwichInfo> | null = null;
function useSandwichInfo(): SandwichInfo | null {
  const [info, setInfo] = useState<SandwichInfo | null>(null);
  useEffect(() => {
    infoCall ??= sandwichClient.call("sandwichInfo", []);
    infoCall.then(setInfo, () => {
      infoCall = null;
    });
  }, []);
  return info;
}

const COARSER: Partial<Record<SandwichMesh, SandwichMesh>> = { fine: "medium", medium: "coarse" };

/** Each sandwich has its own page state: what one shows is not the old result of another. */
export function SandwichContent() {
  const index = useAtomValue(activeAnalysisIndex("sandwich"));
  return <SandwichPage key={index} index={index} />;
}

function SandwichPage({ index }: { index: number }) {
  const t = useT();
  const locale = useLocale();
  const narrow = useIsNarrow();
  const info = useSandwichInfo();
  const [panel, setPanel] = useAtom(sandwichInputFamily(""));
  const task = useAtomValue(sandwichTaskFamily(""));
  const run = useAtomValue(sandwichRunAtom);
  const results = useAtomValue(sandwichResultsAtom);
  const failure = useAtomValue(sandwichFailureAtom);
  const calculate = useSetAtom(calculateSandwichAtom);
  const invalid = useAtomValue(hasInvalidInputAtom);
  const cancelOutdated = useSetAtom(cancelOutdatedSandwichAtom);
  const materials = useAtomValue(materialsAtom);
  const texts: Texts = { t, locale, materialName: (id) => materials.find((m) => m.id === id)?.name ?? id };

  const key = "key" in task ? task.key : null;
  const fresh = results.find((r) => r.key === key) ?? null;
  // While the input is being changed the last result stays, marked as such
  const [last, setLast] = useState<SandwichResult | null>(null);
  if (fresh && fresh !== last) setLast(fresh);
  const result = fresh ?? last;
  const stale = result !== null && fresh === null;
  const mine = run !== null && run.key === key;
  const percent = run ? Math.floor(100 * run.done) : 0;
  const failed = failure !== null && failure.key === key && !run ? failure.error : null;
  // It is still this one that is being calculated, with values it no longer has.
  const outdated = run !== null && run.index === index && !mine;
  useEffect(() => {
    if (outdated) cancelOutdated();
  }, [outdated, cancelOutdated]);
  const mesh = panel.values.mesh;
  const setMesh = (next: SandwichMesh) => setPanel((p) => ({ ...p, values: { ...p.values, mesh: next } }));

  return (
    <>
      <ProjectModuleHeader
        kind="sandwich"
        summary={<Summary result={result} stale={stale} running={mine ? percent : null} texts={texts} />}
      />
      <div className="module-split">
        <section className="panel module-input">
          <SandwichInputs panel={panel} info={info} onChange={setPanel} />
          <div className="sandwich-run">
            <InvalidInputNote blocks />
            {"problem" in task && (
              <p className="error">
                <TriangleAlert size={14} aria-hidden="true" /> {t(`sandwich.error.${task.problem}`)}
              </p>
            )}
            {narrow && mesh === "fine" && (
              <p className="warning">
                <TriangleAlert size={14} aria-hidden="true" /> {t("sandwich.mesh.warning")}
              </p>
            )}
            {run ? (
              <div className="sandwich-progress">
                <div className="report-progress">
                  <span role="status">{mine ? t("sandwich.running", { percent }) : t("sandwich.waiting")}</span>
                  <progress max={1} value={run.done} aria-label={t("sandwich.running", { percent })} />
                </div>
                <button type="button" onClick={run.cancel}>
                  <Square size={14} aria-hidden="true" /> {t("batch.cancel")}
                </button>
              </div>
            ) : (
              <button type="button" className="btn-primary" disabled={!("request" in task) || invalid || fresh !== null} onClick={() => "request" in task && void calculate(task)}>
                <Calculator size={16} aria-hidden="true" /> {t(stale ? "sandwich.calculate.again" : "sandwich.calculate")}
              </button>
            )}
            <p className="sandwich-mesh-hint">
              {t("sandwich.input.mesh")} {t(`sandwich.mesh.${mesh}`)}: {t(`sandwich.mesh.hint.${mesh}`)}. {t("sandwich.mesh.hint.scope")}
            </p>
          </div>
        </section>

        <div className="module-results">
          {failure?.outdated === index && !run && fresh === null && (
            <p className="warning" role="status">
              {t("sandwich.changed")}
            </p>
          )}
          {failed !== null &&
            (wasCancelled(failed) ? (
              <p className="warning" role="status">
                {t("sandwich.cancelled")}
              </p>
            ) : (
              <Failure error={failed} mesh={mesh} info={info} texts={texts} onMesh={setMesh} />
            ))}
          {result ? (
            <>
              {stale && (
                <p className="warning sandwich-stale">
                  <History size={14} aria-hidden="true" /> <strong>{t("sandwich.stale")}.</strong> {t("sandwich.stale.hint")}
                </p>
              )}
              <Results result={result} stale={stale} texts={texts} />
            </>
          ) : (
            failed === null && !mine && (
              <section className="panel">
                <div className="empty-state">
                  <p>{t("sandwich.none")}.</p>
                  <p className="hint">{t("sandwich.none.hint")}</p>
                </div>
              </section>
            )
          )}
        </div>
      </div>
      <ModuleRawData
        kind="sandwich"
        about={stale ? `(${t("sandwich.stale")})` : null}
        request={result?.key ?? null}
        load={(onProgress) => sandwichClient.run("sandwichRaw", [result!.request, { matrices: true, eigenvectors: true }], { onProgress })}
        complete={(raw) => withNames(raw, texts)}
      />
    </>
  );
}

/** The request goes without names (see sandwichRequest); in the files they help. */
function withNames(raw: RawData, { materialName }: Texts): RawData {
  const input = raw.input as { materials?: Record<string, { name: string }> };
  if (!input?.materials) return raw;
  const materials = Object.fromEntries(Object.entries(input.materials).map(([id, m]) => [id, { ...m, name: materialName(id) }]));
  return { ...raw, input: { ...input, materials } };
}

function Failure({
  error,
  mesh,
  info,
  texts,
  onMesh,
}: {
  error: unknown;
  mesh: SandwichMesh;
  info: SandwichInfo | null;
  texts: Texts;
  onMesh: (mesh: SandwichMesh) => void;
}) {
  const { t } = texts;
  const reason = error instanceof ModuleError ? error.reason : null;
  const coarser = reason === null || reason.code === "memory" ? COARSER[mesh] : undefined;
  return (
    <div className="error" role="alert">
      <TriangleAlert size={14} aria-hidden="true" /> <Symbols>{errorText(reason, info?.ranges ?? {}, texts)}</Symbols>
      {reason === null && mesh === "fine" && ` ${t("sandwich.error.fine")}`}
      {coarser && (
        <p>
          <button type="button" onClick={() => onMesh(coarser)}>
            {t("sandwich.error.coarser", { mesh: t(`sandwich.mesh.${coarser}`) })}
          </button>
        </p>
      )}
    </div>
  );
}

function Summary({ result, stale, running, texts }: { result: SandwichResult | null; stale: boolean; running: number | null; texts: Texts }) {
  const { t } = texts;
  const scope = t("sandwich.scope");
  if (running !== null) return <ResultLine tone="neutral" verdict={t("sandwich.running", { percent: running })} scope={scope} />;
  if (!result) return <ResultLine tone="neutral" verdict={t("sandwich.none")} scope={scope} />;
  const { state, critical, missing } = sandwichVerdict(result.request.input, result.data.summary);
  // An old result makes no statement about what is on the page now
  if (stale) return <ResultLine tone="neutral" icon={History} verdict={t("sandwich.stale")} detail={t("sandwich.stale.hint")} scope={scope} />;
  const unstable = missingStability(missing);
  const governing = critical && [t(`sandwich.check.${critical.check}`), detailText(critical.detail, texts)].filter(Boolean).join(" · ");
  const lacking = missing.length > 0 && t("sandwich.missing", { checks: [...new Set(missing.map((m) => missingText(m, texts)))].join("; ") });
  return (
    <ResultLine
      tone={state === "unloaded" ? "neutral" : state}
      verdict={t(state === "unknown" && unstable ? `sandwich.verdict.unknown.${unstable}` : `sandwich.verdict.${state}`)}
      values={
        critical && (
          <span className="result-value">
            RF<sub>min</sub>{" "}
            <strong>
              <QuantityDisplay category="reserveFactor" value={critical.value!} />
            </strong>
          </span>
        )
      }
      detail={[governing && t("sandwich.governing", { place: governing }), lacking].filter(Boolean).join(" | ")}
      scope={scope}
    />
  );
}

function Results({ result, stale, texts }: { result: SandwichResult; stale: boolean; texts: Texts }) {
  const { t, locale } = texts;
  const { summary } = result.data;
  const { input } = result.request;
  const text = (v: number, digits = 4) => formatSignificant(v, digits, locale);
  const strengths = missingCoreStrengths(input);
  const columns: ResponsiveTableColumn<SandwichReserve>[] = [
    {
      key: "check",
      label: t("sandwich.column.check"),
      render: (r) => t(`sandwich.check.${r.check}`),
      value: (r) => t(`sandwich.check.${r.check}`),
    },
    {
      key: "value",
      label: t("sandwich.column.reserve"),
      numeric: true,
      category: "reserveFactor",
      render: (r) => (r.value === null ? t("sandwich.unloaded") : <QuantityDisplay category="reserveFactor" value={r.value} />),
      value: (r) => r.value,
    },
    {
      key: "place",
      label: t("sandwich.column.place"),
      numeric: true,
      render: (r) => (r.x === null || r.y === null || r.value === null ? "" : `${formatFixed(r.x, 1, locale)}; ${formatFixed(r.y, 1, locale)}`),
      value: (r) => (r.x === null || r.y === null ? null : `${formatFixed(r.x, 1, locale)}; ${formatFixed(r.y, 1, locale)}`),
    },
    { key: "detail", label: t("sandwich.column.detail"), render: (r) => detailText(r.detail, texts), value: (r) => detailText(r.detail, texts) },
  ];
  return (
    <div className={stale ? "sandwich-results stale" : "sandwich-results"}>
      {[
        ...summary.warnings.map((w) => warningText(w, texts)),
        ...strengths.map(({ check, fields }) =>
          t("sandwich.warning.strengths", { check: t(`sandwich.check.${check}`), missing: fields.map((f) => fieldText(f, t)).join(", ") }),
        ),
      ].map((message) => (
        <p key={message} className="warning">
          <TriangleAlert size={14} aria-hidden="true" /> <Symbols>{message}</Symbols>
        </p>
      ))}
      <Panel title={t("sandwich.result")}>
        <dl className="sandwich-numbers">
          <div>
            <dt>{t("sandwich.deflection")}</dt>
            <dd>{text(summary.deflection)} mm</dd>
          </div>
          <div>
            <dt>{t("sandwich.weight")}</dt>
            <dd>
              <QuantityDisplay category="arealMass" value={summary.area_weight} />
            </dd>
          </div>
          <div>
            <dt>{t("sandwich.unknowns")}</dt>
            <dd>{formatFixed(summary.unknowns, 0, locale)}</dd>
          </div>
        </dl>
        <SandwichPicture result={result} />
      </Panel>
      <Panel
        title={t("sandwich.results.reserves")}
        tools={<TableActions table={() => recordsTableModel(t("sandwich.results.reserves"), columns, summary.reserves)} name={t("sandwich.label")} />}
      >
        <ResponsiveTable
          variant="records"
          columns={columns}
          rows={summary.reserves}
          rowKey={(r) => r.check}
          rowClassName={(r) => (r.check === summary.critical ? "sandwich-critical" : undefined)}
          cardSummary={(r) => (
            <span className="sandwich-card">
              <span>{t(`sandwich.check.${r.check}`)}</span>
              <span className="num">{r.value === null ? t("sandwich.unloaded") : <QuantityDisplay category="reserveFactor" value={r.value} />}</span>
            </span>
          )}
        />
        {summary.buckling_bound && <p className="hint">{t("sandwich.bound")}</p>}
      </Panel>
    </div>
  );
}
