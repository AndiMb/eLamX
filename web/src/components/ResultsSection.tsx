import { useState } from "react";
import { useAtomValue } from "jotai";
import { cltErrorFamily, layerResultsFamily, solvedStrainsFamily } from "../store/derivedAtoms";
import { useIsNarrow } from "../lib/useIsMobile";
import { SummaryPanel } from "./SummaryPanel";
import { LayerResultsPanel } from "./LayerResultsPanel";
import { LaminateInfoPanel } from "./LaminateInfoPanel";
import { AbdExplanation } from "./AbdExplanation";
import { AngleSweepChart } from "./charts/AngleSweepChart";
import { AbdHeatmap } from "./charts/AbdHeatmap";
import { ThroughThicknessSheet } from "./ThroughThicknessSheet";
import { StrainShapeView } from "./charts/StrainShapeView";
import { Panel } from "./Panel";
import { Tabs } from "./Tabs";
import { useT } from "../i18n";

const VIEWS = ["distribution", "constants", "polar", "shape", "derivation"] as const;
type View = (typeof VIEWS)[number];

/**
 * The ply table, and one further view at a time.
 *
 * eLamX opens these from buttons beside the table, each in a window of its
 * own. As cards one under the other they made the page 4.4 screens long; as
 * tabs each is one press away, and only the open one is computed and drawn.
 */
export function ResultsSection({ laminateId }: { laminateId: string }) {
  const t = useT();
  const narrow = useIsNarrow();
  const error = useAtomValue(cltErrorFamily(laminateId));
  const layers = useAtomValue(layerResultsFamily(laminateId));
  // Undefined until someone chooses: beside the ply table a wide screen has
  // room for the distribution, a phone opens nothing unasked.
  const [chosen, setChosen] = useState<View | null | undefined>(undefined);
  const view = chosen === undefined ? (narrow ? null : "distribution") : chosen;

  return (
    <>
      {/* The text itself comes from the core and is not translated: it is
          diagnostic detail, and has to be reportable. */}
      {error && <p className="error">{t("results.error", { message: error })}</p>}
      {layers && (
        <>
          <LayerResultsPanel laminateId={laminateId} />
          <Tabs
            label={t("results.views")}
            tabs={VIEWS.map((id) => ({ id, label: t(`results.view.${id}`) }))}
            value={view}
            onChange={(id) => setChosen(id === view ? null : id)}
          />
          <div className="dash">
            {view === "distribution" && <ThroughThicknessSheet laminateId={laminateId} />}
            {view === "constants" && (
              <>
                <SummaryPanel laminateId={laminateId} />
                <LaminateInfoPanel laminateId={laminateId} />
              </>
            )}
            {view === "polar" && <AngleSweepChart laminateId={laminateId} />}
            {view === "shape" && (
              <Panel className="strain-card" title={t("strainShape.title")}>
                <DeformedSquare laminateId={laminateId} />
              </Panel>
            )}
            {view === "derivation" && (
              <>
                <AbdHeatmap laminateId={laminateId} />
                <div className="how-group">
                  <AbdExplanation laminateId={laminateId} />
                </div>
              </>
            )}
          </div>
        </>
      )}
    </>
  );
}

/** Reads the solved strains and hands them to the view, which stays a pure
 *  function of six numbers. */
function DeformedSquare({ laminateId }: { laminateId: string }) {
  const strains = useAtomValue(solvedStrainsFamily(laminateId));
  if (!strains) return null;
  return <StrainShapeView strains={strains} />;
}
