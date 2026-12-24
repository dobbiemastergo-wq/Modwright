import { useEffect, useRef, useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import { GAME_ENDED } from "./crash/Crash";
import { downloads, useJobs } from "./downloads/downloads";
import { changing, type Task } from "./downloads/queue";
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
  useEffect(() => {
    if (!playing) return;
    return () => void window.dispatchEvent(new Event(GAME_ENDED));
  }, [playing]);
  return [playing, setPlaying] as const;
}

const playKey = (id: string) => `play ${id}`;

/**
 * Most of the time this takes a moment. The first time with a mod loader can take
 * minutes, and then it's in the download list.
 */
export function prepareToPlay<T>(pack: api.Pack, task: Pick<Task<T>, "work" | "done">) {
  return downloads.run({
    label: `Setting up ${api.loaderNames[pack.loader]} for ${pack.name}`,
    key: playKey(pack.id),
    hide: "at first",
    ...task,
  });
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
  const jobs = useJobs();
  const change = changing(jobs, pack.id);
  const preparing = jobs.find((job) => job.task.key === playKey(pack.id));
  const shown = useRef(true);
  useEffect(() => {
    shown.current = true;
    return () => void (shown.current = false);
  }, []);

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
      // The game would start with half of a change, or keep it from finishing.
      await downloads.until(() => !changing(downloads.jobs, pack.id));
      // Someone who went elsewhere doesn't expect a game anymore.
      if (!shown.current) return;
      if (closeLauncher) {
        await api.closeLauncher();
      } else if (await api.canCloseLauncher()) {
        setAsking(true);
        return;
      }
      prepareToPlay(pack, {
        work: (onStep) => api.play(pack.id, onStep),
        done: () =>
          props.onNotice({
            text: `The Minecraft Launcher is opening with ${pack.name} selected. Just press Play there.`,
            stay: true,
          }),
      });
    });
  const stop = () =>
    run(async () => {
      await api.stop(pack.id);
      setPlaying(false);
    });

  // Once is enough: every shortcut opens the page anew.
  const started = useRef(false);
  async function start() {
    if (!props.play || started.current) return;
    started.current = true;
    props.onPlay?.();
    const running = await api.playing().catch((): string[] => []);
    const already = downloads.jobs.some((job) => job.task.key === playKey(pack.id));
    if (!already && !running.includes(pack.id)) await play(false);
  }
  useEffect(() => void start(), [props.play]);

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
  let text = "Play";
  if (busy && change) text = "Starts after download…";
  else if (preparing && !preparing.hidden) text = `Setting up ${api.loaderNames[pack.loader]}…`;
  else if (busy || preparing) text = "Getting ready…";
  return (
    <>
      <button
        className="primary big"
        disabled={busy || preparing !== undefined}
        title={busy ? change?.task.label : undefined}
        onClick={() => void play(false)}
      >
        <Glyph name="play" />
        {text}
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
