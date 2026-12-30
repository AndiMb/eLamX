import { createContext } from "react";

/** Which of several calculations of a page its fields belong to. When another
 *  one is opened the fields stay mounted, but a text that was refused was
 *  meant for the one left behind. */
export const FieldOwner = createContext("");
