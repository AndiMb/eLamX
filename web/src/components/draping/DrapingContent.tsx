import { useEffect, useMemo, useState } from "react";
import { useAtom } from "jotai";
import { Info as InfoIcon, TriangleAlert } from "lucide-react";
import type { BodyInfo } from "../../lib/generated/BodyInfo";
import type { DrapingQuantity } from "../../lib/generated/DrapingQuantity";
import type { SavedDrapingVariant } from "../../lib/generated/SavedDrapingVariant";
import { DEFAULT_ORBIT } from "../../lib/gl/camera";
import { scaleLimit } from "../../lib/draping/scale";
import { drapingClient } from "../../lib/modules/client";
import { ModuleError, type DrapingColors } from "../../lib/modules/protocol";
import { formatFixed } from "../../lib/numberFormat";
import { useIsMobile, useIsNarrow } from "../../lib/useIsMobile";
import { useLocale, useT, type MessageKey } from "../../i18n";
import { listedInputFamily } from "../../store/analysisAtoms";
import { drapingKind, drapingVariant } from "../../store/analyses/draping";
import { Info } from "../Info";
import { ModuleRawData } from "../ModuleRawData";
import { ProjectModuleHeader } from "../ProjectModuleHeader";
import { ResultLine } from "../ResultLine";
import { SliderRow } from "../SliderRow";
import { DrapingBodyView } from "./DrapingBodyView";
import { DrapingScale } from "./DrapingScale";
import { FiguresTable, type FiguresRow } from "./FiguresTable";
import { PatternView } from "./PatternView";
import { drapingInputOf, useColors, useDraped, useKeptFigures, useSpot, type Draped } from "./useDraped";
import { Choice, VariantControls } from "./VariantControls";
import "./draping.css";

const LETTERS = ["A", "B"] as const;
type Which = 0 | 1;
const drapingInputFamily = listedInputFamily(drapingKind);

/** The core's list of bodies, once for all pages. */
let bodyList: Promise<BodyInfo[]> | null = null;
function useBodies(): BodyInfo[] {
  const [bodies, setBodies] = useState<BodyInfo[]>([]);
  useEffect(() => {
    bodyList ??= drapingClient.call("bodies", []);
    bodyList.then(setBodies, () => {
      bodyList = null;
    });
  }, []);
  return bodies;
}

/** Degrees above -90 up to 90: a fibre has no beginning. */
const fibreAngle = (degrees: number) => {
  const angle = degrees - 180 * Math.round(degrees / 180);
  return angle <= -90 ? angle + 180 : angle;
};

