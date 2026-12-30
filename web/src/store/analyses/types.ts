import type { Unknown } from "../../lib/generated/Unknown";
import type { Getter } from "jotai";
import type { ModuleType } from "../../lib/moduleRegistry";

/** One analysis: what the project tree shows, what a file holds. */
export interface AnalysisEntry<T = unknown> {
  name: string;
  input: T;
  /** What the file has on this analysis and the core does not know. */
  unknown?: Unknown;
}

/**
 * How a kind of analysis that is kept in a list is stored.
 *
 * A module declares this in its own file in this folder and gets saving,
 * undo, duplicates, the tree and several analyses side by side with it. The
 * file is all it has to write: `listedInputFamily` (see ../analysisAtoms)
 * turns the same declaration into the atom its page edits.
 */
export interface ListedKind<T = unknown> {
  id: ModuleType;
  /** `laminate`: hangs under a laminate. `project`: about the project. */
  scope: "laminate" | "project";
  /**
   * The list's name in the project JSON the Rust core reads and writes
   * (`bolted_joints` beside `bucklings`), as `{ name, input }` entries. Null
   * for what no file holds. A list of the core's `web_extension` counts as one
   * of the project. The core ignores names it does not know, so only
   * set it once the core writes the element - otherwise a save drops the
   * entries without a word. `workspaceAtoms.test.ts` checks this against the core.
   */
  fileKey: string | null;
  /** The input a new analysis starts from; null while there is none. With `get`
   *  it can start from what the project has, a laminate for example. */
  defaultInput: ((get?: Getter) => T) | null;
}
