import { lazyPage } from "../lib/lazyPage";
import type { MaterialModule } from "./types";

export const failureBody: MaterialModule = {
  scope: "material",
  Content: lazyPage(() => import("../components/FailureBodyModuleContent").then((m) => m.FailureBodyModuleContent)),
};
