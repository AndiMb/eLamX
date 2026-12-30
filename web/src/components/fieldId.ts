import { createContext, useContext } from "react";

export const FieldId = createContext<string | undefined>(undefined);

/** The id of the control in a `Field` (Field.tsx), for whoever renders it. */
export const useFieldId = () => useContext(FieldId);
