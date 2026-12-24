import { useCallback, useEffect, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import * as api from "./api";
import { Logs } from "./Logs";
import { Screenshots } from "./Screenshots";
import { duration, when } from "./words";
import { Worlds } from "./Worlds";
import "./history.css";

export interface SectionProps {
  pack: Pack;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

/** Loads something now, and again whenever the player comes back from the game. */
export function useFresh<T>(load: () => Promise<T>, onError: (error: unknown) => void) {
  const [value, setValue] = useState<T | null>(null);
  const refresh = useCallback(async () => {
    try {
      setValue(await load());
    } catch (error) {
      onError(error);
    }
  }, [load, onError]);
  useEffect(() => {
    void refresh();
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [refresh]);
  return [value, refresh] as const;
}

/** What playing a pack leaves behind: its worlds, screenshots and logs. */
export function HistoryPage(
  props: SectionProps & { onChange: (pack: Pack) => void; onAddMap: () => void },
) {
  const { pack, onError } = props;
  const load = useCallback(() => api.playTime(pack.id), [pack.id]);
  const [time] = useFresh(load, onError);
  return (
    <>
      <div className="played">
        <p>
          {time &&
            (time.seconds || time.last_played
              ? `Played for ${duration(time.seconds)}` +
                (time.last_played ? ` · last on ${when(time.last_played)}` : "")
              : "You haven't played this pack yet")}
        </p>
        <button onClick={() => void api.openPackFolder(pack.id).catch(onError)}>
          Open pack folder
        </button>
      </div>
      <Worlds {...props} />
      <Screenshots {...props} />
      <Logs {...props} />
    </>
  );
}
