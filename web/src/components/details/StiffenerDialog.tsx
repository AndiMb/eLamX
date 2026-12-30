import { useState } from "react";
import { atom, useAtomValue, useStore } from "jotai";
import { Grid2x2Plus } from "lucide-react";
import type { ProfileResult } from "../../lib/generated/ProfileResult";
import type { ProfileSide } from "../../lib/generated/ProfileSide";
import type { Stiffener } from "../../lib/generated/Stiffener";
import type { StiffenerDirection } from "../../lib/generated/StiffenerDirection";
import { historyStep } from "../../lib/history";
import { MODULE_REGISTRY } from "../../lib/moduleRegistry";
import { formatSignificant } from "../../lib/numberFormat";
import { elamx } from "../../lib/wasm";
import { analysesOf, selectAnalysisAtom } from "../../store/analysisAtoms";
import { bucklingInputFamily } from "../../store/bucklingAtoms";
import { deformationInputFamily } from "../../store/deformationAtoms";
import { laminateConfigFamily, laminateIdsAtom } from "../../store/laminateAtoms";
import { vibrationInputFamily } from "../../store/vibrationAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { SafeNumberInput } from "../SafeNumberInput";
import { Explained, Failure, Field } from "./common";
import { DetailDialog } from "./DetailDialog";
import { FieldSelect } from "../Field";

const PLATES = ["buckling", "deformation", "vibration"] as const;
interface Plate {
  length: number;
  width: number;
  stiffeners?: Stiffener[];
}

/** Every plate of the project, whichever laminate it is made of. */
const platesAtom = atom((get) =>
  get(laminateIdsAtom).flatMap((laminateId) =>
    PLATES.flatMap((kind) =>
      get(analysesOf(kind, laminateId)).map(({ name, input }, index) => ({
        kind,
        laminateId,
        index,
        name,
        laminate: get(laminateConfigFamily(laminateId)).name,
        plate: input as Plate,
      })),
    ),
  ),
);

export function StiffenerDialog({ result, name, onClose }: { result: ProfileResult; name: string; onClose: () => void }) {
  const t = useDetailT();
  const locale = useLocale();
  const store = useStore();
  const plates = useAtomValue(platesAtom);
  const [chosen, setChosen] = useState(0);
  const [direction, setDirection] = useState<StiffenerDirection>("x");
  const [position, setPosition] = useState(0);
  const [side, setSide] = useState<ProfileSide>("lower");
  const [error, setError] = useState<string | null>(null);
  const target = plates[chosen];
  if (!target) {
    return (
      <DetailDialog title={t("profile.stiffener.title")} icon={Grid2x2Plus} onClose={onClose}>
        <p>{t("profile.stiffener.noTarget")}</p>
      </DetailDialog>
    );
  }

  // Across the stiffener: the width for one along x.
  const extent = direction === "x" ? target.plate.width : target.plate.length;
  const outside = !(Math.abs(position) <= extent / 2);

  const apply = async () => {
    try {
      const json = await elamx.profile_to_stiffener(JSON.stringify({ section: result.stiffener, name, direction, position, side, extent }));
      const { kind, laminateId, index } = target;
      historyStep(t("profile.stiffener.title"), () => {
        store.set(selectAnalysisAtom, { kind, ownerId: laminateId, index });
        const add = <T extends object>(input: T): T =>
          ({ ...input, stiffeners: [...((input as Partial<Plate>).stiffeners ?? []), JSON.parse(json) as Stiffener] }) as T;
        if (kind === "buckling") store.set(bucklingInputFamily(laminateId), add);
        else if (kind === "deformation") store.set(deformationInputFamily(laminateId), add);
        else store.set(vibrationInputFamily(laminateId), add);
      });
      onClose();
    } catch (thrown) {
      setError(thrown instanceof Error ? thrown.message : String(thrown));
    }
  };

  return (
    <DetailDialog
      title={t("profile.stiffener.title")}
      icon={Grid2x2Plus}
      apply={{ label: t("profile.stiffener.apply"), disabled: outside, run: () => void apply() }}
      onClose={onClose}
    >
      <div className="calc-fields">
        <Field label={t("profile.stiffener.target")} className="full">
          <FieldSelect value={chosen} onChange={(e) => setChosen(Number(e.target.value))}>
            {plates.map((plate, i) => (
              <option key={i} value={i}>
                {plate.laminate} – {plate.name || t(MODULE_REGISTRY[plate.kind].labelKey)}
              </option>
            ))}
          </FieldSelect>
        </Field>
        <Field label={t("profile.stiffener.direction")}>
          <FieldSelect value={direction} onChange={(e) => setDirection(e.target.value as StiffenerDirection)}>
            <option value="x">x</option>
            <option value="y">y</option>
          </FieldSelect>
        </Field>
        <Field label={t("profile.stiffener.position")}>
          <SafeNumberInput value={position} unit="mm" signed onChange={setPosition} />
        </Field>
        <Field label={t("profile.stiffener.side")} className="full">
          <FieldSelect value={side} onChange={(e) => setSide(e.target.value as ProfileSide)}>
            <option value="lower">{t("profile.stiffener.side.true")}</option>
            <option value="upper">{t("profile.stiffener.side.false")}</option>
          </FieldSelect>
        </Field>
        <Explained
          about={t("page.inputs")}
          items={[
            [t("profile.stiffener.target"), t("profile.stiffener.target.tip")],
            [t("profile.stiffener.direction"), t("profile.stiffener.direction.tip")],
            [t("profile.stiffener.position"), t("profile.stiffener.position.tip")],
            [t("profile.stiffener.side"), t("profile.stiffener.side.tip")],
          ]}
        />
      </div>
      {outside && <p className="error">{t("profile.stiffener.outside", { value: formatSignificant(extent / 2, 5, locale) })}</p>}
      {error && <Failure thrown={error} />}
    </DetailDialog>
  );
}
