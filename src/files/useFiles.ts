import { useEffect, useRef, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import * as api from "./api";

interface Props {
  pack: Pack;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

function names(all: string[]) {
  if (all.length > 3) return `${all.length} files`;
  return all.length < 2 ? all.join() : `${all.slice(0, -1).join(", ")} and ${all.at(-1)}`;
}

/** Adds files from this PC to a pack, and says what happened to them. */
export function useAddFiles({ pack, onChange, onNotice, onError }: Props) {
  const [busy, setBusy] = useState(false);

  async function work(job: () => Promise<api.AddedFiles | null>) {
    setBusy(true);
    try {
      const result = await job();
      if (!result) return;
      const { added, refused, notes } = result;
      if (added.length) onChange(result.pack);
      const sentences = [
        added.length > 0 && `Added ${names(added)}.`,
        ...refused.map((text) => (/[.!?]$/.test(text) ? text : `${text}.`)),
        ...notes,
      ];
      onNotice({
        text: sentences.filter(Boolean).join(" "),
        bad: added.length === 0,
        stay: refused.length + notes.length > 0,
      });
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return {
    busy,
    add: (files: string[]) => work(() => api.addFiles(pack.id, files)),
    choose: () => work(() => api.chooseFiles(pack.id)),
  };
}

/** Lists what was put in the pack's folders, now and when the player comes back. */
export function useByHand(props: Props) {
  const { id } = props.pack;
  const latest = useRef(props);
  latest.current = props;
  useEffect(() => {
    let current = true;
    let busy = false;
    async function look() {
      if (busy) return;
      busy = true;
      try {
        const result = await api.findByHand(id);
        if (!current || !result) return;
        latest.current.onChange(result.pack);
        if (result.found.length) {
          latest.current.onNotice({ text: `Found ${names(result.found)} in the pack's folder` });
        }
      } catch {
        // The pack works without it, and opening it again tries again.
      } finally {
        busy = false;
      }
    }
    void look();
    const onFocus = () => void look();
    window.addEventListener("focus", onFocus);
    return () => {
      current = false;
      window.removeEventListener("focus", onFocus);
    };
  }, [id]);
}
