exec(open('../rep.local.py').read())
import re
p='components/sandwich/SandwichInputs.tsx'
s=open(p,encoding='utf8').read()
a=s.index('function Select<'); s=s[:a]+s[a:].replace('<select','<FieldSelect').replace('</select>','</FieldSelect>')
open(p,'w',encoding='utf8',newline='\n').write(s)
rep('components/MicroMechanicsPanel.tsx',('import { CheckText }','import { CheckText, PropertyRow }'))
p='routes/MaterialPage.tsx'
s=open(p,encoding='utf8').read()
s=s.replace('label={<>m</>}','label="m"').replace('label={<>&alpha;</>}','label="α"').replace('label={<>&beta;</>}','label="β"')
open(p,'w',encoding='utf8',newline='\n').write(s)
rep('i18n/en.ts',('  "input.changeSign": "Change sign",\n','''  "input.ambiguous": "{a} or {b}?",
  "input.atLeast": "At least {min}",
  "input.changeSign": "Change sign",
  "input.check": "Check the input",
  "input.check.scope": "A field holds no valid number. The values shown still belong to the last valid one.",
  "input.empty": "Number missing",
  "input.grouped": "Without grouping: {a}",
  "input.integer": "Whole number",
  "input.notANumber": "Not a number",
  "input.range": "{min} to {max}",
'''))
rep('i18n/de.ts',('  "input.changeSign": "Vorzeichen wechseln",\n','''  "input.ambiguous": "{a} oder {b}?",
  "input.atLeast": "Mindestens {min}",
  "input.changeSign": "Vorzeichen wechseln",
  "input.check": "Eingabe prüfen",
  "input.check.scope": "In einem Feld steht keine gültige Zahl. Die angezeigten Werte gehören noch zur letzten gültigen.",
  "input.empty": "Zahl fehlt",
  "input.grouped": "Ohne Tausendertrennung: {a}",
  "input.integer": "Ganze Zahl",
  "input.notANumber": "Keine gültige Zahl",
  "input.range": "{min} bis {max}",
'''))
rep('components/CalculationPage.css',('.calc-fields > label {','.calc-fields > :is(label, .field) {'),('.calc-fields > label.third','.calc-fields > .third'),('.calc .plate-field-controls label {','.calc .plate-field-controls > :is(label, .field) {'))
s=open('components/CalculationPage.css',encoding='utf8').read()
a=s.index('\n/* Three loads side by side on a phone'); b=s.index('}\n}',a)+4
print(s[a:b]); s=s[:a]+'''
/* Three loads side by side are too narrow on a phone for the sign's key and
   the number. */
@media (max-width: 640px) {
  .calc-fields > .third {
    grid-column: span 3;
  }
}
'''+s[b:]
open('components/CalculationPage.css','w',encoding='utf8',newline='\n').write(s)
rep('App.css',('.compare-picker .field-grid > label {','.compare-picker .field-grid > :is(label, .field) {'),('.field-grid label {','.field-grid :is(label, .field) {'))
rep('workbench.css',('.all-plies label,\n.plate-fields label {','.all-plies :is(label, .field),\n.plate-fields :is(label, .field) {'),('.all-plies > label,\n.plate-fields > label {\n  grid','.all-plies > :is(label, .field),\n.plate-fields > :is(label, .field) {\n  grid'),('''.plate-fields > label {
  grid-column: span 3;
}

.plate-fields > label:nth-of-type(n + 3):nth-of-type(-n + 5) {
  grid-column: span 2;
}

.plate-fields > label:nth-of-type(8),''','''.plate-fields > :is(label, .field) {
  grid-column: span 3;
}

.plate-fields > .field.third {
  grid-column: span 2;
}

.plate-fields > label.full,'''),('''.offset-field {
  display: grid !important;
  grid-template-columns: auto 1fr auto;
}
''','''.offset-field {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 6px;
  width: 100%;
}
'''))
rep('components/sandwich/sandwich.css',('.sandwich-fields label:not(.sandwich-mirrored) {','.sandwich-field > .field {'),('.sandwich-field > label > .sandwich-field-name','.sandwich-field > .field > label > .sandwich-field-name'))
rep('App.css',('/* --- Format-Einstellungen --- */','''/* What is wrong with a typed number, under its field. */
.input-problem {
  display: flex;
  align-items: flex-start;
  gap: 4px;
  color: var(--danger);
  font-size: var(--fs-sm);
  line-height: 1.3;
}

.input-problem svg {
  flex: 0 0 auto;
  margin-top: 1px;
}

input[aria-invalid="true"],
.quantity:has(input[aria-invalid="true"]) {
  border-color: var(--danger);
}

.quantity:has(input[aria-invalid="true"]):focus-within {
  outline-color: var(--danger);
}

/* The numbers below a field without a valid number belong to the last valid
   one: still there, so that nothing jumps, but not to be read off. */
.workbench-main:has(input[aria-invalid="true"]) :is(.module-results, .results-section) {
  opacity: 0.4;
}

/* --- Format-Einstellungen --- */'''))
rep('components/PropertyList.css',('.property-row > .quantity input {','''.property-row > .input-problem {
  grid-column: 1 / -1;
  justify-self: end;
}

.property-row > .quantity input {'''))
