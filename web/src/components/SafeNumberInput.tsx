import { NumberInput, type NumberInputProps } from "./NumberInput";

// For numeric fields that don't cleanly map onto any QuantityCategory (line
// loads/moments, curvatures, dimensionless criterion-fitting coefficients
// like Tsai-Wu's F12*) - the same editing as Quantity, without unit
// conversion or rounding: only the decimal separator follows the language.
export function SafeNumberInput(
  props: NumberInputProps & {
    /** Shown in the field, for a quantity whose unit is not a setting. */
    unit?: string;
  },
) {
  return <NumberInput {...props} framed={Boolean(props.signed || props.unit)} />;
}
