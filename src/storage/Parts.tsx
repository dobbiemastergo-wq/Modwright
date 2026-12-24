import { useCallback, useEffect, useState } from "react";
import type { Pack } from "../api";
import { size } from "../history/words";
import * as api from "./api";
import "./storage.css";

/** What the space of a pack goes to: a bar, and what its colours mean. */
export function Parts({ pack }: { pack: api.StoredPack }) {
  const rest = pack.size - pack.mods - pack.worlds - pack.backups_size;
  const parts = [
    { name: "Mods", size: pack.mods, kind: "mods" },
    { name: "Worlds", size: pack.worlds, kind: "worlds" },
    { name: "Backups", size: pack.backups_size, kind: "backups" },
    { name: "Other", size: Math.max(0, rest), kind: "other" },
  ].filter((part) => part.size > 0);
  return (
    <>
      <div className="stored-bar" aria-hidden>
        {parts.map((part) => (
          <span key={part.kind} className={`part-${part.kind}`} style={{ flexGrow: part.size }} />
        ))}
      </div>
      <ul className="stored-parts">
        {parts.map((part) => (
          <li key={part.kind} className={`part-${part.kind}`}>
            {part.name} {size(part.size)}
          </li>
        ))}
      </ul>
    </>
  );
}

/** How much space a pack takes, small, for its own page. */
export function PackSize({ pack, tab }: { pack: Pack; tab: string }) {
  const [stored, setStored] = useState<api.StoredPack | null>(null);
  const measure = useCallback(() => {
    let old = false;
    // Without a size the page works just as well, so a problem is not worth a message.
    api.packStorage(pack.id).then((now) => old || setStored(now), () => {});
    return () => {
      old = true;
    };
  }, [pack.id]);
  // Worlds and backups come and go on the tabs, and while the game runs.
  useEffect(measure, [measure, pack, tab]);
  useEffect(() => {
    window.addEventListener("focus", measure);
    return () => window.removeEventListener("focus", measure);
  }, [measure]);

  return (
    <div className="pack-size">
      {stored && (
        <>
          <strong>{size(stored.size)}</strong>
          <Parts pack={stored} />
        </>
      )}
    </div>
  );
}
