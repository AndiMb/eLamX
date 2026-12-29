import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { useAtomValue, useStore } from "jotai";
import { Braces, FileSpreadsheet, X } from "lucide-react";
import { laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { formatConfigFamily } from "../store/formatAtoms";
import { envelopeChoiceFamily, laminateEnvelopeKey } from "../store/laminateEnvelopeAtoms";
import { tableExportSettingsAtom } from "../store/settingsAtoms";
import { csvOptions, fileNameOf } from "../lib/export/tableExport";
import type { TableModel } from "../lib/export/table";
import type { QuantityCategory } from "../lib/units";
import { createQuantityFormatter } from "../lib/quantityFormat";
import { formatRaw, NO_VALUE } from "../lib/numberFormat";
import { MODULE_REGISTRY, type ModuleType } from "../lib/moduleRegistry";
import { bucklingRawData, cltRawData, combinedCsv, genericRawData, rawJson, type Names, type RawData } from "../lib/rawData";
import { saveFile } from "../lib/saveFile";
import { lastCall, subscribeLastCalls } from "../lib/wasm";
import { BlockMath } from "./Math";
import { TableActions } from "./TableActions";
import { Tabs } from "./Tabs";
import { useLocale, useT } from "../i18n";

type EntryPoint = Parameters<typeof lastCall>[0];

/** The core call behind each calculation. The export has none of its own: it
 *  writes the laminate, so its raw data is the ply calculation's. */
const CALLS: Partial<Record<ModuleType, EntryPoint>> = {
  clt: "compute_clt",
  export: "compute_clt",
  lastPlyFailure: "compute_last_ply_failure",
  buckling: "compute_buckling",
  deformation: "compute_deformation",
  vibration: "compute_vibration",
  cutout: "compute_cutout",
  pressureVessel: "compute_pressure_vessel",
  springIn: "compute_spring_in",
  laminateFailure: "compute_laminate_envelope",
};

/** More than this in one element makes the page slow; the file has it all. */
const MAX_JSON_CHARS = 200_000;

type Tab = "input" | "intermediate" | "result" | "formulas" | "json";

/**
 * Everything behind the numbers of a page - one button, the same on every
 * calculation, the same tabs behind it, and two files that hold all of it.
 */
export function RawDataPanel({
  laminateId,
  moduleId,
  onClose,
}: {
  laminateId: string;
  moduleId: ModuleType;
  onClose: () => void;
}) {
  const t = useT();
  const locale = useLocale();
  const store = useStore();
  const dialog = useRef<HTMLDialogElement>(null);
  const config = useAtomValue(laminateConfigFamily(laminateId));
  const materials = useAtomValue(materialsAtom);
  const [chosen, setChosen] = useState<Tab>("result");

  const entry = CALLS[moduleId] ?? "compute_clt";
  const envelope = useAtomValue(envelopeChoiceFamily(laminateId));
  const slot =
    entry === "compute_laminate_envelope" ? laminateEnvelopeKey(laminateId, envelope.kind, envelope.resolution) : laminateId;
  const call = useSyncExternalStore(subscribeLastCalls, () => lastCall(entry, slot));

  useEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    return () => element?.close();
  }, []);

  const data = useMemo(() => {
    if (!call) return null;
    const args: unknown[] = call.args.map((a) => (typeof a === "string" ? JSON.parse(a) : a));
    const request = args.length === 1 ? args[0] : args;
    const response: unknown = JSON.parse(call.value);
    const names: Names = {
      materials: Object.fromEntries(materials.map((m) => [m.id, m.name])),
      layers: Object.fromEntries(config.layers.map((l) => [l.id, l.name])),
    };
    const context = { t, locale };
    const raw: RawData =
      entry === "compute_clt"
        ? cltRawData(request as Parameters<typeof cltRawData>[0], response as Parameters<typeof cltRawData>[1], names, context)
        : entry === "compute_buckling"
          ? bucklingRawData(
              request as Parameters<typeof bucklingRawData>[0],
              response as Parameters<typeof bucklingRawData>[1],
              names,
              context,
            )
          : genericRawData(request, response, t);
    return { request, response, raw };
  }, [call, entry, materials, config.layers, t, locale]);

  const title = t(MODULE_REGISTRY[moduleId].labelKey);
  const fileBase = `${config.name}-${title}`;
  const formats = (c: QuantityCategory) => store.get(formatConfigFamily(c));

  const json = () =>
    data
      ? rawJson({
          calculation: `${config.name} – ${title}`,
          version: import.meta.env.VITE_ELAMX_VERSION,
          build: import.meta.env.VITE_ELAMX_BUILD,
          request: data.request,
          response: data.response,
        })
      : "";

  const saveCsv = async () => {
    if (!data) return;
    const csv = combinedCsv(data.raw, csvOptions(store.get(tableExportSettingsAtom), locale, formats));
    // The byte-order mark is for Excel, as in saveTableCsv.
    await saveFile(new Blob([`\uFEFF${csv}`], { type: "text/csv;charset=utf-8" }), fileNameOf(fileBase, "csv"), ["csv"]);
  };
  const saveJson = async () => {
    await saveFile(new Blob([json()], { type: "application/json" }), fileNameOf(fileBase, "json"), ["json"]);
  };

  const tabs: { id: Tab; label: string }[] = [
    { id: "input", label: t("raw.input") },
    ...(data?.raw.sections.some((s) => s.id === "intermediate") ? [{ id: "intermediate" as const, label: t("raw.intermediate") }] : []),
    { id: "result", label: t("raw.result") },
    ...(data && data.raw.formulas.length > 0 ? [{ id: "formulas" as const, label: t("raw.formulas") }] : []),
    { id: "json", label: "JSON" },
  ];
  const tab = tabs.some((entryTab) => entryTab.id === chosen) ? chosen : "result";
  const section = data?.raw.sections.find((s) => s.id === tab);

  return (
    <dialog
      ref={dialog}
      className="raw-data"
      aria-labelledby="raw-data-title"
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => {
        if (e.target === dialog.current) onClose();
      }}
    >
      <div className="raw-data-sheet">
        <header className="raw-data-head">
          <h2 id="raw-data-title">
            {t("raw.title")}
            <small>
              {config.name} · {title}
            </small>
          </h2>
          <button type="button" className="icon-button" onClick={onClose} aria-label={t("raw.close")} title={t("raw.close")}>
            <X size={20} />
          </button>
        </header>
        {!data ? (
          <p className="hint raw-data-body">{t("raw.none")}</p>
        ) : (
          <>
            <Tabs label={t("raw.title")} tabs={tabs} value={tab} onChange={setChosen} />
            <div className="raw-data-body" key={tab}>
              {section?.tables.map((table, i) => (
                <RawTable key={`${i}-${table.title}`} table={table} />
              ))}
              {tab === "formulas" &&
                data.raw.formulas.map((formula) => (
                  <section className="raw-formula" key={formula.title}>
                    <h3>{formula.title}</h3>
                    <BlockMath math={formula.tex} />
                    {formula.substituted && <BlockMath math={formula.substituted} />}
                    {formula.note && <p className="hint">{formula.note}</p>}
                  </section>
                ))}
              {tab === "json" && <JsonText text={json()} />}
            </div>
          </>
        )}
        <footer className="raw-data-actions">
          <button type="button" onClick={() => void saveCsv()} disabled={!data}>
            <FileSpreadsheet size={16} aria-hidden="true" /> {t("raw.saveCsv")}
          </button>
          <button type="button" onClick={() => void saveJson()} disabled={!data}>
            <Braces size={16} aria-hidden="true" /> {t("raw.saveJson")}
          </button>
        </footer>
      </div>
    </dialog>
  );
}

