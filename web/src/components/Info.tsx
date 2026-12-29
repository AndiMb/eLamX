import { useId, useRef, type ReactNode } from "react";
import { CircleQuestionMark } from "lucide-react";
import { placePopover } from "../lib/placePopover";
import { useT } from "../i18n";

/** An explanation behind a question mark. Written out under every field the
 *  explanations took more room than the fields, and whoever comes back has
 *  read them. */
export function Info({ about, children }: { about: string; children: ReactNode }) {
  const t = useT();
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const text = useRef<HTMLDivElement>(null);
  const label = t("info.about", { about });
  return (
    <>
      <button ref={button} type="button" className="info-button" popoverTarget={id} aria-label={label} title={label}>
        <CircleQuestionMark size={16} aria-hidden="true" />
      </button>
      <div
        ref={text}
        id={id}
        popover="auto"
        className="info-text"
        onToggle={(event) => {
          if (event.newState === "open") placePopover(button.current, text.current);
        }}
      >
        {children}
      </div>
    </>
  );
}
