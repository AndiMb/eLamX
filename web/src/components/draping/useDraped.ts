import type { DrapingCell } from "../../lib/generated/DrapingCell";
import type { DrapingFigures } from "../../lib/generated/DrapingFigures";
import type { DrapingInput } from "../../lib/generated/DrapingInput";
import type { SavedDrapingVariant } from "../../lib/generated/SavedDrapingVariant";
import { drapingClient } from "../../lib/modules/client";
import type { DrapedNetData, DrapingBodyData, DrapingColors, DrapingFineness } from "../../lib/modules/protocol";
import { useFollowing } from "../useFollowing";

/** A file may name a body of a later version; the core then says so. */
export const drapingInputOf = (variant: SavedDrapingVariant) => variant as DrapingInput;

/** A net together with the input it belongs to. */
export interface Draped {
  key: string;
  input: DrapingInput;
  fineness: DrapingFineness;
  body: DrapingBodyData;
  net: DrapedNetData;
  /** What `net.colors` was calculated for. */
  colored: DrapingColors;
}

/** The net of a variant, coarse while something is dragged. */
export function useDraped(variant: SavedDrapingVariant | null, fineness: DrapingFineness, colors: DrapingColors) {
  const key = variant && `${fineness}${JSON.stringify(variant)}`;
  return useFollowing<Draped>(key, async () => {
    const input = drapingInputOf(variant!);
    const [body, net] = await Promise.all([
      drapingClient.call("body", [input.body, input.dimensions]),
      drapingClient.call("drape", [input, colors, fineness]),
    ]);
    return { key: key!, input, fineness, body, net, colored: colors };
  });
}

/** Its colours for another scale; null as long as they are the net's own. */
export function useColors(draped: Draped | null, colors: DrapingColors): Uint8Array | null {
  const same = !draped || (draped.colored.quantity === colors.quantity && draped.colored.limit === colors.limit);
  const key = same ? null : `${colors.quantity}${colors.limit}${draped.key}`;
  const { value } = useFollowing(key, async () => ({
    of: draped!.key,
    colors: await drapingClient.call("colors", [draped!.input, colors, draped!.fineness]),
  }));
  return !same && value && value.of === draped.key ? value.colors : null;
}

/** The cell at a place common to all bodies, given like a start point. */
export function useSpot(draped: Draped | null, [u, v]: readonly [number, number]): DrapingCell | null {
  const { value } = useFollowing(draped && `${u};${v};${draped.key}`, () =>
    drapingClient.call("cellNear", [draped!.input, u, v, draped!.fineness]),
  );
  return value;
}

/** What was worked out for the kept rows; a draping of the same input is the same. */
const known = new Map<string, DrapingFigures | null>();

async function figuresOf(variant: SavedDrapingVariant): Promise<DrapingFigures | null> {
  const key = JSON.stringify(variant);
  if (!known.has(key)) {
    // A row that is not possible stays without figures
    const net = await drapingClient.call("drape", [drapingInputOf(variant), { quantity: "shear", limit: 40 }, "fine"]).catch(() => null);
    known.set(key, net?.figures ?? null);
  }
  return known.get(key)!;
}

/** The figures of the kept rows, in their order; undefined until worked out. */
export function useKeptFigures(kept: readonly SavedDrapingVariant[]): (DrapingFigures | null | undefined)[] {
  useFollowing(kept.length > 0 ? JSON.stringify(kept) : null, async () => {
    for (const variant of kept) await figuresOf(variant);
    return null;
  });
  return kept.map((variant) => known.get(JSON.stringify(variant)));
}
