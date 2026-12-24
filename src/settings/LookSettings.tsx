import { useState } from "react";
import { changeLook, colours, savedLook, type Theme } from "../theme";
import { Setting } from "./controls";

const themes: [Theme, string][] = [
  ["dark", "Dark"],
  ["light", "Light"],
  ["system", "Same as Windows"],
];

/** The theme and colour of Packyard itself. */
export function LookSettings() {
  const [look, setLook] = useState(savedLook);
  const change = (part: Partial<typeof look>) => {
    const next = { ...look, ...part };
    setLook(next);
    changeLook(next);
  };

  return (
    <>
      <Setting title="Theme" text="Dark, light, or what Windows uses.">
        <div className="tabs">
          {themes.map(([theme, name]) => (
            <button key={theme} aria-pressed={look.theme === theme} onClick={() => change({ theme })}>
              {name}
            </button>
          ))}
        </div>
      </Setting>
      <Setting title="Colour" text="For buttons and highlights. Pick one, or mix your own.">
        <div className="swatches">
          {colours.map(({ name, colour }) => (
            <button
              key={colour}
              className="swatch"
              style={{ background: colour }}
              aria-label={name}
              title={name}
              aria-pressed={look.colour === colour}
              onClick={() => change({ colour })}
            />
          ))}
          <input
            type="color"
            className={colours.some((c) => c.colour === look.colour) ? undefined : "chosen"}
            aria-label="Your own colour"
            title="Your own colour"
            value={look.colour}
            onChange={(e) => change({ colour: e.target.value })}
          />
        </div>
      </Setting>
    </>
  );
}
