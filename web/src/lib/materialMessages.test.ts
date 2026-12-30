import { afterEach, expect, it } from "vitest";
import { translate } from "../i18n";
import { nameMaterialsWith } from "./coreMessages";
import { defaultMaterial } from "./constants";
import { buildCltRequest, laminateDtoOf } from "../store/derivedAtoms";
import { defaultLaminateConfig, defaultLoadCase } from "../store/laminateAtoms";
import { elamx } from "./wasm";

afterEach(() => nameMaterialsWith(() => undefined));

it("names the material a request sent without its name", async () => {
  nameMaterialsWith((id) => (id === "m-1" ? "Mein CFK" : undefined));
  const config = { ...defaultLaminateConfig("l", "L", "m-1") };
  config.layers = [{ id: "p", name: "", angle: 0, thickness: 1, materialId: "m-1", criterionId: "puck" }];
  const request = buildCltRequest(laminateDtoOf(config), { "m-1": { ...defaultMaterial(), id: "m-1", name: "", nue12: 5 } }, defaultLoadCase("1"));
  const message = await elamx.compute_clt(JSON.stringify(request)).then(
    () => "",
    (e: unknown) => (e instanceof Error ? e.message : String(e)),
  );
  expect(translate("de", "coreError.plain", { message })).toMatch(/^Material „Mein CFK“: ν∥⊥ = 5 muss kleiner als/);
});
