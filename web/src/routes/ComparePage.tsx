import { useRef, type ReactNode } from "react";
import { useAtom, useAtomValue, useSetAtom, useStore } from "jotai";
import { ArrowDown, ArrowUp, Camera, ChevronDown, ChevronRight, Pin, Trash2, TriangleAlert, X } from "lucide-react";
import {
  addSnapshotAtom,
  comparisonLoadChoiceAtom,
  comparisonVariantsAtom,
  compareShowAllRowsAtom,
  MAX_VARIANTS,
  removeSnapshotAtom,
  removeVariantAtom,
  renameSnapshotAtom,
  sameVariant,
  snapshotsAtom,
  snapshotVariant,
  toggleVariantAtom,
  type Variant,
} from "../store/comparisonAtoms";
import { compareColumnsAtom, comparesLoadCasesAtom, comparisonLoadAtom, type CompareColumn } from "../store/comparisonColumns";
import { figureKey, moduleFigureFamily, MODULE_FIGURES, type ModuleFigureId } from "../store/moduleFigureAtoms";
import { buildCltRequest, laminateDtoOf, loadCaseByIdFamily } from "../store/derivedAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { laminateConfigFamily, laminateIdsAtom, loadCasesOf, type LoadCase } from "../store/laminateAtoms";
import { historyStep } from "../lib/history";
import { parseReserves } from "../lib/reserve";
import { elamx } from "../lib/wasm";
import { keyFiguresOf, takeSnapshot, type Snapshot } from "../lib/compare/snapshot";
import {
  compareRows,
  differenceTo,
  splitRows,
  STIFFNESSES,
  type CompareGroup,
  type CompareRow,
} from "../lib/compare/rows";
import { failedPlies, reserveOf } from "../lib/strengthVerdict";
import { forcesText } from "../lib/strengthText";
import type { Verdict } from "../lib/compare/direction";
import { useIsMobile } from "../lib/useIsMobile";
import { shortStackNotation } from "../lib/angleStack";
import { DOF_NAMES } from "../lib/constants";
import type { CltResponse } from "../lib/types";
import { formatFixed, formatFixedBeside, formatScientific, formatSignificant, isFiniteResult, NO_VALUE } from "../lib/numberFormat";
import { Field, FieldSelect } from "../components/Field";
import { RawDataOf } from "../components/RawDataOf";
import { Panel } from "../components/Panel";
import { Info } from "../components/Info";
import { TableActions } from "../components/TableActions";
import { domTableModel } from "../lib/export/domTable";
import { QuantityDisplay } from "../components/QuantityDisplay";
import { symText } from "../lib/symbols";
import { Sym } from "../components/Sym";
import { useLocale, useT, type MessageKey } from "../i18n";
import "./ComparePage.css";

// Variants as columns, quantities as rows - the web answer to what the Java
// original solved with the platform's window tabs, and to the one thing a
// spreadsheet does that this app could not: put two variants side by side and
// see both at once.
//
// A variant is a (laminate, load case) pair, because that is what people
// actually compare: one stack under two loads, or two stacks under the same
// one. They are ticked in a list that looks like the project tree. The rows
// that tell them apart come first, results before their causes; what is the
// same everywhere is one line that opens.

const GROUP_KEYS: Record<CompareGroup, MessageKey> = {
  result: "compare.group.result",
  modules: "compare.group.modules",
  layup: "compare.group.layup",
  stiffness: "compare.group.stiffness",
  load: "compare.group.load",
};

const FIGURE_ROWS: Record<ModuleFigureId, { labelKey: MessageKey; digits: number; limit?: number }> = {
  bucklingFactor: { labelKey: "compare.row.bucklingFactor", digits: 3, limit: 1 },
  maxDeflection: { labelKey: "compare.row.maxDeflection", digits: 3 },
  fundamentalFrequency: { labelKey: "compare.row.fundamentalFrequency", digits: 4 },
  lpfFirstMatrix: { labelKey: "compare.row.lpfFirstMatrix", digits: 3, limit: 1 },
  lpfFinal: { labelKey: "compare.row.lpfFinal", digits: 3, limit: 1 },
};

const requestOf = ({ laminateName, request }: CompareColumn) => ({ name: laminateName, request });