function JsonText({ text }: { text: string }) {
  const t = useT();
  return (
    <>
      <pre className="raw-json">{text.slice(0, MAX_JSON_CHARS)}</pre>
      {text.length > MAX_JSON_CHARS && <p className="hint">{t("raw.jsonCut")}</p>}
    </>
  );
}

function RawTable({ table }: { table: TableModel }) {
  const locale = useLocale();
  const store = useStore();
  const columns = table.columns.map((column) => {
    const formatter = column.category
      ? createQuantityFormatter(column.category, store.get(formatConfigFamily(column.category)), locale)
      : null;
    return {
      header: formatter?.unit ? `${column.label} [${formatter.unit}]` : column.label,
      text: (v: number) =>
        column.decimals === 0 ? String(v) : formatRaw(formatter ? formatter.convert(v) : v, locale),
    };
  });
  return (
    <section className="raw-table">
      <div className="raw-table-head">
        <h3>{table.title}</h3>
        <TableActions table={() => table} name={fileNameOf(table.title, "csv")} />
      </div>
      <div className="raw-table-scroll">
        <table className="data-table">
          <thead>
            <tr>
              {columns.map((c, i) => (
                <th key={table.columns[i].key} className={typeof table.rows[0]?.[i] === "number" ? "num" : undefined}>
                  {c.header}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {table.rows.map((row, r) => (
              <tr key={r}>
                {row.map((cell, i) => (
                  <td key={table.columns[i].key} className={typeof cell === "number" ? "num" : undefined}>
                    {cell === null ? NO_VALUE : typeof cell === "number" ? columns[i].text(cell) : cell}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
