import { Fragment, useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import type { LucideIcon } from "lucide-react";
import { placePopover } from "../lib/placePopover";

export interface MenuItem {
  id: string;
  label: string;
  icon?: LucideIcon;
  /** A second, quieter line - why it is disabled, or what it does. */
  hint?: string;
  onSelect: () => void;
  disabled?: boolean;
  danger?: boolean;
  /** Items of one group stand together under its heading. */
  group?: string;
}

/**
 * A button with a list of actions.
 *
 * What is needed rarely stays out of sight but in one known place, on every
 * object the same. A native popover: it closes on Escape and on a press
 * outside, and it lies above the scrolling tree instead of being cut off by
 * it. On a narrow screen the stylesheet makes it a sheet at the lower edge,
 * within the thumb's reach.
 */
export function Menu({
  label,
  trigger,
  items,
  className = "icon-button",
  contextArea,
}: {
  /** The button's accessible name, and the sheet's heading. */
  label: string;
  trigger: ReactNode;
  items: MenuItem[];
  className?: string;
  /** Where a right click - or a long press, or the menu key - opens the same
   *  menu, at the pointer. A second way in: the button stays the visible one. */
  contextArea?: RefObject<HTMLElement | null>;
}) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const point = useRef<{ x: number; y: number } | null>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const area = contextArea?.current;
    if (!area) return;
    const onContextMenu = (event: MouseEvent) => {
      // A text field keeps the browser's own menu, for copy and paste.
      if (event.target instanceof HTMLInputElement || list.current?.contains(event.target as Node)) return;
      event.preventDefault();
      const show = () => {
        point.current = { x: event.clientX, y: event.clientY };
        list.current?.showPopover();
      };
      // macOS and Linux send this while the button is still down, and its
      // release outside the popover would close it again.
      if (event.buttons === 0) show();
      else window.addEventListener("pointerup", () => setTimeout(show), { once: true });
    };
    area.addEventListener("contextmenu", onContextMenu);
    return () => area.removeEventListener("contextmenu", onContextMenu);
  }, [contextArea]);

  // Once the items are there: placed by the height of an empty list, a long
  // menu ran out of the window at the bottom.
  useLayoutEffect(() => {
    if (!open) return;
    placePopover(button.current, list.current, point.current);
    point.current = null;
    list.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus({ preventScroll: true });
  }, [open]);

  const moveFocus = (event: KeyboardEvent) => {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const entries = [...(list.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    if (entries.length === 0) return;
    const at = entries.indexOf(document.activeElement as HTMLButtonElement);
    const last = entries.length - 1;
    const next =
      event.key === "Home" ? 0 : event.key === "End" ? last : event.key === "ArrowDown" ? (at >= last ? 0 : at + 1) : at <= 0 ? last : at - 1;
    entries[next].focus();
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        className={className}
        popoverTarget={id}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={label}
        title={label}
      >
        {trigger}
      </button>
      <div
        ref={list}
        id={id}
        popover="auto"
        role="menu"
        aria-label={label}
        className="menu"
        onKeyDown={moveFocus}
        onToggle={(event) => setOpen(event.newState === "open")}
      >
        {/* Built only while open: a tree has one of these on every row. */}
        {open &&
          items.map((item, i) => {
            const Icon = item.icon;
            return (
              <Fragment key={item.id}>
                {item.group !== undefined && item.group !== items[i - 1]?.group && (
                  <div className="menu-group" role="presentation">
                    {item.group}
                  </div>
                )}
                <button
                  type="button"
                  role="menuitem"
                  className={item.danger ? "menu-item danger" : "menu-item"}
                  disabled={item.disabled}
                  onClick={() => {
                    list.current?.hidePopover();
                    item.onSelect();
                  }}
                >
                  {Icon ? <Icon size={18} strokeWidth={1.75} aria-hidden="true" /> : <span className="menu-no-icon" />}
                  <span>
                    {item.label}
                    {item.hint && <small>{item.hint}</small>}
                  </span>
                </button>
              </Fragment>
            );
          })}
      </div>
    </>
  );
}
