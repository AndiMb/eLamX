import { useId, useState } from "react";
import { useAtom, useAtomValue } from "jotai";
import { Check, Delete } from "lucide-react";
import { laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { expandedStack, parseLayup, shortStackNotation } from "../lib/angleStack";
import { appendPlies, applyLayup, dropLastPly, type NewPlies } from "../lib/layupEdit";
import { historyStep } from "../lib/history";
import { useReportInvalid } from "./useReportInvalid";
import { useT } from "../i18n";

/** The angles nearly every laminate is made of, one press each. */
const KEYS: { label: string; angles: number[] }[] = [
  { label: "0°", angles: [0] },
  { label: "+45°", angles: [45] },
  { label: "−45°", angles: [-45] },
  { label: "±45°", angles: [45, -45] },
  { label: "90°", angles: [90] },
];

/**
 * The whole laminate as one line, to read and to write: `[0/±45/90]s`.
 *
 * It is how laminates are written down anyway, and one field instead of a
 * row per ply. The keys below it do the same without a keyboard, because the
 * characters it takes are spread over three pages of a phone's.
 */
export function LayupNotation({ laminateId }: { laminateId: string }) {
  const t = useT();
  const id = useId();
  const [config, setConfig] = useAtom(laminateConfigFamily(laminateId));
  const materials = useAtomValue(materialsAtom);
  // The text while it is being edited; null shows the laminate as it is.
  const [draft, setDraft] = useState<string | null>(null);

  const notation = shortStackNotation(
    config.layers.map((l) => l.angle),
    config.symmetric,
    config.withMiddleLayer,
  );
  const parsed = draft === null || draft === notation ? null : parseLayup(draft);
  const changed = draft !== null && draft !== notation;
  const failed = parsed && !parsed.ok ? parsed : null;

  useReportInvalid(failed !== null);

  const options: NewPlies = {
    newId: () => crypto.randomUUID(),
    plyName: (index) => t("default.layerName", { nr: index + 1 }),
    materialId: materials[0]?.id ?? "",
  };

  const commit = () => {
    if (parsed?.ok) {
      historyStep(t("history.label.notation"), () => setConfig((c) => applyLayup(c, parsed.layup, options)));
    }
    // An unreadable text stays, with its message, until it is corrected.
    if (!failed) setDraft(null);
  };
  const press = (label: string, angles: number[] | null) => {
    setDraft(null);
    historyStep(label, () => setConfig((c) => (angles ? appendPlies(c, angles, options) : dropLastPly(c))));
  };

  const preview = parsed?.ok
    ? expandedStack(parsed.layup.angles.map(() => 0), parsed.layup.symmetric, parsed.layup.symmetric && parsed.layup.withMiddleLayer).plies
    : null;

  return (
    <div className="layup-notation">
      <label htmlFor={id}>{t("notation.label")}</label>
      <div className="layup-notation-field">
        <input
          id={id}
          type="text"
          inputMode="text"
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          placeholder="[0/±45/90]s"
          value={draft ?? notation}
          aria-invalid={failed !== null}
          aria-describedby={`${id}-hint`}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
            if (e.key === "Escape") setDraft(null);
          }}
        />
        {changed && (
          <button
            type="button"
            className="primary"
            disabled={failed !== null}
            // The blur would apply it first and take the button away.
            onPointerDown={(e) => e.preventDefault()}
            onClick={commit}
          >
            <Check size={16} aria-hidden="true" /> {t("notation.apply")}
          </button>
        )}
      </div>
      <p id={`${id}-hint`} className={failed ? "hint notation-error" : "hint"} role="status">
        {failed
          ? t(`paste.error.${failed.error}`, { at: failed.at + 1 })
          : preview !== null
            ? t(preview === 1 ? "context.plies.one" : "context.plies", { count: preview })
            : t("notation.hint")}
      </p>
      <div className="layup-keys" role="group" aria-label={t("notation.keys")}>
        {KEYS.map((key) => (
          <button key={key.label} type="button" onClick={() => press(t("history.label.added"), key.angles)}>
            {key.label}
          </button>
        ))}
        <button
          type="button"
          onClick={() => press(t("history.label.deleted"), null)}
          disabled={config.layers.length === 0}
          aria-label={t("notation.dropLast")}
          title={t("notation.dropLast")}
        >
          <Delete size={18} aria-hidden="true" />
        </button>
        <label className="layup-symmetric">
          <input
            type="checkbox"
            checked={config.symmetric}
            onChange={(e) =>
              setConfig((c) => ({
                ...c,
                symmetric: e.target.checked,
                withMiddleLayer: e.target.checked ? c.withMiddleLayer : false,
              }))
            }
          />
          {t("layers.symmetric")}
        </label>
      </div>
    </div>
  );
}
