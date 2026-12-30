import sys; sys.path.insert(0,'..')
exec(open('../rep.local.py').read())
rep('components/AllPlies.tsx',('''      <label>
        {t("layers.column.thickness")}
        {shared''','''      <Field label={t("layers.column.thickness")}>
        {shared'''),('''setAll((l) => ({ ...l, thickness }))} />
        )}
      </label>''','''setAll((l) => ({ ...l, thickness }))} />
        )}
      </Field>'''),('import { Quantity }','import { Field } from "./Field";\nimport { Quantity }'))
rep('components/MicroMechanicsPanel.tsx',('''            <Field className="property-row" label={<><span className="property-name">{t("micro.phi")}</span> <span className="property-symbol"> φ<sub>F</sub> </span></>}>
              <SafeNumberInput value={micro.phi} onChange={(v) => update({ phi: v })} />
            </Field>''','''            <PropertyRow name={t("micro.phi")} symbol={<>φ<sub>F</sub></>}>
              <SafeNumberInput value={micro.phi} onChange={(v) => update({ phi: v })} />
            </PropertyRow>'''),('import { Field } from "./Field";\n',''))
rep('components/PropertyList.tsx',('''      <label className="property-row">
        <span className="property-name">{name}</span>
        <span className="property-symbol">{symbol}</span>
        {onChange ? (
          <Quantity category={category} value={value} onChange={onChange} signed={signed} />
        ) : (
          <span className="property-computed">
            <QuantityDisplay category={category} value={value} />
          </span>
        )}
      </label>
''','''      {onChange ? (
        <PropertyRow name={name} symbol={symbol}>
          <Quantity category={category} value={value} onChange={onChange} signed={signed} />
        </PropertyRow>
      ) : (
        <div className="property-row">
          <span className="property-name">{name}</span>
          <span className="property-symbol">{symbol}</span>
          <span className="property-computed">
            <QuantityDisplay category={category} value={value} />
          </span>
        </div>
      )}
'''),('''export function CheckText(''','''/** Name, symbol and number field of one value. */
export function PropertyRow({ name, symbol, children }: { name: string; symbol: ReactNode; children: ReactNode }) {
  return (
    <FieldScope>
      {(id) => (
        <div className="property-row">
          <label className="property-name" htmlFor={id}>
            {name}
          </label>
          <span className="property-symbol">{symbol}</span>
          {children}
        </div>
      )}
    </FieldScope>
  );
}

export function CheckText('''),('import { Quantity }','import { FieldScope } from "./Field";\nimport { Quantity }'))
rep('components/OptimizationModuleContent.tsx',('''{question === "thickness" && (
            <Field label={<><span className="field-label">{t("comparison.opt.maxPlies")}</span> {/* The core counts the plies that are written down. */}</>}>
              <SafeNumberInput
                value={input.max_layers * (symmetric ? 2 : 1)}
                onChange={(v) => patch({ max_layers: Math.max(1, Math.round(symmetric ? v / 2 : v)) })}''','''{question === "thickness" && (
            <Field label={t("comparison.opt.maxPlies")}>
              {/* The core counts the plies that are written down. */}
              <SafeNumberInput
                value={input.max_layers * (symmetric ? 2 : 1)}
                min={symmetric ? 2 : 1}
                integer
                onChange={(v) => patch({ max_layers: Math.round(symmetric ? v / 2 : v) })}'''),
('onChange={(v) => patch({ plies: Math.min(400, Math.max(1, Math.round(v))) })}','min={1}\n              max={400}\n              integer\n              onChange={(plies) => patch({ plies })}'),
('onChange={(v) => setGenetic({ ...genetic, max_generations: Math.max(1, Math.round(v)) })}','min={1}\n                  integer\n                  onChange={(max_generations) => setGenetic({ ...genetic, max_generations })}'),
('onChange={(v) => setGenetic({ ...genetic, seed: Math.max(0, Math.round(v)) })}','min={0}\n                  integer\n                  onChange={(seed) => setGenetic({ ...genetic, seed })}'),
('onChange={(v) => setCandidateCount(Math.min(MAX_CANDIDATES, Math.max(1, Math.round(v))))}','min={1}\n              max={MAX_CANDIDATES}\n              integer\n              onChange={setCandidateCount}'))
rep('components/PlateSupportFields.tsx',('value={input.m} onChange={(v) => onChange({ m: clampTerms(v, input.ansatz) })}','value={input.m} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(m) => onChange({ m })}'),('value={input.n} onChange={(v) => onChange({ n: clampTerms(v, input.ansatz) })}','value={input.n} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(n) => onChange({ n })}'),('clampTerms, ',''))
rep('components/BucklingModuleContent.tsx',('value={input.m} onChange={(v) => update("m", clampTerms(v, input.ansatz))}','value={input.m} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(v) => update("m", v)}'),('value={input.n} onChange={(v) => update("n", clampTerms(v, input.ansatz))}','value={input.n} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(v) => update("n", v)}'),('  clampTerms,\n',''),('<Field key={key} label={<><Sym base="n" sub={sub} /> [N/mm]</>}>','<Field key={key} className="third" label={<><Sym base="n" sub={sub} /> [N/mm]</>}>'))
s=open('components/BucklingModuleContent.tsx',encoding='utf8').read()
s=s.replace('''            <label>
              {t("plate.dMatrix")}''','''            <label className="full">
              {t("plate.dMatrix")}''')
