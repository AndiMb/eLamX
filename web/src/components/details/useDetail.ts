import { useAtomValue } from "jotai";
import type { Detail } from "../../store/detailAtoms";

/** One detail of a laminate, taken apart for a component. */
export function useDetail<T>(detail: Detail<T>, id: string) {
  const state = useAtomValue(detail.result(id));
  const stale = useAtomValue(detail.stale(id));
  return {
    data: state.state === "hasData" ? state.data : null,
    thrown: state.state === "hasError" ? (state.error instanceof Error ? state.error.message : String(state.error)) : null,
    loading: state.state === "loading",
    stale,
  };
}
