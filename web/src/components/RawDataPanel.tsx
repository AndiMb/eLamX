import { useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { atom, useAtomValue, useStore } from "jotai";
import { Braces, FileSpreadsheet, X } from "lucide-react";
import { laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { formatConfigFamily } from "../store/formatAtoms";
import { tableExportSettingsAtom } from "../store/settingsAtoms";
import { csvOptions, fileNameOf } from "../lib/export/tableExport";
import type { TableModel } from "../lib/export/table";
import type { QuantityCategory } from "../lib/units";
import { createQuantityFormatter } from "../lib/quantityFormat";
import { formatRaw, NO_VALUE } from "../lib/numberFormat";
import { MODULE_REGISTRY, type ModuleType } from "../lib/moduleRegistry";
import { MODULE_VIEWS } from "../modules";
import { bucklingRawData, cltRawData, combinedCsv, genericRawData, rawJson, type Names, type RawData } from "../lib/rawData";
import { saveFile } from "../lib/saveFile";
import { lastCall, subscribeLastCalls } from "../lib/wasm";
import { BlockMath } from "./Math";
import { TableActions } from "./TableActions";
import { Tabs } from "./Tabs";
import { useLocale, useT } from "../i18n";

/** More than this in one element makes the page slow; the file has it all. */
const MAX_JSON_CHARS = 200_000;

/** More rows than anybody reads through; the files have them all. */
const MAX_ROWS = 200;

type Tab = "input" | "intermediate" | "result" | "formulas" | "json";

/** What the sheet shows: tables by part, formulas, and the JSON of it all. */
export interface RawDataContent {
  raw: RawData;
  /** Written out only when it is looked at or saved. */
  json: () => string;
}

/** Everything behind the numbers of a laminate's page. */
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
  const config = useAtomValue(laminateConfigFamily(laminateId));
  const materials = useAtomValue(materialsAtom);

  const view = MODULE_VIEWS[moduleId];
  const source = view.scope === "laminate" ? view.raw : undefined;
  const entry = source?.entry ?? "compute_clt";
  const slot = useAtomValue(useMemo(() => atom((get) => source?.slot?.(get, laminateId) ?? laminateId), [source, laminateId]));
  const call = useSyncExternalStore(subscribeLastCalls, () => lastCall(entry, slot));
  const title = t(MODULE_REGISTRY[moduleId].labelKey);

  const data = useMemo((): RawDataContent | null => {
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
    const json = () =>
      rawJson({
        calculation: `${config.name} – ${title}`,
        version: import.meta.env.VITE_ELAMX_VERSION,
        build: import.meta.env.VITE_ELAMX_BUILD,
        request,
        response,
      });
    return { raw, json };
  }, [call, entry, materials, config, title, t, locale]);

  return <RawDataSheet subject={config.name} title={title} data={data} onClose={onClose} />;
}

/**
 * The view itself - one button, the same on every calculation, the same tabs
 * behind it, and two files that hold all of it.
 */
export function RawDataSheet({
  subject,
  title,
  data,
  empty,
  onClose,
}: {
  /** Which laminate, or which analysis of the project. */
  subject: string;
  title: string;
  data: RawDataContent | null;
  /** Said while there is no data; without it, that there is no result. */
  empty?: ReactNode;
  onClose: () => void;
}) {
  const t = useT();
  const locale = useLocale();
  const store = useStore();
  const dialog = useRef<HTMLDialogElement>(null);
  const [chosen, setChosen] = useState<Tab>("result");

  useEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    return () => element?.close();
  }, []);

  const fileBase = subject === title ? title : `${subject}-${title}`;
  const formats = (c: QuantityCategory) => store.get(formatConfigFamily(c));

  const saveCsv = async () => {
    if (!data) return;
    const csv = combinedCsv(data.raw, csvOptions(store.get(tableExportSettingsAtom), locale, formats));
    // The byte-order mark is for Excel, as in saveTableCsv.
    await saveFile(new Blob([`\uFEFF${csv}`], { type: "text/csv;charset=utf-8" }), fileNameOf(fileBase, "csv"), ["csv"]);
  };
  const saveJson = async () => {
    if (!data) return;
    await saveFile(new Blob([data.json()], { type: "application/json" }), fileNameOf(fileBase, "json"), ["json"]);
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
              {subject === title ? title : `${subject} · ${title}`}
            </small>
          </h2>
          <button type="button" className="icon-button" onClick={onClose} aria-label={t("raw.close")} title={t("raw.close")}>
            <X size={20} />
          </button>
        </header>
        {!data ? (
          <div className="hint raw-data-body">{empty ?? t("raw.none")}</div>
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
              {tab === "json" && <JsonText text={data.json} />}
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

function JsonText({ text: write }: { text: () => string }) {
  const t = useT();
  const text = useMemo(() => write(), [write]);
  return (
    <>
      <pre className="raw-json">{text.slice(0, MAX_JSON_CHARS)}</pre>
      {text.length > MAX_JSON_CHARS && <p className="hint">{t("raw.jsonCut")}</p>}
    </>
  );
}

function RawTable({ table }: { table: TableModel }) {
  const t = useT();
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
            {table.rows.slice(0, MAX_ROWS).map((row, r) => (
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
      {table.rows.length > MAX_ROWS && <p className="hint">{t("rawData.rowsCut", { shown: MAX_ROWS, count: table.rows.length })}</p>}
    </section>
  );
}
