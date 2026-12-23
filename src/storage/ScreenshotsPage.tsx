import { useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { Gallery } from "../history/Gallery";
import { useFresh } from "../history/HistoryPage";
import * as api from "./api";
import "../history/history.css";

/** The screenshots of all packs together. */
export function ScreenshotsPage(props: {
  packs: Pack[];
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const [shots, refresh] = useFresh(api.allScreenshots, props.onError);
  const [chosen, setChosen] = useState("");
  if (!shots) return null;

  const names = new Map(props.packs.map((p) => [p.id, p.name]));
  const withShots = props.packs.filter((p) => shots.some((s) => s.pack === p.id));
  // The last one of a pack can be deleted while that pack is chosen.
  const pack = withShots.some((p) => p.id === chosen) ? chosen : "";
  return (
    <>
      <div className="heading">
        <h1>Screenshots</h1>
        {withShots.length > 1 && (
          <select
            className="shots-pack"
            aria-label="Show screenshots of"
            value={pack}
            onChange={(e) => setChosen(e.target.value)}
          >
            <option value="">All packs</option>
            {withShots.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        )}
      </div>
      {shots.length === 0 && (
        <div className="empty">
          <h2>No screenshots yet</h2>
          <p>Press F2 in the game to take one. The ones from all your packs show up here.</p>
        </div>
      )}
      <Gallery
        key={pack}
        shots={shots
          .filter((s) => !pack || s.pack === pack)
          .map((s) => ({ ...s, packName: names.get(s.pack) }))}
        step={60}
        onDeleted={() => void refresh()}
        onNotice={props.onNotice}
        onError={props.onError}
      />
    </>
  );
}
