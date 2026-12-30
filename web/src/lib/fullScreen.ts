// The whole page as full screen, for the menu. The page, not a part of it:
// dialogs, menus and tooltips stay where they are.
import { useSyncExternalStore } from "react";
import { desktop } from "./desktop";

/** Safari before 16.4 has it under names of its own. */
type Prefixed = Document & {
  webkitFullscreenEnabled?: boolean;
  webkitFullscreenElement?: Element | null;
  webkitExitFullscreen?: () => void;
};

const EVENTS = ["fullscreenchange", "webkitfullscreenchange"];
const WHOLE_WINDOW = "(display-mode: fullscreen)";

/** Whether the page is full screen, or null where there is nothing to offer. */
function read(): boolean | null {
  const page = document as Prefixed;
  if (page.fullscreenElement ?? page.webkitFullscreenElement) return true;
  // The desktop window's own menu has it.
  if (desktop() || !(page.fullscreenEnabled ?? page.webkitFullscreenEnabled)) return null;
  // The browser's own full screen (F11) or an app installed that way: the
  // page could not end it.
  return window.matchMedia(WHOLE_WINDOW).matches ? null : false;
}

function subscribe(listener: () => void) {
  const media = window.matchMedia(WHOLE_WINDOW);
  EVENTS.forEach((event) => document.addEventListener(event, listener));
  media.addEventListener("change", listener);
  return () => {
    EVENTS.forEach((event) => document.removeEventListener(event, listener));
    media.removeEventListener("change", listener);
  };
}

/** Follows the browser, which also ends it by itself: with Escape, or when
 *  another window comes to the front. */
export const useFullScreen = () => useSyncExternalStore(subscribe, read);

export async function toggleFullScreen() {
  const page = document as Prefixed;
  const root = document.documentElement as HTMLElement & { webkitRequestFullscreen?: () => void };
  try {
    if (read()) await (page.exitFullscreen ? page.exitFullscreen() : page.webkitExitFullscreen?.());
    else await (root.requestFullscreen ? root.requestFullscreen() : root.webkitRequestFullscreen?.());
  } catch {
    // The browser would not. Everything is as it was, and the entry says so.
  }
}
