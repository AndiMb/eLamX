import { useSyncExternalStore } from "react";
import { MOBILE_QUERY, NARROW_QUERY } from "./breakpoints";

function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (listener) => {
      const media = window.matchMedia(query);
      media.addEventListener("change", listener);
      return () => media.removeEventListener("change", listener);
    },
    () => window.matchMedia(query).matches,
  );
}

/** A phone's width: tables become cards. */
export const useIsMobile = () => useMedia(MOBILE_QUERY);

/** The touch shell: a bottom bar in place of the tree (see App.tsx). */
export const useIsNarrow = () => useMedia(NARROW_QUERY);
