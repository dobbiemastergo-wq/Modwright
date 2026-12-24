import { useEffect, useState } from "react";
import type { Pack } from "../api";
import type { World } from "../history/api";
import { when } from "../history/words";
import { Glyph } from "../icons";
import { Progress } from "../ui";
import * as api from "./api";

const onOrOff: Record<string, string> = { true: "On", false: "Off" };

/** What is known about a world: its seed, rules and advancements. */
export function AboutWorld({ pack, world }: { pack: Pack; world: World }) {
  const [details, setDetails] = useState<api.WorldDetails | null>(null);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState("");

  // Again after playing, because the game changes these.
  useEffect(() => {
    let current = true;
    api.worldDetails(pack.id, world.folder).then(
      (result) => current && setDetails(result),
      (e) => current && setError(String(e)),
    );
    return () => {
      current = false;
    };
  }, [pack.id, world.folder, world.last_played]);

  async function copy(seed: string) {
    try {
      await navigator.clipboard.writeText(seed);
      setCopied(true);
      setError("");
    } catch {
      setError("Couldn't copy the seed. Select it and press Ctrl+C.");
    }
  }

  if (!details && !error) return <Progress label="Reading the world" step={null} />;
  return (
    <>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {details && (
        <>
          <dl className="world-facts">
            <div>
              <dt>Seed</dt>
              <dd>
                <span className="seed">{details.seed ?? "Unknown"}</span>
                {details.seed && (
                  <button onClick={() => void copy(details.seed!)}>
                    <Glyph name="copy" />
                    {copied ? "Copied" : "Copy seed"}
                  </button>
                )}
              </dd>
            </div>
            {details.difficulty && (
              <div>
                <dt>Difficulty</dt>
                <dd>{details.difficulty}</dd>
              </div>
            )}
            {details.cheats !== null && (
              <div>
                <dt>Commands</dt>
                <dd>{details.cheats ? "Allowed" : "Not allowed"}</dd>
              </div>
            )}
          </dl>
          <h3>Advancements</h3>
          {details.advancements.length === 0 && (
            <p>None yet. They show up here once you have played this world.</p>
          )}
          {details.advancements.map((tab, i) => {
            const done = tab.advancements.filter((a) => a.done).length;
            return (
              <details key={i}>
                <summary>
                  <span>{tab.name}</span>
                  <progress value={done} max={tab.advancements.length} aria-hidden />
                  <span>
                    {done} of {tab.advancements.length}
                  </span>
                </summary>
                <ul className="advancements">
                  {tab.advancements.map((advancement, j) => (
                    <li key={j} className={advancement.done ? "done" : undefined}>
                      <Glyph name={advancement.done ? "check" : "more"} />
                      <div>
                        <strong>{advancement.title}</strong>
                        <span>{advancement.description}</span>
                        {advancement.done && (
                          <span>
                            Done{advancement.done_at !== null && ` ${when(advancement.done_at)}`}
                          </span>
                        )}
                      </div>
                    </li>
                  ))}
                </ul>
              </details>
            );
          })}
          <h3>Rules</h3>
          {details.rules.length === 0 ? (
            <p>This world doesn't say which rules it has.</p>
          ) : (
            <details>
              <summary>
                <span>All rules</span>
                <span>{details.rules.length}</span>
              </summary>
              <dl className="world-rules">
                {details.rules.map((rule) => (
                  <div key={rule.name}>
                    <dt>{rule.name}</dt>
                    <dd>{onOrOff[rule.value] ?? rule.value}</dd>
                  </div>
                ))}
              </dl>
            </details>
          )}
        </>
      )}
    </>
  );
}
