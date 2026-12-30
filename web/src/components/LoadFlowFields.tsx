import { DOF_NAMES, LOAD_FIELDS } from "../lib/constants";
import { SafeNumberInput } from "./SafeNumberInput";
import { Sym } from "./Sym";

/** The six load flows and moments of a calculation that has its own, three to
 *  a row as in the equation of the laminate. */
export function LoadFlowFields({
  values,
  onChange,
}: {
  values: Record<(typeof LOAD_FIELDS)[number], number>;
  onChange: (field: (typeof LOAD_FIELDS)[number], value: number) => void;
}) {
  return (
    <>
      {LOAD_FIELDS.map((field, i) => (
        <label key={field} className="third">
          <span>
            <Sym {...DOF_NAMES[i].load} /> {i < 3 ? "[N/mm]" : "[N]"}
          </span>
          <SafeNumberInput value={values[field]} signed onChange={(v) => onChange(field, v)} />
        </label>
      ))}
    </>
  );
}
