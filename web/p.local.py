exec(open('../rep.local.py').read())
open('components/fieldId.ts','w',newline='\n').write('''import { createContext, useContext } from "react";

export const FieldId = createContext<string | undefined>(undefined);

/** The id of the control in a `Field` (Field.tsx), for whoever renders it. */
export const useFieldId = () => useContext(FieldId);
''')
rep('components/Field.tsx',('''const FieldId = createContext<string | undefined>(undefined);

/** The id of the control in a `Field`, for whoever renders it. */
export const useFieldId = () => useContext(FieldId);

''',''),('import { createContext, useContext, useId, type ComponentProps, type ReactNode } from "react";','import { useId, type ComponentProps, type ReactNode } from "react";\nimport { FieldId, useFieldId } from "./fieldId";'))
rep('components/NumberInput.tsx',('import { useFieldId } from "./Field";','import { useFieldId } from "./fieldId";'))
