import type { BodyInfo } from "../../lib/generated/BodyInfo";
import type { SavedDrapingVariant } from "../../lib/generated/SavedDrapingVariant";
import type { SpacingRange } from "../../lib/generated/SpacingRange";
import { useT, type MessageKey } from "../../i18n";
import { Info } from "../Info";
import { SliderRow } from "../SliderRow";

/** What is worth saying about a dimension beyond its name. */
const EXPLAINED = new Set(["fillet", "distance", "blend", "sector", "wall_angle"]);

export interface Dragging {
  /** The variant, and whether more is to come. */
  onChange: (variant: SavedDrapingVariant, dragging: boolean) => void;
  onRelease: () => void;
}

/** Body, start and material of one variant, in eLamX's order. */
export function VariantControls({
  variant,
  bodies,
  spacing,
  range,
  onChange,
  onRelease,
}: {
  variant: SavedDrapingVariant;
  bodies: readonly BodyInfo[];
  /** The mesh size in use, and what the body allows. */
  spacing: number;
  range: SpacingRange;
} & Dragging) {
  const t = useT();
  const set = (change: Partial<SavedDrapingVariant>, dragging = false) => onChange({ ...variant, ...change }, dragging);
  const body = bodies.find((b) => b.id === variant.body);

  return (
    <>
      <fieldset className="draping-group">
        <legend>{t("draping.input.body")}</legend>
        <select
          aria-label={t("draping.input.body")}
          value={variant.body}
          onChange={(e) => {
            const chosen = bodies.find((b) => b.id === e.target.value)!;
            // The usual mesh size of the old body says nothing about the new one
            set({ body: chosen.id, dimensions: chosen.parameters.map((p) => p.initial), spacing: 0 });
          }}
        >
          {!body && <option value={variant.body}>{variant.body}</option>}
          {bodies.map((b) => (
            <option key={b.id} value={b.id}>
              {t(`draping.body.${b.id}`)}
            </option>
          ))}
        </select>
        {body?.parameters.map((p, i) => (
          <SliderRow
            key={p.name}
            label={t(`draping.dimension.${p.name}` as MessageKey)}
            info={EXPLAINED.has(p.name) ? t(`draping.dimension.${p.name}.tip` as MessageKey) : undefined}
            unit={p.angle ? "°" : "mm"}
            value={variant.dimensions[i] ?? p.initial}
            minimum={p.minimum}
            maximum={p.maximum}
            onChange={(value, dragging) => set({ dimensions: body.parameters.map((q, k) => (k === i ? value : (variant.dimensions[k] ?? q.initial))) }, dragging)}
            onRelease={onRelease}
          />
        ))}
      </fieldset>

      <fieldset className="draping-group">
        <legend>{t("draping.input.start")}</legend>
        <SliderRow
          label={t("draping.input.startU")}
          info={t("draping.input.startU.tip")}
          unit="%"
          value={Math.round(1000 * variant.start_u) / 10}
          minimum={-100}
          maximum={100}
          onChange={(value, dragging) => set({ start_u: value / 100 }, dragging)}
          onRelease={onRelease}
        />
        <SliderRow
          label={t("draping.input.startV")}
          info={t("draping.input.startV.tip")}
          unit="%"
          value={Math.round(1000 * variant.start_v) / 10}
          minimum={-100}
          maximum={100}
          onChange={(value, dragging) => set({ start_v: value / 100 }, dragging)}
          onRelease={onRelease}
        />
        <SliderRow
          label={t("draping.input.warpAngle")}
          info={t("draping.input.warpAngle.tip")}
          unit="°"
          value={variant.warp_angle}
          minimum={-90}
          maximum={90}
          onChange={(warp_angle, dragging) => set({ warp_angle }, dragging)}
          onRelease={onRelease}
        />
        <Choice
          label={t("draping.input.startLine")}
          info={t("draping.input.startLine.tip")}
          options={(["geodesic", "section"] as const).map((id) => [id, t(`draping.startLine.${id}`)])}
          value={variant.start_line}
          onChange={(start_line) => set({ start_line })}
        />
      </fieldset>

      <fieldset className="draping-group">
        <legend>{t("draping.input.fabric")}</legend>
        <Choice
          label={t("draping.input.fabricType")}
          info={t("draping.input.fabricType.tip")}
          options={(["woven", "unidirectional"] as const).map((id) => [id, t(`draping.fabric.${id}`)])}
          value={variant.fabric}
          onChange={(fabric) => set({ fabric })}
        />
        {variant.fabric !== "unidirectional" && (
          <SliderRow
            label={t("draping.input.weaveAngle")}
            info={t("draping.input.weaveAngle.tip")}
            unit="°"
            value={variant.weave_angle}
            minimum={30}
            maximum={150}
            onChange={(weave_angle, dragging) => set({ weave_angle }, dragging)}
            onRelease={onRelease}
          />
        )}
        <SliderRow
          label={t("draping.input.spacing")}
          info={t("draping.input.spacing.tip")}
          unit="mm"
          value={Math.min(range.maximum, Math.max(range.minimum, variant.spacing || spacing))}
          minimum={range.minimum}
          maximum={range.maximum}
          step={0.1}
          onChange={(value, dragging) => set({ spacing: value }, dragging)}
          onRelease={onRelease}
        />
      </fieldset>
    </>
  );
}

/** A choice in the same row as the sliders. */
export function Choice<T extends string>({
  label,
  info,
  options,
  value,
  onChange,
}: {
  label: string;
  info?: string;
  options: readonly (readonly [T, string])[];
  value: string;
  onChange: (value: T) => void;
}) {
  return (
    <div className="slider-row choice">
      <span className="slider-label">
        <span>{label}</span>
        {info && (
          <Info about={label}>
            <p>{info}</p>
          </Info>
        )}
      </span>
      <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map(([id, text]) => (
          <option key={id} value={id}>
            {text}
          </option>
        ))}
      </select>
    </div>
  );
}