open('components/BucklingModuleContent.tsx','w',encoding='utf8',newline='\n').write(s)
rep('components/CutoutModuleContent.tsx',('onChange={(v) => updateGeometry({ terms: Math.max(2, Math.min(MAX_CUTOUT_TERMS, Math.round(v))) })}','min={2}\n                max={MAX_CUTOUT_TERMS}\n                integer\n                onChange={(terms) => updateGeometry({ terms })}'),('onChange={(v) => update("values", Math.max(5, Math.min(3601, Math.round(v))))}','min={5}\n              max={3601}\n              integer\n              onChange={(v) => update("values", v)}'))
rep('components/StackingRuleBadges.tsx',('onChange={(v) => update({ min_fraction: Math.min(100, Math.max(0, v)) / 100 })}\n                    aria-label={t("rules.threshold.minFraction")}\n                  />\n                  %','min={0}\n                    max={100}\n                    unit="%"\n                    onChange={(v) => update({ min_fraction: v / 100 })}\n                  />'),('onChange={(v) => update({ max_consecutive: Math.max(1, Math.round(v)) })}\n                    aria-label={t("rules.threshold.maxConsecutive")}','min={1}\n                    integer\n                    onChange={(max_consecutive) => update({ max_consecutive })}'))
rep('components/SweepEditor.tsx',('value={value.steps} onChange={(steps) => set({ steps: Math.min(1000, Math.max(1, Math.round(steps))) })}','value={value.steps} min={1} max={1000} integer onChange={(steps) => set({ steps })}'),('value={def.plies} onChange={(v) => set({ plies: Math.max(2, 2 * Math.round(v / 2)) })}','value={def.plies} min={2} integer onChange={(v) => set({ plies: 2 * Math.round(v / 2) })}'),('''                  onChange={(v) => {
                    const next = [...def.fractions] as SweepDef["fractions"];
                    next[i] = Math.max(0, v);''','''                  min={0}
                  onChange={(v) => {
                    const next = [...def.fractions] as SweepDef["fractions"];
                    next[i] = v;'''),('from} onChange','from} signed onChange'),('to} onChange','to} signed onChange'))
rep('components/SliderRow.tsx',('onChange={(v) => onChange(Math.min(maximum, Math.max(minimum, v)), false)}','min={minimum}\n        max={maximum}\n        onChange={(v) => onChange(v, false)}'),(' limits when it is taken over.',' limits by the field.'),('What is typed is kept within the','What is typed is held to the') )
rep('components/SpringInModuleContent.tsx',('<Quantity category="angle" value={input.angle} onChange','<Quantity category="angle" value={input.angle} min={1} max={179} onChange'))
rep('components/StiffenerPanel.tsx',('label={<>{t(`stiffener.field.${field}`)}</>}','label={t(`stiffener.field.${field}`)}'))
rep('components/ConstraintEditor.tsx',('''function Field({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <label>
      <span className="field-label">{label}</span>
      {children}
    </label>
  );
}

''',''),('import type { ReactNode } from "react";\n',''),('import { SafeNumberInput }','import { Field, FieldSelect } from "./Field";\nimport { SafeNumberInput }'),('''    <select value={plate[key]} onChange={(e) => setPlate({ [key]: e.target.value as BoundaryConditionId })}>''','''    <FieldSelect value={plate[key]} onChange={(e) => setPlate({ [key]: e.target.value as BoundaryConditionId })}>'''),('''      ))}
    </select>
  );

  return (''','''      ))}
    </FieldSelect>
  );

  return ('''))
p='components/sandwich/SandwichInputs.tsx'
rep(p,('''              <label key={field} title={t(`sandwich.input.${field}.tip` as "sandwich.input.core_el.tip")}>
                <span className="sandwich-field-name">{symbol}</span>
''','''              <Field key={field} title={t(`sandwich.input.${field}.tip` as "sandwich.input.core_el.tip")} label={symbol}>
'''),('''set({ [field]: v })} />
                )}
              </label>''','''set({ [field]: v })} />
                )}
              </Field>'''),('''function Field({
  label,
  about,
  tip,
  wide = false,
  children,
}: {''','''function Field({
  label,
  about,
  tip,
  title,
  wide = false,
  children,
}: {
  title?: string;'''),('''      <label>
        <span className="sandwich-field-name">{label}</span>
        {children}
      </label>
''','''      <LabelledField label={<span className="sandwich-field-name">{label}</span>} title={title}>
        {children}
      </LabelledField>
'''),('import { Quantity }','import { Field as LabelledField, FieldSelect } from "../Field";\nimport { Quantity }'))
