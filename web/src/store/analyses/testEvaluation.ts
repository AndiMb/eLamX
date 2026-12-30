import type { CouponInput } from "../../lib/generated/CouponInput";
import type { ListedKind } from "./types";

/** Series of coupon tests, `<coupontest>` in the file. */
export const testEvaluationKind: ListedKind<CouponInput> = {
  id: "testEvaluation",
  scope: "project",
  fileKey: "coupon_tests",
  defaultInput: () => ({ values: "", unit: "MPa", modified_cv: false }),
};
