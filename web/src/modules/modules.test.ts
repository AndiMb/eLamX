import { describe, expect, it } from "vitest";
import { MODULE_LIST } from "../lib/moduleRegistry";
import { LISTED_KINDS } from "../store/analyses";
import { availableModules, isAvailable, MODULE_VIEWS, openableModule } from "./index";

describe("the modules and what they show", () => {
  it("agree with the registry on what each is about", () => {
    for (const mod of MODULE_LIST) expect(MODULE_VIEWS[mod.id].scope, mod.id).toBe(mod.scope);
    for (const kind of LISTED_KINDS) expect(MODULE_VIEWS[kind.id].scope, kind.id).toBe(kind.scope);
  });

  it("are listed and opened only with content", () => {
    for (const mod of MODULE_LIST) {
      const listed = availableModules(mod.scope).some((m) => m.id === mod.id);
      expect(listed, mod.id).toBe(isAvailable(mod.id));
      expect(openableModule(mod.scope, mod.id) !== null, mod.id).toBe(isAvailable(mod.id));
    }
  });

  it("are not opened through an address of another scope, or an unknown one", () => {
    expect(openableModule("material", "clt")).toBeNull();
    expect(openableModule("laminate", "gone")).toBeNull();
    expect(openableModule("laminate", undefined)).toBeNull();
  });
});
