import { useCallback, useEffect, useRef, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { Dialog, Icon } from "../ui";
import * as api from "./api";
import { RemoveFile } from "./RemoveFile";
import "./trying.css";

const CHECK_EVERY = 5000;

const keyOf = (trial: api.Trial) => `${trial.pack} ${trial.project}`;

export type Trials = ReturnType<typeof useTrials>;

/** The mods on trial in all packs, and the one to ask about after a game. */
export function useTrials(packs: Pack[] | null, onError: (error: unknown) => void) {
  const [trials, setTrials] = useState<api.Trial[]>([]);
  const [asking, setAsking] = useState<api.Trial | null>(null);
  const [undoing, setUndoing] = useState<api.Trial | null>(null);
  /** The player answered "Later". They can still answer on the pack's page. */
  const later = useRef(new Set<string>());

  const refresh = useCallback(async () => {
    try {
      const all = await api.listTrials();
      setTrials(all);
      const played = all.find(
        (t) => (t.state === "fine" || t.state === "crashed") && !later.current.has(keyOf(t)),
      );
      // Not on top of something the player is doing.
      if (played && !document.querySelector("dialog[open]")) setAsking(played);
    } catch (error) {
      onError(error);
    }
  }, [onError]);

  // The game runs outside the app, so look again when the player comes back.
  useEffect(() => {
    if (!packs) return;
    void refresh();
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [packs, refresh]);

  const playing = trials.some((t) => t.state === "playing");
  useEffect(() => {
    if (!playing) return;
    const timer = setInterval(() => void refresh(), CHECK_EVERY);
    return () => clearInterval(timer);
  }, [playing, refresh]);

  return {
    trials,
    asking,
    undoing,
    later: (trial: api.Trial) => {
      later.current.add(keyOf(trial));
      setAsking(null);
    },
    undo: (trial: api.Trial | null) => {
      setAsking(null);
      setUndoing(trial);
    },
    keep: async (trial: api.Trial) => {
      setAsking(null);
      try {
        await api.keepMod(trial.pack, trial.project);
      } catch (error) {
        onError(error);
      }
      await refresh();
    },
  };
}

/** Asks about a mod after it was played with, whatever page is open. */
export function TrialQuestion(props: {
  packs: Pack[];
  trials: Trials;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { packs, trials } = props;
  const { asking, undoing } = trials;
  const packOf = (trial: api.Trial | null) => packs.find((p) => p.id === trial?.pack);
  const undoingIn = packOf(undoing);
  if (undoing && undoingIn) {
    return (
      <RemoveFile
        key={keyOf(undoing)}
        undo
        pack={undoingIn}
        files={[undoing]}
        onChange={props.onChange}
        onNotice={props.onNotice}
        onError={props.onError}
        onClose={() => trials.undo(null)}
      />
    );
  }
  const pack = packOf(asking);
  if (!asking || !pack) return null;
  return (
    <Dialog key={keyOf(asking)} title={`Keep ${asking.title}?`} onClose={() => trials.later(asking)}>
      <p>
        {asking.state === "crashed"
          ? `${pack.name} crashed while you were trying it.`
          : `You tried it in ${pack.name}.`}
      </p>
      <div className="buttons">
        <button className="quiet" onClick={() => trials.later(asking)}>
          Later
        </button>
        <button onClick={() => trials.undo(asking)}>Undo</button>
        <button className="primary" onClick={() => void trials.keep(asking)}>
          Keep
        </button>
      </div>
    </Dialog>
  );
}

const states: Record<api.Trial["state"], string> = {
  not_played: "On trial. Play to see if you like it.",
  playing: "On trial. You're playing with it now.",
  fine: "On trial. The game started fine with it.",
  crashed: "On trial. The game crashed.",
  unclear: "On trial. The game didn't get to the menu.",
};

/** The mods on trial in one pack. */
export function PackTrials({ pack, trials }: { pack: Pack; trials: Trials }) {
  const own = trials.trials.filter((t) => t.pack === pack.id);
  if (own.length === 0) return null;
  return (
    <ul className="list trials" aria-label="Mods on trial">
      {own.map((trial) => (
        <li key={trial.project}>
          <Icon url={trial.icon_url} title={trial.title} />
          <div className="what">
            <strong>{trial.title}</strong>
            <span>{states[trial.state]}</span>
          </div>
          <button
            aria-label={`Undo ${trial.title}`}
            disabled={trial.state === "playing"}
            onClick={() => trials.undo(trial)}
          >
            Undo
          </button>
          <button
            className="primary"
            aria-label={`Keep ${trial.title}`}
            onClick={() => void trials.keep(trial)}
          >
            Keep
          </button>
        </li>
      ))}
    </ul>
  );
}
