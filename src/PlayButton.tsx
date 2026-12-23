import { useEffect, useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import { Glyph } from "./icons";

const CHECK_EVERY = 2000;

/** Whether this pack's game is running, also when it was started elsewhere. */
function usePlaying(id: string) {
  const [playing, setPlaying] = useState(false);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    let current = true;
    async function check() {
      // If a check fails, keep what we knew and try again.
      const running = await api.playing().catch(() => null);
      if (!current) return;
      if (running) setPlaying(running.includes(id));
      timer = setTimeout(() => void check(), CHECK_EVERY);
    }
    void check();
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [id]);
  return [playing, setPlaying] as const;
}

/** Hands the pack to the official launcher, and shows when its game is running. */
export function PlayButton(props: {
  pack: api.Pack;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack } = props;
  const [playing, setPlaying] = usePlaying(pack.id);
  const [busy, setBusy] = useState(false);

  async function run(action: () => Promise<void>) {
    setBusy(true);
    try {
      await action();
    } catch (error) {
      props.onError(error);
    } finally {
      setBusy(false);
    }
  }

  const play = () =>
    run(async () => {
      await api.play(pack.id);
      props.onNotice({
        text: `The Minecraft Launcher is opening. Pick ${pack.name} next to its Play button, then press Play.`,
        stay: true,
      });
    });
  const stop = () =>
    run(async () => {
      await api.stop(pack.id);
      setPlaying(false);
    });

  if (playing) {
    return (
      <>
        <span className="playing" role="status">
          Playing
        </span>
        <button className="big" disabled={busy} onClick={() => void stop()}>
          <Glyph name="stop" />
          {busy ? "Stopping…" : "Stop"}
        </button>
      </>
    );
  }
  return (
    <button className="primary big" disabled={busy} onClick={() => void play()}>
      <Glyph name="play" />
      {busy ? "Getting ready…" : "Play"}
    </button>
  );
}
