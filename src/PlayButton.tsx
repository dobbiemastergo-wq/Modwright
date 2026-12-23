import { useEffect, useRef, useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import { Glyph } from "./icons";
import { Dialog } from "./ui";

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
  /** Play it right away, as a shortcut asks for. */
  play?: boolean;
  onPlay?: () => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack } = props;
  const [playing, setPlaying] = usePlaying(pack.id);
  const [busy, setBusy] = useState(false);
  const [asking, setAsking] = useState(false);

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

  const play = (closeLauncher: boolean) =>
    run(async () => {
      setAsking(false);
      if (closeLauncher) {
        await api.closeLauncher();
      } else if (await api.canCloseLauncher()) {
        setAsking(true);
        return;
      }
      await api.play(pack.id);
      props.onNotice({
        text: `The Minecraft Launcher is opening with ${pack.name} selected. Just press Play there.`,
        stay: true,
      });
    });
  const stop = () =>
    run(async () => {
      await api.stop(pack.id);
      setPlaying(false);
    });

  // Only looks at this when the button appears: every shortcut opens the page anew.
  const wanted = useRef(props.play);
  const start = useRef(async () => {
    if (!wanted.current) return;
    wanted.current = false;
    props.onPlay?.();
    const running = await api.playing().catch((): string[] => []);
    if (!running.includes(pack.id)) await play(false);
  });
  useEffect(() => void start.current(), []);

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
    <>
      <button className="primary big" disabled={busy} onClick={() => void play(false)}>
        <Glyph name="play" />
        {busy ? "Getting ready…" : "Play"}
      </button>
      {asking && (
        <Dialog title="Close the Minecraft Launcher?" onClose={() => setAsking(false)}>
          <p>
            It can't pick up {pack.name} while it's open. Close it now? It opens again by itself.
          </p>
          <div className="buttons">
            <button onClick={() => setAsking(false)}>Cancel</button>
            <button className="primary" onClick={() => void play(true)}>
              Close it and play
            </button>
          </div>
        </Dialog>
      )}
    </>
  );
}