export function ComparePage() {
  const t = useT();
  const columns = useAtomValue(compareColumnsAtom);
  return (
    <>
      <h1 className="visually-hidden">{t("compare.title")}</h1>
      <RawDataOf
        title={t("compare.title")}
        request={columns.length > 0 ? JSON.stringify(columns.map(requestOf)) : null}
        load={async () => (await import("../lib/rawProject")).rawComparison(columns.map(requestOf))}
      />
      <VariantPicker />
      {columns.length > 0 && <ComparisonLoad columns={columns} />}
      {columns.length === 0 ? <p className="empty-note">{t("comparison.empty")}</p> : <CompareTable columns={columns} />}
      <SnapshotList />
    </>
  );
}

/** A load case in a line: what is not zero, or that there is nothing. */
function useLoadText() {
  const t = useT();
  const locale = useLocale();
  return ({ dofValues, useStrain, deltaT, deltaH, transverse }: Pick<LoadCase, "dofValues" | "useStrain" | "deltaT" | "deltaH" | "transverse">) => {
    const parts = DOF_NAMES.flatMap((names, i) =>
      dofValues[i] === 0
        ? []
        : useStrain[i]
          ? [`${symText(names.strain)} = ${formatScientific(dofValues[i], 3, locale)}`]
          : [`${symText(names.load)} = ${formatSignificant(dofValues[i], 6, locale)} ${i < 3 ? "N/mm" : "N"}`],
    );
    if (transverse) parts.push(forcesText(transverse, locale));
    if (deltaT !== 0) parts.push(`ΔT = ${formatSignificant(deltaT, 6, locale)} K`);
    if (deltaH !== 0) parts.push(`Δc = ${formatSignificant(deltaH, 6, locale)} %`);
    return parts.join(", ") || t("comparison.strength.unloaded");
  };
}

/** The load the columns are compared under. It is the same for all of them,
 *  or a difference would say as much about the loads as about the stacks. */
function ComparisonLoad({ columns }: { columns: CompareColumn[] }) {
  const t = useT();
  const text = useLoadText();
  const store = useStore();
  const common = useAtomValue(comparisonLoadAtom);
  const choose = useSetAtom(comparisonLoadChoiceAtom);
  const ids = useAtomValue(laminateIdsAtom);
  const unequal = new Set(columns.map(text)).size > 1;
  return (
    <div className="compare-load">
      <Field label={t("comparison.load")}>
        <FieldSelect value={common?.id ?? "own"} onChange={(e) => choose(e.target.value)}>
          {ids.map((id) => {
            const config = store.get(laminateConfigFamily(id));
            return (
              <optgroup key={id} label={config.name}>
                {loadCasesOf(config).map((c) => (
                  <option key={c.id} value={c.id}>
                    {`${c.name}: ${text(c)}`}
                  </option>
                ))}
              </optgroup>
            );
          })}
          <option value="own">{t("comparison.load.own")}</option>
        </FieldSelect>
      </Field>
      {unequal && (
        <p className="warning" role="status">
          <TriangleAlert size={16} aria-hidden="true" /> {t("comparison.load.unequal")}
        </p>
      )}
    </div>
  );
}

