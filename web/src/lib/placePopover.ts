const GAP = 4;
const MARGIN = 8;

/** Puts an open popover beside the button that opened it, inside the window.
 *  The position is handed over as custom properties, so that the stylesheet
 *  can ignore it and make the popover a sheet on a narrow screen. */
export function placePopover(button: HTMLElement | null, popover: HTMLElement | null) {
  if (!button || !popover) return;
  const from = button.getBoundingClientRect();
  const { width, height } = popover.getBoundingClientRect();
  const below = from.bottom + GAP;
  const top = below + height + MARGIN <= window.innerHeight ? below : from.top - GAP - height;
  const left = Math.min(from.left, window.innerWidth - width - MARGIN);
  popover.style.setProperty("--popover-left", `${Math.max(MARGIN, left)}px`);
  popover.style.setProperty("--popover-top", `${Math.max(MARGIN, top)}px`);
}
