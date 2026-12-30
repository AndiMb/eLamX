import { useId, type ComponentProps, type ReactNode } from "react";
import { FieldId, useFieldId } from "./fieldId";

/**
 * A control with its caption.
 *
 * The caption is bound by id and does not enclose the control: in a <label>
 * around a signed number field the first control is the ± key, so a click on
 * "n_x" would press it and turn the load round, and the field itself would
 * have no name. Number fields and `FieldSelect` take the id from here.
 */
export function Field({
  label,
  className,
  title,
  children,
}: {
  label: ReactNode;
  className?: string;
  title?: string;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className={className ? `field ${className}` : "field"} title={title}>
      <label htmlFor={id}>{label}</label>
      <FieldId value={id}>{children}</FieldId>
    </div>
  );
}

/** The same for a layout of its own: the id for the caption is handed out. */
export function FieldScope({ children }: { children: (id: string) => ReactNode }) {
  const id = useId();
  return <FieldId value={id}>{children(id)}</FieldId>;
}

/** A <select> that is named by the `Field` around it. */
export function FieldSelect(props: ComponentProps<"select">) {
  return <select id={useFieldId()} {...props} />;
}
