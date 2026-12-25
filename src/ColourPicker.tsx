import { type CSSProperties, type PointerEvent, type ReactNode, useId, useState } from "react";
import { fromHsv, type Hsv, toHsv } from "./colour";

/** The part of Chromium that picks a colour from anywhere on the screen. */
declare const EyeDropper: { new (): { open: () => Promise<{ sRGBHex: string }> } };

const clamp = (part: number) => Math.min(1, Math.max(0, part));
const percent = (part: number) => `${Math.round(part * 100)}%`;

/** A button showing a colour, which opens a panel to pick any other one. */
export function ColourPicker(props: {
  label: string;
  /** As `#rrggbb`. */
  value: string;
  onChange: (value: string) => void;
  className?: string;
  children?: ReactNode;
}) {
  const id = useId();
  const [picked, setPicked] = useState(() => toHsv(props.value));
  const [typed, setTyped] = useState<string | null>(null);
  // Kept while it still is the colour: black and white don't say which hue they were.
  const hsv = fromHsv(picked) === props.value ? picked : toHsv(props.value);
  const [hue, saturation, value] = hsv;

  function pick(next: Hsv) {
    setPicked(next);
    setTyped(null);
    props.onChange(fromHsv(next));
  }

  function point(event: PointerEvent<HTMLDivElement>) {
    const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
    pick([
      hue,
      clamp((event.clientX - left) / width),
      1 - clamp((event.clientY - top) / height),
    ]);
  }

  const arrows: Record<string, [number, number]> = {
    ArrowLeft: [-0.02, 0],
    ArrowRight: [0.02, 0],
    ArrowUp: [0, 0.02],
    ArrowDown: [0, -0.02],
  };

  return (
    <>
      <button
        type="button"
        className={`colour-button ${props.className ?? ""}`}
        aria-label={props.label}
        title={props.label}
        popoverTarget={id}
      >
        <span className="colour-chip" style={{ background: props.value }} />
        {props.children}
      </button>
      <div
        className="colour-picker"
        id={id}
        popover="auto"
        role="group"
        aria-label={props.label}
        onToggle={() => setTyped(null)}
      >
        <div
          className="colour-field"
          style={{ "--hue": fromHsv([hue, 1, 1]) } as CSSProperties}
          tabIndex={0}
          role="slider"
          aria-label="Saturation and brightness"
          aria-valuenow={Math.round(saturation * 100)}
          aria-valuetext={`Saturation ${percent(saturation)}, brightness ${percent(value)}`}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            point(e);
          }}
          onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && point(e)}
          onKeyDown={(e) => {
            const move = arrows[e.key];
            if (!move) return;
            e.preventDefault();
            pick([hue, clamp(saturation + move[0]), clamp(value + move[1])]);
          }}
        >
          <span style={{ left: percent(saturation), top: percent(1 - value) }} />
        </div>
        <input
          type="range"
          className="colour-hue"
          aria-label="Hue"
          min={0}
          max={360}
          value={Math.round(hue)}
          onChange={(e) => pick([e.target.valueAsNumber, saturation, value])}
        />
        <div className="colour-row">
          <span className="colour-chip" style={{ background: props.value }} />
          <input
            type="text"
            aria-label="Colour code"
            spellCheck={false}
            maxLength={7}
            value={typed ?? props.value}
            onChange={(e) => {
              setTyped(e.target.value);
              const hex = `#${e.target.value.trim().replace(/^#/, "")}`.toLowerCase();
              if (/^#[0-9a-f]{6}$/.test(hex)) props.onChange(hex);
            }}
            onBlur={() => setTyped(null)}
            // It can sit in a form, which Enter would send.
            onKeyDown={(e) => e.key === "Enter" && e.preventDefault()}
          />
          {"EyeDropper" in window && (
            <button
              type="button"
              onClick={() =>
                new EyeDropper()
                  .open()
                  .then(({ sRGBHex }) => pick(toHsv(sRGBHex.toLowerCase())))
                  // Closed with Escape.
                  .catch(() => {})
              }
            >
              From screen
            </button>
          )}
        </div>
      </div>
    </>
  );
}
