import { useState } from "react";
import { useAtom } from "jotai";
import { FlaskConical } from "lucide-react";
import type { CouponInput } from "../../lib/generated/CouponInput";
import type { StrengthBasis } from "../../lib/generated/StrengthBasis";
import { historyStep } from "../../lib/history";
import { formatEditable } from "../../lib/numberFormat";
import { strengthSymbol, TEST_STRENGTHS, strengthOf, type TestStrength } from "../../lib/details/strengths";
import type { MaterialDto } from "../../lib/types";
import { elamx } from "../../lib/wasm";
import { materialsAtom } from "../../store/materialsAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { ResultValue, ResultValues } from "../CalculationPage";
import { QuantityDisplay } from "../QuantityDisplay";
import { SafeNumberInput } from "../SafeNumberInput";
import { useFollowing } from "../useFollowing";
import { Explained, Failure, Field, FieldText } from "./common";
import { DetailDialog } from "./DetailDialog";
import { FieldSelect } from "../Field";

/** A strength from tests into a copy of a material: the calculation that used
 *  the old one stays what it was. */
export function TakeOverDialog({ input, testName, onClose }: { input: CouponInput; testName: string; onClose: () => void }) {
  const t = useDetailT();
  const locale = useLocale();
  const [materials, setMaterials] = useAtom(materialsAtom);
  const [materialId, setMaterialId] = useState(materials[0]?.id ?? "");
  const [strength, setStrength] = useState<TestStrength>("r_par_ten");
  const [basis, setBasis] = useState<StrengthBasis>("b");
  const [factor, setFactor] = useState(1);
  const [typedName, setTypedName] = useState<string | null>(null);
  const [id] = useState(() => crypto.randomUUID());
  const material = materials.find((m) => m.id === materialId);

  // What was done to which strength belongs in the name: the copy is all that
  // is seen of it in a layup.
  const symbol = strengthSymbol(strength, locale);
  const name = typedName ?? `${material?.name ?? ""} [${symbol}: ${t(`tests.takeOver.basis.${basis}`)}${factor === 1 ? "" : ` × ${formatEditable(factor, locale)}`}]`;
  const request = material ? JSON.stringify({ input, material, take_over: { strength, basis, factor, test_name: testName, id, name } }) : null;
  const { key, value: copy, error } = useFollowing(request, async () => JSON.parse(await elamx.take_over_strength(request!)) as MaterialDto);
  const failed = key === request && error !== null ? (error instanceof Error ? error.message : String(error)) : null;
  const ready = key === request && !failed ? copy : null;

  if (!material) {
    return (
      <DetailDialog title={t("tests.take.title")} icon={FlaskConical} onClose={onClose}>
        <p>{t("tests.takeOver.nomaterial")}</p>
      </DetailDialog>
    );
  }
  return (
    <DetailDialog
      title={t("tests.take.title")}
      icon={FlaskConical}
      apply={{
        label: t("page.addMaterial"),
        disabled: !ready || name.trim() === "",
        run: () => {
          if (!ready) return;
          historyStep(t("tests.take.title"), () => setMaterials((all) => [...all, ready]));
          onClose();
        },
      }}
      onClose={onClose}
    >
      <div className="calc-fields">
        <Field label={t("tests.take.material")} className="full">
          <FieldSelect value={materialId} onChange={(e) => setMaterialId(e.target.value)}>
            {materials.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </FieldSelect>
        </Field>
        <Field label={t("tests.take.target")}>
          <FieldSelect value={strength} onChange={(e) => setStrength(e.target.value as TestStrength)}>
            {TEST_STRENGTHS.map((s) => (
              <option key={s.id} value={s.id}>
                {strengthSymbol(s.id, locale)}
              </option>
            ))}
          </FieldSelect>
        </Field>
        <Field label={t("tests.take.basis")}>
          <FieldSelect value={basis} onChange={(e) => setBasis(e.target.value as StrengthBasis)}>
            {(["mean", "b", "a"] as const).map((b) => (
              <option key={b} value={b}>
                {t(`tests.takeOver.basis.${b}`)}
              </option>
            ))}
          </FieldSelect>
        </Field>
        <Field label={t("tests.take.factor")}>
          <SafeNumberInput min={0} value={factor} onChange={setFactor} />
        </Field>
        <Field label={t("tests.take.name")} className="full">
          <FieldText value={name} onChange={(e) => setTypedName(e.target.value)} />
        </Field>
        <Explained
          about={t("page.inputs")}
          items={[
            [t("tests.take.basis"), t("tests.take.basis.tip")],
            [t("tests.take.factor"), t("tests.take.factor.tip")],
          ]}
        >
          {t("tests.take.material.tip")}
        </Explained>
      </div>
      <ResultValues>
        <ResultValue label={t("tests.take.old")} note={t("tests.take.old.tip")}>
          <QuantityDisplay category="stress" value={strengthOf(material, strength)} />
        </ResultValue>
        {ready && (
          <ResultValue label={t("tests.take.new")} note={t("tests.take.new.tip")}>
            <QuantityDisplay category="stress" value={strengthOf(ready, strength)} />
          </ResultValue>
        )}
      </ResultValues>
      {failed && <Failure thrown={failed} />}
    </DetailDialog>
  );
}
