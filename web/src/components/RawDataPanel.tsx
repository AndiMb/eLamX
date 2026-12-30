import { useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { atom, useAtomValue, useStore } from "jotai";
import { selectAtom } from "jotai/utils";
import equal from "fast-deep-equal";
import { Braces, FileSpreadsheet, X } from "lucide-react";
import { laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { formatConfigFamily } from "../store/formatAtoms";
import { tableExportSettingsAtom } from "../store/settingsAtoms";
import { csvOptions, fileNameOf } from "../lib/export/tableExport";
import type { TableModel } from "../lib/export/table";
import type { QuantityCategory } from "../lib/units";
import { formatRaw, NO_VALUE } from "../lib/numberFormat";
import { MODULE_REGISTRY, type ModuleType } from "../lib/moduleRegistry";
import { MODULE_VIEWS } from "../modules";
import type { RawSource } from "../modules/types";
import { batchClient, type BatchHandle } from "../lib/batchClient";
import type { BucklingRequest } from "../lib/generated/BucklingRequest";
import type { RawData } from "../lib/generated/RawData";
import type { BucklingResponse, CltRequest, CltResponse } from "../lib/types";
import { bucklingFormulas, cltFormulas } from "../lib/rawData";
import { rawChoice } from "../lib/rawChoice";
import { withSmallestReserve } from "../lib/rawReserve";
import { jsonTables, quantityTables, rawFile, tablesCsv } from "../lib/rawTables";
import { saveFile } from "../lib/saveFile";
import { elamx, lastCall, subscribeLastCalls } from "../lib/wasm";
import { BlockMath } from "./Math";
import { TableActions } from "./TableActions";
import { Tabs } from "./Tabs";
import { useLocale, useT } from "../i18n";
import "./RawDataPanel.css";

/** More than this in one element makes the page slow; the file has it all. */
const MAX_JSON_CHARS = 200_000;

type Tab = "input" | "quantities" | "answer" | "formulas" | "json";

/** What a table shows of itself; a system matrix would stop the browser. */
const MAX_ROWS = 200;
const MAX_COLUMNS = 60;

/** The plate solvers have more than anyone wants unasked. */
const LARGE: readonly string[] = ["compute_buckling", "compute_vibration", "compute_deformation"];

type Loaded = { of: unknown; data: RawData } | { of: unknown; error: string };

/** Asks for the raw data as long as the panel is open, and again when what
 *  they are about changes. Null while there is none yet. */
function useRawData(source: RawSource, ownerId: string, large: boolean): { asked: boolean; loaded: Loaded | null } {
  const entry = "entry" in source ? source.entry : null;
  const slot = useAtomValue(
    useMemo(() => atom((get) => ("entry" in source ? (source.slot?.(get, ownerId) ?? ownerId) : ownerId)), [source, ownerId]),
  );
  const ask = useAtomValue(
    useMemo(() => atom((get) => ({ run: "ask" in source ? source.ask(get, ownerId) : null })), [source, ownerId]),
  ).run;
  const call = useSyncExternalStore(subscribeLastCalls, () => (entry ? lastCall(entry, slot) : null));

  const question = useMemo(() => {
    if (ask) return { run: ask, cancel: () => {} };
    if (!entry || !call) return null;
    const request = String(call.args[0]);
    const options = { matrices: large, eigenvectors: large };
    if (entry !== "optimize") return { run: () => elamx.compute_raw(entry, request, options), cancel: () => {} };
    // Off the interactive worker, and stopped with the panel: a search can
    // take minutes.
    const search: { job?: BatchHandle } = {};
    return {
      run: async () => {
        search.job = batchClient.run({ kind: "call", fn: "compute_raw", args: [entry, request, JSON.stringify(options)] });
        return (await search.job.promise) ?? "";
      },
      cancel: () => search.job?.cancel(),
    };
  }, [ask, entry, call, large]);

  const [loaded, setLoaded] = useState<Loaded | null>(null);
  useEffect(() => {
    if (!question) return;
    let current = true;
    question.run().then(
      (json) => current && setLoaded({ of: question, data: withSmallestReserve(JSON.parse(json) as RawData) }),
      (error: unknown) => current && setLoaded({ of: question, error: error instanceof Error ? error.message : String(error) }),
    );
    return () => {
      current = false;
      question.cancel();
    };
  }, [question]);
  return { asked: question !== null, loaded: loaded?.of === question ? loaded : null };
}

const CLT: RawSource = { entry: "compute_clt" };

/**
 * Everything behind the numbers of a page - one button, the same on every
 * calculation, the same tabs behind it, and two files that hold all of it.
 *
 * All of it is the core's own account of the calculation (`compute_raw`), so
 * a new calculation needs nothing here.
 */
export function RawDataPanel({
  moduleId,
  ownerId,
  onClose,
}: {
  moduleId: ModuleType;
  /** The laminate or material; "" for a page about the project. */
  ownerId: string;
  onClose: () => void;
}) {
  const t = useT();
  const materials = useAtomValue(materialsAtom);
  const [large, setLarge] = useState(false);

  const view = MODULE_VIEWS[moduleId];
  const page = view.raw ?? CLT;
  const also = useAtomValue(
    useMemo(() => selectAtom(atom((get) => ("also" in page ? page.also?.filter((a) => a.active(get, ownerId)) : []) ?? []), (a) => a, equal), [page, ownerId]),
  );
  const [chosen, setChosen] = useState<string | null>(null);
  const slot = useAtomValue(
    useMemo(() => atom((get) => ("entry" in page ? page.slot?.(get, ownerId) : undefined) ?? ownerId), [page, ownerId]),
  );
  const entry = useSyncExternalStore(subscribeLastCalls, () =>
    "entry" in page ? rawChoice(page.entry, also, chosen, (e) => lastCall(e, e === page.entry ? slot : ownerId) !== null) : null,
  );
  const source = useMemo<RawSource>(() => ("entry" in page && entry !== null && entry !== page.entry ? { entry } : page), [entry, page]);
  const layup = useAtomValue(useMemo(() => atom((get) => (view.scope === "laminate" ? get(laminateConfigFamily(ownerId)) : null)), [view, ownerId]));
  const { asked, loaded } = useRawData(source, ownerId, large);
  const data = loaded && "data" in loaded ? loaded.data : null;

  const names = useMemo(
    () => Object.fromEntries([...materials, ...(layup?.layers ?? [])].map((named) => [named.id, named.name || named.id])),
    [materials, layup],
  );
  const again = asked && !loaded && "entry" in source && source.entry === "optimize";
  return (
    <RawDataSheet
      subject={layup?.name ?? materials.find((m) => m.id === ownerId)?.name}
      title={t(MODULE_REGISTRY[moduleId].labelKey)}
      data={data}
      names={names}
      empty={
        loaded && "error" in loaded ? (
          <p className="error">{t("rawData.failed", { message: loaded.error })}</p>
        ) : (
          <>
            <p className="hint">{t(asked ? "rawData.computing" : "raw.none")}</p>
            {again && <p className="hint">{t("rawData.again")}</p>}
          </>
        )
      }
      onClose={onClose}
    >
      {also.some((a) => !a.instead) && "entry" in page && (
        <label>
          {t("rawData.of")}{" "}
          <select value={"entry" in source ? source.entry : page.entry} onChange={(e) => setChosen(e.target.value)}>
            <option value={page.entry}>{t(MODULE_REGISTRY[moduleId].labelKey)}</option>
            {also.map((a) => (
              <option key={a.entry} value={a.entry}>
                {t(a.label)}
              </option>
            ))}
          </select>
        </label>
      )}
      {data && LARGE.includes(data.method) && (
        <label className="checkbox" title={t("rawData.large.hint")}>
          <input type="checkbox" checked={large} onChange={(e) => setLarge(e.target.checked)} /> {t("rawData.large")}
        </label>
      )}
    </RawDataSheet>
  );
}

const NO_NAMES: Record<string, string> = {};

/** The view itself, for whatever hands out a core's `RawData`. */
export function RawDataSheet({
  subject,
  title,
  data,
  names = NO_NAMES,
  empty,
  children,
  onClose,
}: {
  /** Which laminate or material, or which analysis of the project. */
  subject?: string;
  title: string;
  data: RawData | null;
  /** What the ids in it are called. */
  names?: Record<string, string>;
  /** Said while there is no data. */
  empty: ReactNode;
  /** Options, above the tables. */
  children?: ReactNode;
  onClose: () => void;
}) {
  const t = useT();
  const locale = useLocale();
  const store = useStore();
  const dialog = useRef<HTMLDialogElement>(null);
  const [chosen, setChosen] = useState<Tab>("quantities");

  useEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    return () => element?.close();
  }, []);

  const owner = subject && subject !== title ? subject : null;
  const calculation = owner ? `${owner} – ${title}` : title;
  const fileBase = calculation.replace(" – ", "-");

  const shown = useMemo(() => {
    if (!data) return null;
    const context = { t, locale, names };
    return {
      quantities: quantityTables(data.quantities, context),
      input: jsonTables(data.input, t("raw.request"), context),
      answer: jsonTables(data.result, t("raw.response"), context),
      formulas:
        data.method === "compute_clt"
          ? cltFormulas(data.input as CltRequest, data.result as CltResponse, names, context)
          : data.method === "compute_buckling"
            ? bucklingFormulas(data.input as BucklingRequest, data.result as BucklingResponse, context)
            : [],
    };
  }, [data, names, t, locale]);

  const json = () =>
    data
      ? rawFile(data, {
          calculation,
          version: import.meta.env.VITE_ELAMX_VERSION,
          build: import.meta.env.VITE_ELAMX_BUILD,
        })
      : "";

  const saveCsv = async () => {
    if (!shown) return;
    const formats = (c: QuantityCategory) => store.get(formatConfigFamily(c));
    const options = csvOptions(store.get(tableExportSettingsAtom), locale, formats);
    const csv = tablesCsv([...shown.input, ...shown.quantities, ...shown.answer], options);
    // The byte-order mark is for Excel, as in saveTableCsv.
    await saveFile(new Blob([`\uFEFF${csv}`], { type: "text/csv;charset=utf-8" }), fileNameOf(fileBase, "csv"), ["csv"]);
  };
  const saveJson = async () => {
    await saveFile(new Blob([json()], { type: "application/json" }), fileNameOf(fileBase, "json"), ["json"]);
  };

  const tabs: { id: Tab; label: string }[] = [
    { id: "quantities", label: t("rawData.quantities") },
    { id: "input", label: t("raw.input") },
    { id: "answer", label: t("rawData.answer") },
    ...(shown && shown.formulas.length > 0 ? [{ id: "formulas" as const, label: t("raw.formulas") }] : []),
    { id: "json", label: "JSON" },
  ];
  const tab = tabs.some((entryTab) => entryTab.id === chosen) ? chosen : "quantities";
  const tables = shown && (tab === "quantities" || tab === "input" || tab === "answer") ? shown[tab] : [];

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
            <small>{owner ? `${owner} · ${title}` : title}</small>
          </h2>
          <button type="button" className="icon-button" onClick={onClose} aria-label={t("raw.close")} title={t("raw.close")}>
            <X size={20} />
          </button>
        </header>
        {!data || !shown ? (
          <div className="raw-data-body">
            <div className="raw-data-about">{children}</div>
            <div role="status">{empty}</div>
          </div>
        ) : (
          <>
            <Tabs label={t("raw.title")} tabs={tabs} value={tab} onChange={setChosen} />
            <div className="raw-data-body" key={tab}>
              {tab === "quantities" && (
                <div className="raw-data-about">
                  <p className="hint">{t("rawData.units", { version: data.core.version, java: data.core.java_reference })}</p>
                  {children}
                  {data.notes.length > 0 && (
                    <ul className="hint raw-data-notes">
                      {data.notes.map((note) => (
                        <li key={note.en}>{note[locale]}</li>
                      ))}
                    </ul>
                  )}
                </div>
              )}
              {tables.map((table, i) => (
                <RawTable key={`${i}-${table.title}`} table={table} />
              ))}
              {tab === "formulas" &&
                shown.formulas.map((formula) => (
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
  const t = useT();
  const locale = useLocale();
  const columns = table.columns.slice(0, MAX_COLUMNS);
  const rows = table.rows.slice(0, MAX_ROWS);
  const numeric = columns.map((_, i) => rows.some((row) => typeof row[i] === "number"));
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
              {columns.map((column, i) => (
                <th key={column.key} className={numeric[i] ? "num" : undefined}>
                  {column.label}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, r) => (
              <tr key={r}>
                {columns.map((column, i) => {
                  const cell = row[i];
                  return (
                    <td key={column.key} className={numeric[i] ? "num" : undefined}>
                      {cell === null ? NO_VALUE : typeof cell === "number" ? formatRaw(cell, locale) : cell}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {(columns.length < table.columns.length || rows.length < table.rows.length) && (
        <p className="hint">
          {t("rawData.cut", {
            rows: rows.length,
            allRows: table.rows.length,
            columns: columns.length,
            allColumns: table.columns.length,
          })}
        </p>
      )}
    </section>
  );
}
