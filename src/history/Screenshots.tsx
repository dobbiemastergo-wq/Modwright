import { useCallback } from "react";
import * as api from "./api";
import { Gallery } from "./Gallery";
import { type SectionProps, useFresh } from "./HistoryPage";

export function Screenshots({ pack, onNotice, onError }: SectionProps) {
  const load = useCallback(() => api.listScreenshots(pack.id), [pack.id]);
  const [shots, refresh, waits] = useFresh(load, onError, `screenshots ${pack.id}`);
  if (!shots) return waits && <section className="history-section waits" />;
  return (
    <section className="history-section">
      <h2>Screenshots</h2>
      {shots.length === 0 && <p className="none">Press F2 in the game to take one.</p>}
      <Gallery
        shots={shots.map((shot) => ({ ...shot, pack: pack.id }))}
        step={8}
        onDeleted={() => void refresh()}
        onNotice={onNotice}
        onError={onError}
      />
    </section>
  );
}
