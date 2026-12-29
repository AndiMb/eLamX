import { useT } from "../i18n";

// The number pad a phone opens for a decimal field has no minus key on iOS
// and on some Android keyboards, so a compression or a -45° ply could not be
// typed there at all. Shown on touch devices only (see workbench.css); a
// keyboard has the key.
export function SignButton({ value, onChange }: { value: number; onChange: (value: number) => void }) {
  const t = useT();
  return (
    <button
      type="button"
      className="sign-button"
      aria-label={t("input.changeSign")}
      // Keeps the focus, and with it the keyboard, in the field.
      onPointerDown={(e) => e.preventDefault()}
      onClick={() => {
        if (value !== 0) onChange(-value);
      }}
    >
      ±
    </button>
  );
}
