import { describe, expect, it } from "vitest";
import { translate, type MessageKey, type MessageParams } from "../i18n";
import { plyName } from "./plyName";

const t = (key: MessageKey, params?: MessageParams) => translate("de", key, params);
const stack = (count: number, symmetric: boolean, withMiddleLayer = false) => ({
  layers: Array.from({ length: count }, (_, i) => ({ id: `${i}`, name: "", angle: 0, thickness: 1, materialId: "m", criterionId: "puck" as const })),
  symmetric,
  withMiddleLayer,
});

describe("the name of a ply in a result", () => {
  it("leads a mirrored ply back to the one that was entered", () => {
    expect(plyName(4, stack(8, true), t)).toBe("Lage 4");
    expect(plyName(13, stack(8, true), t)).toBe("Lage 13 (= Lage 4, gespiegelt)");
    // The middle ply is there once: 1 2 3 2 1.
    expect(plyName(3, stack(3, true, true), t)).toBe("Lage 3");
    expect(plyName(4, stack(3, true, true), t)).toBe("Lage 4 (= Lage 2, gespiegelt)");
    expect(plyName(5, stack(8, false), t)).toBe("Lage 5");
  });
});
