import { atom, getDefaultStore } from "jotai";

/** Chrome and Edge offer to install the app, and leave it to the page to say
 *  where. Not in TypeScript's DOM library, being theirs alone. */
interface InstallPrompt extends Event {
  prompt(): Promise<unknown>;
}

/** Null where there is nothing to install: other browsers, or it already is. */
export const installPromptAtom = atom<InstallPrompt | null>(null);

if (typeof window !== "undefined") {
  window.addEventListener("beforeinstallprompt", (event) => {
    // In the window about the program instead of over the page.
    event.preventDefault();
    getDefaultStore().set(installPromptAtom, event as InstallPrompt);
  });
  window.addEventListener("appinstalled", () => getDefaultStore().set(installPromptAtom, null));
}
