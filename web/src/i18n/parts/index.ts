// The texts of the areas that are worked on side by side, one file each, so
// that adding one never touches a file somebody else is in. Every file's keys
// start with its own name (checked in ../catalogs.test.ts).
import * as plates from "./plates";
import * as strength from "./strength";
import * as parts from "./parts";
import * as materialPage from "./materialPage";
import * as comparison from "./comparison";
import * as rawData from "./rawData";
import * as offline from "./offline";
import * as sandwich from "./sandwich";
import * as draping from "./draping";
import * as boltedJoint from "./boltedJoint";
import * as bondedJoint from "./bondedJoint";
import * as profile from "./profile";
import * as testEvaluation from "./testEvaluation";
import * as coreError from "./coreError";

export const PARTS = { plates, strength, parts, materialPage, comparison, rawData, offline, sandwich, draping, boltedJoint, bondedJoint, profile, testEvaluation, coreError };

// Functions, because the bundler leaves out one that is not called, but not a
// list put together: each catalog takes its own language only (see
// vite/oneLanguage.ts).
export const partsEn = () => ({
  ...plates.en,
  ...strength.en,
  ...parts.en,
  ...materialPage.en,
  ...comparison.en,
  ...rawData.en,
  ...offline.en,
  ...sandwich.en,
  ...draping.en,
  ...boltedJoint.en,
  ...bondedJoint.en,
  ...profile.en,
  ...testEvaluation.en,
  ...coreError.en,
});

export const partsDe = () => ({
  ...plates.de,
  ...strength.de,
  ...parts.de,
  ...materialPage.de,
  ...comparison.de,
  ...rawData.de,
  ...offline.de,
  ...sandwich.de,
  ...draping.de,
  ...boltedJoint.de,
  ...bondedJoint.de,
  ...profile.de,
  ...testEvaluation.de,
  ...coreError.de,
}) satisfies Record<keyof ReturnType<typeof partsEn>, string>;
