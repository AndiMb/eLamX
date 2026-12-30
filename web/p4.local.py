exec(open('../rep.local.py').read())
rep('test/setup.ts',('globalThis.localStorage = new MemoryStorage();','Object.defineProperty(globalThis, "localStorage", { value: new MemoryStorage(), configurable: true, writable: true });'))
rep('components/NumberInput.tsx',('''export interface NumberInputProps extends InputLimits {
  value: number;
  onChange: (value: number) => void;
''','''interface FieldProps extends InputLimits {
'''),('''  "aria-label"?: string;
}

const identity''','''  "aria-label"?: string;
}

/** With `optional` the field may be empty, which says "not known" (null) and
 *  is something else than 0; without, an empty field is an unfinished one. */
export type NumberInputProps = FieldProps &
  (
    | { optional?: false; value: number; onChange: (value: number) => void }
    | { optional: true; value: number | null; onChange: (value: number | null) => void }
  );

const identity'''),('''export function NumberInput({
  value,
  onChange,
''','''export function NumberInput({
  value: given,
  onChange: pass,
  optional = false,
'''),('''  const editing = (v: number) => formatEditable(tidy(toDisplay(v)), locale);
  const buffer = useEditBuffer(value, { editing, resting: resting ?? editing }, (text) =>
    checkInput(text, locale, fromDisplay, { min, max, integer }),
  );''','''  // Nothing is NaN in here: a value like any other to the buffer, and equal
  // to none a text can stand for.
  const value = given ?? Number.NaN;
  const onChange = (next: number) => (pass as (value: number | null) => void)(Number.isNaN(next) ? null : next);
  const editing = (v: number) => (optional && Number.isNaN(v) ? "" : formatEditable(tidy(toDisplay(v)), locale));
  const atRest = (v: number) => (optional && Number.isNaN(v) ? "" : (resting ?? editing)(v));
  const buffer = useEditBuffer(value, { editing, resting: atRest }, (text) =>
    optional && text.trim() === "" ? { value: Number.NaN } : checkInput(text, locale, fromDisplay, { min, max, integer }),
  );'''),('else if (value !== 0) onChange(-value)','else if (value !== 0 && !Number.isNaN(value)) onChange(-value)'))
rep('components/numberFields.test.ts',('it("shows every digit','''it("may be empty where that is an answer, and only there", async () => {
  const seen: (number | null)[] = [];
  const Page = () => {
    const [value, setValue] = useState<number | null>(3);
    return createElement(SafeNumberInput, { optional: true, value, onChange: (v) => (seen.push(v), setValue(v)), "aria-label": "F" });
  };
  await act(async () => root.render(createElement(Provider, { store }, createElement(Page))));
  const input = page.querySelector("input")!;
  await type(input, "");
  await act(async () => input.blur());
  expect(seen).toEqual([null]);
  expect(input.value).toBe("");
  expect(input.getAttribute("aria-invalid")).toBeNull();
  await type(input, "4,5");
  expect(seen).toEqual([null, 4.5]);
  expect(input.value).toBe("4,5");
});

it("shows every digit'''),('act, createElement }','act, createElement, useState }'),('import { ResultLine }','import { SafeNumberInput } from "./SafeNumberInput";\nimport { ResultLine }'))
