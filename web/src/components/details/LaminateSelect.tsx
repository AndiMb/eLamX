import { atom, useAtomValue } from "jotai";
import { laminateConfigFamily, laminateIdsAtom } from "../../store/laminateAtoms";
import { useDetailT } from "../../i18n/details";
import { Field } from "./common";
import { FieldSelect } from "../Field";

const laminatesAtom = atom((get) => get(laminateIdsAtom).map((id) => ({ id, name: get(laminateConfigFamily(id)).name })));

/** A second laminate; null stands for the one the page is about. */
export function LaminateSelect({
  label,
  own,
  value,
  onChange,
  className,
}: {
  label: string;
  own: string;
  value: string | null;
  onChange: (id: string | null) => void;
  className?: string;
}) {
  const t = useDetailT();
  const laminates = useAtomValue(laminatesAtom);
  const others = laminates.filter((l) => l.id !== own);
  const gone = value !== null && value !== own && !others.some((l) => l.id === value);
  return (
    <Field label={label} className={className}>
      <FieldSelect value={value === own ? "" : (value ?? "")} onChange={(e) => onChange(e.target.value || null)}>
        <option value="">{t("page.sameLaminate", { name: laminates.find((l) => l.id === own)?.name ?? "" })}</option>
        {others.map((l) => (
          <option key={l.id} value={l.id}>
            {l.name}
          </option>
        ))}
        {gone && <option value={value}>{t("page.missingLaminate")}</option>}
      </FieldSelect>
    </Field>
  );
}
