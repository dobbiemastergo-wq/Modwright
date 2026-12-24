import { useCallback, useRef, useState } from "react";

/**
 * Changes that show right away and are saved one after the other, so that nothing has
 * to be locked meanwhile. `chosen` is what the player chose, by name, for as long as
 * that isn't all saved. `settle` reads what is really there once everything is.
 */
export function useQueue<T>(settle: () => Promise<unknown>, onError: (error: unknown) => void) {
  const [chosen, setChosen] = useState<ReadonlyMap<string, T>>(new Map());
  const last = useRef(Promise.resolve());
  const left = useRef(0);
  const latest = useRef({ settle, onError });
  latest.current = { settle, onError };

  const choose = useCallback((choices: [string, T][], save: () => Promise<unknown>) => {
    left.current++;
    setChosen((now) => new Map([...now, ...choices]));
    last.current = last.current.then(async () => {
      try {
        await save();
      } catch (error) {
        latest.current.onError(error);
      }
      // Something newer is still waiting, and settles this too.
      if (left.current === 1) await latest.current.settle();
      if (--left.current === 0) setChosen(new Map());
    });
  }, []);
  return [chosen, choose] as const;
}