function CompareTable({ columns }: { columns: CompareColumn[] }) {
  const t = useT();
  const locale = useLocale();
  const table = useRef<HTMLTableElement>(null);
  const isMobile = useIsMobile();
  const removeVariant = useSetAtom(removeVariantAtom);
  const [showSame, setShowSame] = useAtom(compareShowAllRowsAtom);
  const { different, same } = splitRows(compareRows(columns), columns);
  // On a phone a row's name takes a line of its own, and the columns share
  // the whole width: beside the names not one number was on screen.
  const width = columns.length + (isMobile ? 0 : 1);
  // One line per load case that the figures of last ply failure leave out.
  const lastPly = columns.filter((c) => c.figures.lpfFinal != null || c.figures.lpfFirstMatrix != null);
  const levels = lastPly.some(({ request }) =>
    request.laminate.layers.some((l) => [l.criterion_level, ...(l.extra_levels ?? [])].some((level) => level !== undefined && level !== 1)),
  );
  const ignored = [...new Map(lastPly.filter((c) => c.transverse).map((c) => [c.loadCaseName, c])).values()];
  const computed = columns.every((c) => c.result || c.error);

  const body = (rows: CompareRow[]) =>
    rows.flatMap((row, i) => {
      const cells = columns.map((column) => <Cell key={column.key} row={row} column={column} reference={columns[0]} />);
      const lines: ReactNode[] = [];
      if (i === 0 || rows[i - 1].group !== row.group) {
        lines.push(
          <tr key={`group-${row.group}`} className="compare-group">
            <th colSpan={width} scope="colgroup">
              {t(GROUP_KEYS[row.group])}
            </th>
          </tr>,
        );
      }
      if (isMobile) {
        lines.push(
          <tr key={`${row.key}-name`} className="compare-name">
            <th colSpan={width} scope="rowgroup">
              <RowLabel row={row} />
            </th>
          </tr>,
          <tr key={row.key}>{cells}</tr>,
        );
      } else {
        lines.push(
          <tr key={row.key}>
            <th scope="row">
              <RowLabel row={row} />
            </th>
            {cells}
          </tr>,
        );
      }
      return lines;
    });

  return (
    <Panel
      className="compare-result"
      title={t("compare.title")}
      tools={
        <TableActions table={() => (table.current ? domTableModel(table.current, t("compare.title")) : null)} name="vergleich" />
      }
    >
      <div className="compare-scroll">
        <table className="compare-columns" ref={table} style={{ minWidth: `${(isMobile ? 0 : 12) + columns.length * (isMobile ? 6.5 : 9)}rem` }}>
          <thead>
            <tr>
              {!isMobile && <th />}
              {columns.map((column, i) => (
                <th key={column.key} scope="col">
                  <ColumnHeader column={column} first={i === 0 && columns.length > 1} onRemove={() => removeVariant(i)} />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {body(different)}
            {different.length === 0 && computed && (
              <tr>
                <td colSpan={width} className="compare-note">
                  {t("comparison.noDifference")}
                </td>
              </tr>
            )}
          </tbody>
          {same.length > 0 && (
            <>
              <tbody>
                <tr className="compare-same">
                  <th colSpan={width}>
                    <button type="button" aria-expanded={showSame} onClick={() => setShowSame(!showSame)}>
                      {showSame ? <ChevronDown size={16} aria-hidden="true" /> : <ChevronRight size={16} aria-hidden="true" />}
                      {t("comparison.same", { count: same.length })}
                    </button>
                  </th>
                </tr>
              </tbody>
              {/* Hidden rather than left out: copy and CSV read this table,
                  and they are to have every row. */}
              <tbody hidden={!showSame}>{body(same)}</tbody>
            </>
          )}
        </table>
      </div>
      {ignored.map((column) => (
        <p key={column.key} className="warning compare-legend">
          <TriangleAlert size={14} aria-hidden="true" /> {t("strength.shear.ignored", { name: column.loadCaseName, forces: forcesText(column.transverse!, locale) })}
        </p>
      ))}
      {levels && (
        <p className="warning compare-legend">
          <TriangleAlert size={14} aria-hidden="true" /> {t("strength.levels.ignored")}
        </p>
      )}
      <p className="hint compare-legend">{t(columns.length === 1 ? "comparison.one" : "comparison.legend")}</p>
    </Panel>
  );
}

function RowLabel({ row }: { row: CompareRow }) {
  const t = useT();
  if (row.group === "modules") return <>{t(FIGURE_ROWS[row.key as ModuleFigureId].labelKey)}</>;
  const dof = row.key.startsWith("dof-") ? DOF_NAMES[Number(row.key.slice(4))] : null;
  if (dof) {
    return (
      <>
        <Sym {...dof.load} /> / <Sym {...dof.strain} />
      </>
    );
  }
  switch (row.key) {
    case "verdict":
      return <>{t("comparison.strength")}</>;
    case "minRf":
      return <>{t("compare.row.minRf")}</>;
    case "failedPlies":
      return <>{t("compare.row.failedPlies")}</>;
    case "stack":
      return <>{t("compare.row.stack")}</>;
    case "plies":
      return <>{t("compare.row.plies")}</>;
    case "areaWeight":
      return <>{t("compare.row.areaWeight")}</>;
    case "thickness":
      return <Sym base="t" sub="ges" />;
    case "ex_simple":
      return <Sym base="E" sub="x" />;
    case "ey_simple":
      return <Sym base="E" sub="y" />;
    case "g_simple":
      return <Sym base="G" sub="xy" />;
    case "nuxy_simple":
      return <Sym base="ν" sub="xy" />;
    case "transverse":
      return (
        <>
          <Sym base="Q" sub="x" /> / <Sym base="Q" sub="y" />
        </>
      );
    default:
      return <>ΔT / Δc</>;
  }
}

function CellValue({ row, column }: { row: CompareRow; column: CompareColumn }): ReactNode {
  const t = useT();
  const locale = useLocale();
  const { result, verdict } = column;

  if (row.group === "modules") {
    const value = column.figures[row.key as ModuleFigureId] ?? null;
    const lacks = row.key.startsWith("lpf") && column.missing.length > 0;
    const { digits, limit } = FIGURE_ROWS[row.key as ModuleFigureId];
    const then = column.variant.snapshotId !== undefined;
    if (!isFiniteResult(value)) {
      const why = lacks
        ? t("comparison.unknown.why", { names: column.missing.join(", ") })
        : t("compare.notConfigured");
      return (
        <span className="hint" title={why}>
          {lacks ? t("comparison.strength.unknown") : NO_VALUE}
        </span>
      );
    }
    return (
      <span className={then ? "compare-then" : undefined} title={then ? t("compare.snapshot.then") : undefined}>
        {limit === undefined ? formatFixed(value, digits, locale) : formatFixedBeside(value, limit, digits, locale)}
      </span>
    );
  }

  if (row.key.startsWith("dof-")) {
    const i = Number(row.key.slice(4));
    return column.useStrain[i] ? (
      <>
        {formatScientific(column.dofValues[i], 3, locale)} <span className="hint">{t("compare.prescribedStrain")}</span>
      </>
    ) : (
      formatFixed(column.dofValues[i], 1, locale)
    );
  }
  const stiffness = STIFFNESSES.find((id) => id === row.key);
  if (stiffness) {
    const value = result?.engineering_constants[stiffness];
    return isFiniteResult(value) ? formatFixed(value, stiffness === "nuxy_simple" ? 4 : 1, locale) : NO_VALUE;
  }

  switch (row.key) {
    case "verdict": {
      if (!verdict) return column.error ? NO_VALUE : <span title={t("comparison.pending")}>…</span>;
      if (verdict.state === "holds") return <span className="chip ok">{t("comparison.strength.holds")}</span>;
      if (verdict.state === "fails") return <span className="chip danger">{t("comparison.strength.fails")}</span>;
      if (verdict.state === "noPlies") return NO_VALUE;
      if (verdict.state === "unloaded") return <span className="hint">{t("comparison.strength.unloaded")}</span>;
      return (
        <>
          <span className="chip warn">{t("comparison.strength.unknown")}</span>
          {verdict.state === "missingStrengths" && (
            <small className="compare-why">{t("comparison.unknown.why", { names: column.unjudged.join(", ") })}</small>
          )}
        </>
      );
    }
    case "minRf": {
      const min = reserveOf(column.verdict);
      return min === null ? NO_VALUE : <QuantityDisplay category="reserveFactor" value={min} />;
    }
    case "failedPlies":
      return result && column.missing.length === 0 && column.unjudged.length === 0
        ? `${failedPlies(result)} / ${result.layer_results.length}`
        : NO_VALUE;
    case "stack":
      return <code>{column.notation}</code>;
    case "plies":
      return column.plies;
    case "thickness":
      return <QuantityDisplay category="thickness" value={column.thickness} />;
    case "areaWeight":
      return column.areaWeight === null ? NO_VALUE : <QuantityDisplay category="arealMass" value={column.areaWeight} />;
    case "transverse":
      return `${formatFixed(column.transverse?.q_x ?? 0, 1, locale)} / ${formatFixed(column.transverse?.q_y ?? 0, 1, locale)}`;
    default:
      return `${formatFixed(column.deltaT, 1, locale)} / ${formatFixed(column.deltaH, 2, locale)}${column.keepHygrothermalConstant ? ` ${t("strength.keep.short")}` : ""}`;
  }
}

/** Better or worse than the first column, said with an arrow as well as a
 *  colour (N7). */
function DiffMark({ verdict }: { verdict: Verdict }) {
  const t = useT();
  if (verdict === "better") return <ArrowUp size={12} className="compare-mark" aria-label={t("compare.better")} />;
  if (verdict === "worse") return <ArrowDown size={12} className="compare-mark" aria-label={t("compare.worse")} />;
  return null;
}

function Cell({ row, column, reference }: { row: CompareRow; column: CompareColumn; reference: CompareColumn }) {
  const locale = useLocale();
  const { differs, verdict, percent } = differenceTo(row, column, reference);
  const className = !differs ? undefined : verdict === "better" || verdict === "worse" ? `differs ${verdict}` : "differs";
  return (
    <td className={className}>
      <DiffMark verdict={verdict} />
      <CellValue row={row} column={column} />
      {percent !== null && (
        <small className="compare-percent">
          {" "}
          {percent > 0 ? "+" : ""}
          {formatFixed(percent, 1, locale)} %
        </small>
      )}
    </td>
  );
}

/** Pins a laminate under a load case as a snapshot (F4.3): its figures now,
 *  computed here, and the module figures the laminate has. */
function usePin() {
  const store = useStore();
  const t = useT();
  const locale = useLocale();
  return async (laminateId: string, loadCaseId: string) => {
    const config = store.get(laminateConfigFamily(laminateId));
    const loadCase = store.get(loadCaseByIdFamily(loadCaseId)) ?? loadCasesOf(config)[0];
    const materials = store.get(materialsAtom);
    let clt: CltResponse | null = null;
    try {
      clt = parseReserves<CltResponse>(
        await elamx.compute_clt(
          JSON.stringify(buildCltRequest(laminateDtoOf(config), Object.fromEntries(materials.map((m) => [m.id, m])), loadCase)),
        ),
      );
    } catch {
      clt = null;
    }
    const modules: Record<string, number | null> = {};
    for (const { id } of MODULE_FIGURES) modules[id] = store.get(moduleFigureFamily(figureKey(id, laminateId)));
    const at = new Date();
    const name = t("compare.snapshot.defaultName", {
      laminate: config.name,
      loadCase: loadCase.name,
      date: at.toLocaleString(locale === "de" ? "de-DE" : "en-GB", { dateStyle: "short", timeStyle: "short" }),
    });
    const snapshot = takeSnapshot(name, config, loadCase, materials, keyFiguresOf(clt, materials, modules), at);
    historyStep(t("compare.snapshot.pin"), () => store.set(addSnapshotAtom, snapshot));
  };
}

function ColumnHeader({ column, first, onRemove }: { column: CompareColumn; first: boolean; onRemove: () => void }) {
  const t = useT();
  const pin = usePin();
  const common = useAtomValue(comparisonLoadAtom);
  const { variant } = column;
  return (
    <div className="compare-head">
      <span className="compare-title">
        {variant.snapshotId && <Camera size={12} aria-label={t("compare.snapshot")} />} {column.laminateName}
      </span>
      <span className="compare-sub">
        {[common ? null : column.loadCaseName, first ? t("comparison.reference") : null].filter(Boolean).join(" · ")}
      </span>
      {column.error && (
        <span className="compare-column-error" role="alert" title={column.error}>
          {t("compare.columnError", { message: column.error })}
        </span>
      )}
      <span className="compare-tools">
        {!variant.snapshotId && (
          <button
            type="button"
            className="icon-button"
            onClick={() => void pin(variant.laminateId, common?.id ?? variant.loadCaseId)}
            title={t("compare.snapshot.pin")}
            aria-label={t("compare.snapshot.pin")}
          >
            <Pin size={14} />
          </button>
        )}
        <button
          type="button"
          className="icon-button"
          onClick={onRemove}
          title={t("compare.remove")}
          aria-label={t("compare.remove")}
        >
          <X size={14} />
        </button>
      </span>
    </div>
  );
}

function Tick({ variant, label }: { variant: Variant; label: string }) {
  const variants = useAtomValue(comparisonVariantsAtom);
  const toggle = useSetAtom(toggleVariantAtom);
  const on = variants.some((v) => sameVariant(v, variant));
  return (
    <label className="compare-tick">
      <input
        type="checkbox"
        checked={on}
        disabled={!on && variants.length >= MAX_VARIANTS}
        onChange={() => toggle(variant)}
      />
      {label}
    </label>
  );
}

function LaminateTicks({ id }: { id: string }) {
  const t = useT();
  const config = useAtomValue(laminateConfigFamily(id));
  const pin = usePin();
  const own = useAtomValue(comparesLoadCasesAtom);
  const chosen = useAtomValue(comparisonVariantsAtom).find((v) => v.laminateId === id && !v.snapshotId);
  // Under one load a laminate is one column, whichever of its load cases it
  // was ticked with.
  if (!own || loadCasesOf(config).length === 1) {
    return (
      <div className="compare-leaf">
        <Tick variant={chosen ?? { laminateId: id, loadCaseId: loadCasesOf(config)[0].id }} label={config.name} />
      </div>
    );
  }
  return (
    <fieldset>
      <legend>{config.name}</legend>
      {loadCasesOf(config).map((c) => (
        <div key={c.id} className="compare-leaf">
          <Tick variant={{ laminateId: id, loadCaseId: c.id }} label={c.name} />
          <button
            type="button"
            className="icon-button"
            onClick={() => void pin(id, c.id)}
            title={t("compare.snapshot.pin")}
            aria-label={`${t("compare.snapshot.pin")}: ${config.name}, ${c.name}`}
          >
            <Pin size={14} />
          </button>
        </div>
      ))}
    </fieldset>
  );
}

/** The project's laminates and load cases as the tree shows them, to tick. */
function VariantPicker() {
  const t = useT();
  const ids = useAtomValue(laminateIdsAtom);
  const variants = useAtomValue(comparisonVariantsAtom);
  const snapshots = useAtomValue(snapshotsAtom);
  return (
    <Panel
      className="compare-pick"
      title={
        <>
          {t("comparison.pick")}
          <Info about={t("comparison.pick")}>
            <p>{t("comparison.pick.hint", { max: MAX_VARIANTS })}</p>
            <p>{t("comparison.pin.hint")}</p>
          </Info>
        </>
      }
      tools={<span className="hint">{t("comparison.pick.count", { count: variants.length, max: MAX_VARIANTS })}</span>}
    >
      <div className="compare-ticks">
        {ids.map((id) => (
          <LaminateTicks key={id} id={id} />
        ))}
        {snapshots.length > 0 && (
          <fieldset>
            <legend>{t("compare.snapshots")}</legend>
            {snapshots.map((s) => (
              <div key={s.id} className="compare-leaf">
                <Tick variant={snapshotVariant(s.id)} label={s.name} />
              </div>
            ))}
          </fieldset>
        )}
      </div>
      {variants.length >= MAX_VARIANTS && <p className="hint">{t("comparison.pick.full")}</p>}
    </Panel>
  );
}

/** The project's snapshots: named, dated, renamed and deleted here. */
function SnapshotList() {
  const t = useT();
  const locale = useLocale();
  const snapshots = useAtomValue(snapshotsAtom);
  const rename = useSetAtom(renameSnapshotAtom);
  const remove = useSetAtom(removeSnapshotAtom);
  if (snapshots.length === 0) return null;
  const date = (s: Snapshot) =>
    new Date(s.at).toLocaleString(locale === "de" ? "de-DE" : "en-GB", { dateStyle: "short", timeStyle: "short" });
  return (
    <section className="panel compare-snapshots">
      <h2>
        <Camera size={16} aria-hidden="true" /> {t("compare.snapshots")}
      </h2>
      <ul className="snapshot-list">
        {snapshots.map((s) => (
          <li key={s.id}>
            <input
              type="text"
              value={s.name}
              aria-label={t("compare.snapshot.name")}
              onChange={(e) => rename({ id: s.id, name: e.target.value })}
            />
            <span className="hint">
              {date(s)} · <code>{shortStackNotation(s.laminate.layers.map((l) => l.angle), s.laminate.symmetric, s.laminate.with_middle_layer)}</code> ·{" "}
              {s.load_case.name}
            </span>
            <button
              type="button"
              className="icon-button danger"
              title={t("compare.snapshot.delete")}
              aria-label={t("compare.snapshot.delete")}
              onClick={() => historyStep(t("history.label.snapshots"), () => remove(s.id))}
            >
              <Trash2 size={14} />
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
