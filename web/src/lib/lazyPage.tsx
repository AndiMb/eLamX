import { lazy, Suspense, type ComponentType } from "react";
import { t } from "../i18n";

/**
 * A page that is fetched when it is first opened, so that a start on a slow
 * connection pays for the page it opens on and no other.
 *
 * It waits by itself: whoever renders it needs no <Suspense>, and one it does
 * have is not triggered.
 *
 *   Content: lazyPage(() => import("../components/X").then((m) => m.X)),
 *
 * `quiet`: a part of a page that is already there, which waits without a word.
 */
export function lazyPage<P extends object>(load: () => Promise<ComponentType<P>>, quiet = false): ComponentType<P> {
  const Page = lazy(() =>
    load().then(
      (component) => ({ default: component }),
      (cause: unknown) => {
        // Offline before everything was stored, or a server that has moved on
        // to another version. The error page around this offers to reload.
        throw new Error(t("offline.pageMissing"), { cause });
      },
    ),
  );
  return function LazyPage(props: P) {
    return (
      <Suspense fallback={quiet ? null : <p className="empty-note" role="status">{t("offline.loadingPage")}</p>}>
        <Page {...props} />
      </Suspense>
    );
  };
}