export function DrapingContent() {
  const t = useT();
  const locale = useLocale();
  const mobile = useIsMobile();
  const narrow = useIsNarrow();
  const [input, setInput] = useAtom(drapingInputFamily(""));
  const bodies = useBodies();
  const [chosen, setChosen] = useState<Which>(0);
  const [picture, setPicture] = useState<"body" | "pattern">("body");
  const [dragging, setDragging] = useState(false);
  const [spot, setSpot] = useState<readonly [number, number]>([0.5, 0.5]);
  const [camera, setCamera] = useState(DEFAULT_ORBIT);

  const compare = input.compare;
  const edited: Which = compare ? chosen : 0;
  const variant = input.variants[edited];
  const quantity = input.quantity as DrapingQuantity;

  // Both nets have one scale; where it ends depends on both of them
  const [limit, setLimit] = useState(input.locking_angle);
  const wanted: DrapingColors = useMemo(() => ({ quantity, limit }), [quantity, limit]);
  const fineness = dragging ? "coarse" : "fine";
  const a = useDraped(input.variants[0], edited === 0 ? fineness : "fine", wanted);
  const b = useDraped(compare ? input.variants[1] : null, edited === 1 ? fineness : "fine", wanted);
  const nets = compare ? [a.value, b.value] : [a.value];
  const figures = nets.flatMap((n) => (n ? [n.net.figures] : []));
  const needed = scaleLimit(quantity, input.locking_angle, figures);
  if (needed !== limit) setLimit(needed);

  const update = (which: Which, next: SavedDrapingVariant, more: boolean) => {
    setDragging(more);
    setInput((c) => ({ ...c, variants: c.variants.map((v, i) => (i === which ? next : v)) }));
  };
  const start = (which: Which, [u, v]: readonly [number, number]) =>
    update(which, { ...input.variants[which], start_u: Math.round(100 * u) / 100, start_v: Math.round(100 * v) / 100 }, false);

  const degrees = (v: number) => `${formatFixed(v, 1, locale)}°`;
  const nameOf = (v: SavedDrapingVariant) => {
    const known = bodies.some((body) => body.id === v.body);
    return `${known ? t(`draping.body.${v.body}` as MessageKey) : v.body}, ${formatFixed(v.warp_angle, 0, locale)}°`;
  };
  const keptFigures = useKeptFigures(input.kept);
  const rows: FiguresRow[] = [
    ...nets.map((net, i) => ({
      id: LETTERS[i],
      name: `${compare ? `${LETTERS[i]}: ` : ""}${nameOf(input.variants[i])}`,
      figures: net?.net.figures,
    })),
    ...input.kept.map((v, i) => ({ id: `kept${i}`, name: nameOf(v), figures: keptFigures[i], kept: i })),
  ];

  const shares = figures.map((f) => 100 * f.shares_above[Math.min(90, Math.max(0, Math.round(input.locking_angle)))]);
  const each = (texts: string[]) => texts.map((text, i) => (compare ? `${LETTERS[i]}: ${text}` : text)).join(" · ");
  const failed = [a, b].slice(0, nets.length).some((f) => f.error !== null);
  const summary = figures.length === nets.length && (
    <ResultLine
      tone="neutral"
      verdict={t("draping.result.shear", { angle: figures.map((f) => degrees(f.maximum_shear)).join(" / ") })}
      detail={each(
        figures.map((f, i) =>
          [
            t("draping.result.share", { share: formatFixed(shares[i], 1, locale), limit: `${formatFixed(input.locking_angle, 0, locale)}°` }),
            ...(f.coverage < 0.995 ? [t("draping.result.coverage", { share: formatFixed(100 * f.coverage, 1, locale) })] : []),
          ].join(", "),
        ),
      )}
      scope={t("draping.kinematic")}
      stale={failed}
    />
  );

  // Where the sliders pass below the pictures, there is room for one row of these
  const onePicture = mobile || (narrow && compare);
  const shown: Which[] = compare ? (mobile ? [edited] : [0, 1]) : [0];
  const current = edited === 0 ? a : b;
  const range = current.value?.net.range ?? { minimum: 1, maximum: 50, initial: 5 };

  return (
    <div className="draping-page">
      <ProjectModuleHeader kind="draping" summary={summary} />
      <div className="draping-layout">
        <section className="panel draping-view">
          {onePicture && (
            <div className="draping-switches">
              <Segments
                label={t("draping.view.choose")}
                options={[
                  ["body", t("draping.view.body")],
                  ["pattern", t("draping.view.pattern")],
                ]}
                value={picture}
                onChange={setPicture}
              />
              {mobile && compare && (
                <Segments
                  label={t("draping.variants")}
                  options={LETTERS.map((letter, i) => [String(i), letter] as const)}
                  value={String(edited)}
                  onChange={(which) => setChosen(which === "0" ? 0 : 1)}
                />
              )}
            </div>
          )}
          <div className={compare ? "draping-variants two" : "draping-variants"}>
            {shown.map((which) => (
              <VariantView
                key={which}
                title={compare ? `${t("draping.variant", { letter: LETTERS[which] })} – ${nameOf(input.variants[which])}` : null}
                followed={which === 0 ? a : b}
                colors={wanted}
                spot={spot}
                setSpot={setSpot}
                onStart={(at) => start(which, at)}
                figures={!narrow}
                camera={camera}
                setCamera={setCamera}
                pictures={onePicture ? [picture] : ["body", "pattern"]}
              />
            ))}
          </div>
          <DrapingScale quantity={quantity} limit={limit} maximum={Math.max(0, ...figures.map((f) => f.maximum_shear))} />
        </section>

        <section className="panel draping-controls">
          {narrow && current.value && <SpotLine draped={current.value} spot={spot} onStart={(at) => start(edited, at)} />}
          {compare && !mobile && (
            <Segments
              className="draping-variant-choice"
              label={t("draping.variants")}
              options={LETTERS.map((letter, i) => [String(i), t("draping.variant", { letter })] as const)}
              value={String(edited)}
              onChange={(which) => setChosen(which === "0" ? 0 : 1)}
            />
          )}
          <VariantControls
            variant={variant}
            bodies={bodies}
            spacing={current.value?.net.range.initial ?? 5}
            range={range}
            onChange={(next, more) => update(edited, next, more)}
            onRelease={() => setDragging(false)}
          />
          <fieldset className="draping-group">
            <legend>{t("draping.display")}</legend>
            <label className="draping-compare" title={t("draping.compare.tip")}>
              <input type="checkbox" checked={compare} onChange={(e) => setInput((c) => ({ ...c, compare: e.target.checked }))} />
              {t("draping.compare")}
            </label>
            <Choice
              label={t("draping.quantity")}
              info={t("draping.quantity.tip")}
              options={(["shear", "warp", "weft"] as const).map((id) => [id, t(`draping.quantity.${id}`)])}
              value={quantity}
              onChange={(next) => setInput((c) => ({ ...c, quantity: next }))}
            />
            <SliderRow
              label={t("draping.locking")}
              info={t("draping.locking.tip")}
              unit="°"
              value={input.locking_angle}
              minimum={10}
              maximum={80}
              onChange={(locking_angle) => setInput((c) => ({ ...c, locking_angle }))}
            />
          </fieldset>
        </section>

        <p className="draping-note">
          <InfoIcon size={16} aria-hidden="true" /> <span>{t("draping.kinematic")}</span>
        </p>

        <FiguresTable
          rows={rows}
          lockingAngle={input.locking_angle}
          onKeep={() => setInput((c) => ({ ...c, kept: [...c.kept, c.variants[edited]] }))}
          onKeepAll={() =>
            setInput((c) => ({
              ...c,
              kept: [
                ...c.kept,
                ...bodies.map((body) => ({
                  ...drapingVariant(body.id, body.parameters.map((p) => p.initial)),
                  fabric: variant.fabric,
                  weave_angle: variant.weave_angle,
                  start_line: variant.start_line,
                })),
              ],
            }))
          }
          onRestore={(kept) => update(edited, input.kept[kept], false)}
          onRemove={(kept) => setInput((c) => ({ ...c, kept: c.kept.filter((_, i) => i !== kept) }))}
        />
      </div>
      <ModuleRawData
        kind="draping"
        about={compare ? t("draping.variant", { letter: LETTERS[edited] }) : null}
        request={JSON.stringify(variant)}
        load={() => drapingClient.run("drapingRaw", [drapingInputOf(variant)])}
      />
    </div>
  );
}

