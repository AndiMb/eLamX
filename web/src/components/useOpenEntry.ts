import { useLayoutEffect, useRef } from "react";
import { useAtomValue, useStore } from "jotai";
import { NavigationType, useLocation, useNavigate, useNavigationType } from "react-router-dom";
import { ENTRY_PARAM, type ModuleType } from "../lib/moduleRegistry";
import { activeAnalysisIndex, analysesOf, selectAnalysisAtom } from "../store/analysisAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, loadCasesOf, selectedLoadCaseFamily } from "../store/laminateAtoms";

/**
 * Keeps the address and the open one of several calculations of a kind (or of
 * the load cases) together. An address that is arrived at decides; opening
 * another one on the page makes a new address, so the back button returns.
 * Returns which one is open.
 */
export function useOpenEntry(kind: ModuleType, ownerId: string): string {
  const store = useStore();
  const navigate = useNavigate();
  const location = useLocation();
  const type = useNavigationType();
  const isLoadCase = kind === "clt";
  const analyses = useAtomValue(analysesOf(kind, ownerId)).length;
  const analysis = useAtomValue(activeAnalysisIndex(kind, ownerId));
  const cases = loadCasesOf(useAtomValue(laminateConfigFamily(ownerId)));
  const loadCase = cases.indexOf(useAtomValue(activeLoadCaseFamily(ownerId)));
  const count = isLoadCase ? cases.length : analyses;
  const open = Math.max(isLoadCase ? loadCase : analysis, 0);
  const last = useRef({ page: "", count });

  // Before the browser paints: the calculation left behind is not shown first.
  useLayoutEffect(() => {
    // With the number: an address edited by hand has the key of the one before.
    const page = `${location.key} ${location.search} ${kind} ${ownerId}`;
    const arrived = last.current.page !== page;
    const fewer = count < last.current.count;
    last.current = { page, count };

    const params = new URLSearchParams(location.search);
    const given = params.has(ENTRY_PARAM) ? Number(params.get(ENTRY_PARAM)) - 1 : null;
    let shown = open;
    if (arrived) {
      // Without a number a link means the one that was open; an entry of the
      // history, or a fresh start, the first.
      const wanted = given ?? (type === NavigationType.Pop ? 0 : open);
      shown = Number.isInteger(wanted) && wanted >= 0 && wanted < count ? wanted : 0;
      if (shown !== open) {
        if (isLoadCase) store.set(selectedLoadCaseFamily(ownerId), cases[shown].id);
        else store.set(selectAnalysisAtom, { kind, ownerId, index: shown });
      }
    }
    if (shown === (given ?? 0) && (given !== null || count < 2)) return;
    if (count < 2) params.delete(ENTRY_PARAM);
    else params.set(ENTRY_PARAM, String(shown + 1));
    navigate({ pathname: location.pathname, search: params.toString() }, { replace: arrived || fewer || given === null });
  });
  return `${isLoadCase ? cases[open].id : open}/${count}`;
}
