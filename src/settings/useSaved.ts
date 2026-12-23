import { useCallback, useEffect, useRef, useState } from "react";

/**
 * Settings that are saved as soon as they change. While one save runs, only the
 * newest change after it is kept, so saves can't overtake each other.
 */
export function useSaved<T>(
  load: () => Promise<T>,
  save: (value: T) => Promise<void>,
  onError: (error: unknown) => void,
) {
  const [value, setValue] = useState<T | null>(null);
  const waiting = useRef<{ value: T } | null>(null);
  const saving = useRef(false);
  const latest = useRef({ load, save, onError });
  latest.current = { load, save, onError };

  const read = useCallback(
    () => latest.current.load().then(setValue, (error) => latest.current.onError(error)),
    [],
  );
  useEffect(() => void read(), [read]);

  async function change(next: T) {
    setValue(next);
    waiting.current = { value: next };
    if (saving.current) return;
    saving.current = true;
    try {
      while (waiting.current) {
        const { value } = waiting.current;
        waiting.current = null;
        await latest.current.save(value);
      }
    } catch (error) {
      waiting.current = null;
      latest.current.onError(error);
      // Shows what is really saved.
      await read();
    } finally {
      saving.current = false;
    }
  }

  return [value, (next: T) => void change(next)] as const;
}