function VariantView({
  title,
  followed,
  colors,
  spot,
  setSpot,
  onStart,
  figures,
  camera,
  setCamera,
  pictures,
}: {
  title: string | null;
  followed: { value: Draped | null; error: unknown };
  colors: DrapingColors;
  spot: readonly [number, number];
  setSpot: (spot: readonly [number, number]) => void;
  onStart: (at: readonly [number, number]) => void;
  pictures: readonly ("body" | "pattern")[];
  /** Whether what is known in numbers stands below. */
  figures: boolean;
} & Pick<Parameters<typeof DrapingBodyView>[0], "camera" | "setCamera">) {
  const t = useT();
  const { value: draped, error } = followed;
  const recolored = useColors(draped, colors);
  const cell = useSpot(draped, spot);
  const at = useMemo(() => cell && (cell.pattern_point as readonly [number, number]), [cell]);
  if (error !== null) return <p className="error">{drapingErrorText(error, t)}</p>;
  if (!draped) return <p className="hint draping-waiting">{t("results.computing")}</p>;

  const { input, fineness, net } = draped;
  const shades = recolored ?? net.colors;
  const cellAt = async (x: number, y: number) => drapingClient.call("cellAt", [input, x, y, fineness]);

  return (
    <div className="draping-variant">
      {title && <h3>{title}</h3>}
      <div className="draping-pictures">
        {pictures.includes("body") && (
          <DrapingBodyView
            draped={draped}
            colors={shades}
            spot={at}
            camera={camera}
            setCamera={setCamera}
            name={`${t("draping.label")}-${t("draping.view.body")}`}
            onPick={(index) => void drapingClient.call("cell", [input, index, fineness]).then((c) => c && setSpot(c.coordinates))}
          />
        )}
        {pictures.includes("pattern") && (
          <PatternView
            draped={draped}
            colors={shades}
            spot={at}
            name={`${t("draping.label")}-${t("draping.view.pattern")}`}
            onPick={(x, y) => void cellAt(x, y).then((c) => c && setSpot(c.coordinates))}
            onStart={(x, y) => void cellAt(x, y).then((c) => c && onStart(c.coordinates))}
          />
        )}
      </div>
      {figures && <SpotLine draped={draped} spot={spot} onStart={onStart} />}
    </div>
  );
}

