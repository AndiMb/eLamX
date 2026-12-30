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

export const PARTS = { plates, strength, parts, materialPage, comparison, rawData, offline, sandwich, draping, boltedJoint, bondedJoint, profile, testEvaluation };

export const partsEn = {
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
};

export const partsDe = {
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
} satisfies Record<keyof typeof partsEn, string>;
