import { useCallback, useEffect, useState } from "react";
import type { Pack } from "../api";
import * as api from "./api";

/** Read again when the pack changes and when the player comes back, maybe from the game. */
export function useContents(pack: Pack, onError: (error: unknown) => void) {
  const [found, setFound] = useState<{ id: string; contents: api.Contents } | null>(null);
  const { id } = pack;
  const refresh = useCallback(async () => {
    try {
      setFound({ id, contents: await api.contents(id) });
    } catch (error) {
      onError(error);
    }
  }, [id, onError]);
  useEffect(() => {
    void refresh();
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [pack, refresh]);
  return { contents: found?.id === id ? found.contents : null, refresh };
}