/** The size of the flat pattern, and how the fibres lie at the marked spot. */
function SpotLine({ draped, spot, onStart }: { draped: Draped; spot: readonly [number, number]; onStart: (at: readonly [number, number]) => void }) {
  const t = useT();
  const locale = useLocale();
  const cell = useSpot(draped, spot);
  const { input, net } = draped;
  const degrees = (v: number) => `${formatFixed(v, 1, locale)}°`;
  const [width, height] = net.patternSize.map((v) => formatFixed(v, 0, locale));
  const woven = input.fabric === "woven";
  const angles = (warp: number, weft: number) => [warp, ...(woven ? [weft] : [])].map(degrees).join(" / ");
  const weft = fibreAngle(input.warp_angle + input.weave_angle);
  return (
    <div className="draping-spot-line">
      <p className="draping-pattern-size">{t("draping.pattern", { width, height })}</p>
      <div className="draping-spot">
        <span className="draping-spot-mark" aria-hidden="true" />
        <span>
          {!cell
            ? t("draping.noSpot")
            : t(woven ? "draping.spot" : "draping.spot.ud", {
                wanted: angles(input.warp_angle, weft),
                actual: angles(input.warp_angle + cell.warp_deviation, weft + (cell.weft_deviation ?? 0)),
                shear: degrees(Math.abs(cell.shear)),
                thickness: formatFixed(cell.thickness_factor, 2, locale),
              })}
        </span>
        <Info about={t("draping.spot.name")}>
          <p>{t("draping.spot.tip")}</p>
        </Info>
        <button type="button" disabled={!cell} onClick={() => cell && onStart(cell.coordinates)}>
          {t("draping.spot.start")}
        </button>
      </div>
    </div>
  );
}

function drapingErrorText(error: unknown, t: ReturnType<typeof useT>) {
  const reason = error instanceof ModuleError ? error.reason : null;
  const field = reason?.code === "value" ? reason.field : null;
  const message = error instanceof Error ? error.message : String(error);
  return (
    <>
      <TriangleAlert size={14} aria-hidden="true" /> {field ? t("draping.error.value", { field: fieldName(field, t) }) : t("draping.error.other", { message })}
    </>
  );
}

function fieldName(field: string, t: ReturnType<typeof useT>): string {
  const own: Record<string, MessageKey> = {
    start_u: "draping.input.startU",
    start_v: "draping.input.startV",
    warp_angle: "draping.input.warpAngle",
    weave_angle: "draping.input.weaveAngle",
    spacing: "draping.input.spacing",
  };
  const key = own[field] ?? (`draping.dimension.${field}` as MessageKey);
  const text = t(key);
  return text === key || !text ? field : text;
}

function Segments<T extends string>({
  label,
  options,
  value,
  onChange,
  className = "",
}: {
  label: string;
  options: readonly (readonly [T, string])[];
  value: T;
  onChange: (value: T) => void;
  className?: string;
}) {
  return (
    <div className={`segmented ${className}`} role="group" aria-label={label}>
      {options.map(([id, text]) => (
        <button key={id} type="button" aria-pressed={id === value} className={id === value ? "active" : undefined} onClick={() => onChange(id)}>
          {text}
        </button>
      ))}
    </div>
  );
}
