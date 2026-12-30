import type { ListedKind } from "./types";
import { boltedJointKind } from "./boltedJoint";
import { bondedJointKind } from "./bondedJoint";
import { drapingKind } from "./draping";
import { profileKind } from "./profile";
import { sandwichKind } from "./sandwich";
import { testEvaluationKind } from "./testEvaluation";

export type { AnalysisEntry, ListedKind } from "./types";

/** Every kind kept in a list. Complete on purpose, with the ones still to
 *  come: whoever fills one in edits its file and not this one. */
export const LISTED_KINDS: readonly ListedKind[] = [
  boltedJointKind,
  bondedJointKind,
  profileKind,
  sandwichKind,
  drapingKind,
  testEvaluationKind,
];
