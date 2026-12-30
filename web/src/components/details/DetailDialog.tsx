import { useEffect, useRef, type FormEvent, type ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { useDetailT } from "../../i18n/details";

/** A window of the details: its title, what it holds, and what it does. */
export function DetailDialog({
  title,
  icon: Icon,
  wide = false,
  apply,
  onClose,
  children,
}: {
  title: string;
  icon: LucideIcon;
  wide?: boolean;
  /** Without it the window only shows something. */
  apply?: { label: string; disabled: boolean; run: () => void };
  onClose: () => void;
  children: ReactNode;
}) {
  const t = useDetailT();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    return () => element?.close();
  }, []);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (apply && !apply.disabled) apply.run();
  };
  return (
    <dialog
      ref={dialog}
      className={wide ? "app-dialog details-dialog wide" : "app-dialog details-dialog"}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
    >
      <form onSubmit={submit}>
        <h2>
          <Icon size={18} aria-hidden="true" /> {title}
        </h2>
        {children}
        <div className="dialog-actions">
          <button type="button" onClick={onClose}>
            {t(apply ? "criteria.cancel" : "page.close")}
          </button>
          {apply && (
            <button type="submit" className="primary" disabled={apply.disabled}>
              {apply.label}
            </button>
          )}
        </div>
      </form>
    </dialog>
  );
}
