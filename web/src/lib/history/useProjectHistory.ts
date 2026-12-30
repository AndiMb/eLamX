// Installs the undo history for the app, once, at its root.
import { useEffect } from "react";
import { isTextField } from "../commands/shortcuts";
import { checkpointHistory, installHistory } from "./controller";

/**
 * Starts recording, and ends a step wherever typing ends.
 *
 * Typing into a field is one step until the field is left or confirmed with
 * Enter. That is decided here for every text field of the app at once rather
 * than by each input component, the same way the shortcut listener tracks
 * which field was typed into: a field someone adds later behaves the same
 * without having to remember to.
 */
export function useProjectHistory() {
  useEffect(() => {
    const stop = installHistory();
    // Entering a field as well: Firefox does not say that one was left when it
    // went with its page. Not when only the window loses or gets the focus.
    let field: EventTarget | null = null;
    const onFocusIn = (event: FocusEvent) => {
      if (event.target === field) return;
      field = event.target;
      if (isTextField(field as HTMLElement | null)) checkpointHistory();
    };
    const onFocusOut = (event: FocusEvent) => {
      if (document.activeElement === event.target) return;
      field = null;
      if (isTextField(event.target as HTMLElement | null)) checkpointHistory();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Enter" && isTextField(event.target as HTMLElement | null)) {
        checkpointHistory();
      }
    };
    document.addEventListener("focusin", onFocusIn, true);
    document.addEventListener("focusout", onFocusOut, true);
    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      stop();
      document.removeEventListener("focusin", onFocusIn, true);
      document.removeEventListener("focusout", onFocusOut, true);
      document.removeEventListener("keydown", onKeyDown, true);
    };
  }, []);
}
