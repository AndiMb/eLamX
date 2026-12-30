import { useEffect } from "react";
import { useSetAtom } from "jotai";
import { reportInvalidInputAtom } from "../store/inputAtoms";

/** Tells the page that this field holds a text it cannot use. */
export function useReportInvalid(invalid: boolean) {
  const report = useSetAtom(reportInvalidInputAtom);
  useEffect(() => (invalid ? report() : undefined), [invalid, report]);
}
