import { useCallback, useLayoutEffect, useRef } from "react";

/** The same function every time, that does what the newest one does. For rows that only redraw when they change. */
export function useStable<A extends unknown[], R>(newest: (...args: A) => R) {
  const latest = useRef(newest);
  useLayoutEffect(() => {
    latest.current = newest;
  });
  return useCallback((...args: A) => latest.current(...args), []);
}
