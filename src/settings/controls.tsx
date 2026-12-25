import { createContext, type CSSProperties, type ReactNode, useContext, useEffect, useRef, useState } from "react";
import { Status } from "../ui";
import type { GameWindow, MemoryAdvice } from "./api";

/** The setting that the quick search goes to, until it is on the screen. */
export const ToSetting = createContext<{ title: string; onShown: () => void } | null>(null);

export function Setting(props: {
  title: string;
  /** Only what the title and the control don't say. */
  text?: ReactNode;
  /** Goes back to the setting for all packs. Missing when that is used already. */
  onReset?: () => void;
  children: ReactNode;
}) {
  const to = useContext(ToSetting);
  const section = useRef<HTMLElement>(null);
  const [found, setFound] = useState(false);
  useEffect(() => {
    if (to?.title !== props.title) return;
    section.current?.scrollIntoView({ block: "center" });
    // Ready to change right away: the slider or box if there is one, or else the choice it has.
    const first = (which: string) =>
      section.current?.querySelector<HTMLElement>(`.setting-control ${which}`);
    const control = first("input:not([hidden])") ?? first("select") ?? first('[aria-pressed="true"]');
    (control ?? first("button"))?.focus({ preventScroll: true });
    setFound(true);
    to.onShown();
  }, [to, props.title]);
  return (
    <section
      ref={section}
      className={`setting ${found ? "found" : ""}`}
      aria-label={props.title}
      onAnimationEnd={() => setFound(false)}
    >
      <div className="setting-text">
        <h2>{props.title}</h2>
        {props.text && <p>{props.text}</p>}
        {props.onReset && (
          <button className="quiet" onClick={props.onReset}>
            Use the setting for all packs
          </button>
        )}
      </div>
      <div className="setting-control">{props.children}</div>
    </section>
  );
}

/** Choosing between letting Packyard or Minecraft decide, and deciding yourself. */
function Automatic(props: { automatic: boolean; onChange: (automatic: boolean) => void }) {
  return (
    <div className="tabs">
      <button aria-pressed={props.automatic} onClick={() => props.onChange(true)}>
        Automatic
      </button>
      <button aria-pressed={!props.automatic} onClick={() => props.onChange(false)}>
        Choose myself
      </button>
    </div>
  );
}

export function Memory(props: {
  value: number | null;
  advice: MemoryAdvice;
  /** Where the slider starts. */
  suggested: number;
  /** What this pack usually needs. */
  needed?: number;
  automaticText: string;
  onChange: (value: number | null) => void;
}) {
  const { value, advice, needed } = props;
  const max = Math.max(advice.total - 1, props.suggested, value ?? 0);
  return (
    <>
      <Automatic
        automatic={value === null}
        onChange={(automatic) => props.onChange(automatic ? null : props.suggested)}
      />
      {value === null ? (
        <p>{props.automaticText}</p>
      ) : (
        <label className="slider">
          <strong>{value} GB</strong>
          <input
            type="range"
            style={{ "--fill": `${((value - 1) / Math.max(1, max - 1)) * 100}%` } as CSSProperties}
            aria-label="RAM in GB"
            min={1}
            max={max}
            value={value}
            onChange={(e) => props.onChange(e.target.valueAsNumber)}
          />
          <span>{advice.total} GB in this PC</span>
        </label>
      )}
      {value !== null && value > advice.most ? (
        <Status
          kind="bad"
          text={`Too much for this PC. Windows needs some too, so stay at ${advice.most} GB or less.`}
        />
      ) : (
        needed !== undefined &&
        (value ?? props.suggested) < needed && (
          <Status kind="careful" text={`A pack this size usually needs about ${needed} GB.`} />
        )
      )}
    </>
  );
}

/** A text box that is saved when the player leaves it or presses Enter. */
export function TextSetting(props: {
  label: string;
  value: string;
  placeholder?: string;
  maxLength?: number;
  number?: boolean;
  onChange: (value: string) => void;
}) {
  const [text, setText] = useState(props.value);
  useEffect(() => setText(props.value), [props.value]);
  return (
    <input
      aria-label={props.label}
      value={text}
      placeholder={props.placeholder}
      maxLength={props.maxLength}
      inputMode={props.number ? "numeric" : undefined}
      spellCheck={false}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => {
        if (text !== props.value) props.onChange(text);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
      }}
    />
  );
}

const usualWindow: GameWindow = { width: 1280, height: 720 };

export function WindowSize(props: {
  value: GameWindow | null;
  onChange: (value: GameWindow | null) => void;
}) {
  const { value } = props;
  const side = (name: keyof GameWindow, label: string) =>
    value && (
      <TextSetting
        label={label}
        number
        value={String(value[name])}
        onChange={(text) => props.onChange({ ...value, [name]: Number.parseInt(text) || 0 })}
      />
    );
  return (
    <>
      <Automatic
        automatic={value === null}
        onChange={(automatic) => props.onChange(automatic ? null : usualWindow)}
      />
      {value && (
        <div className="size">
          {side("width", "Width")}
          <span>by</span>
          {side("height", "Height")}
        </div>
      )}
    </>
  );
}

export function Check(props: { label: string; checked: boolean; onChange: (checked: boolean) => void }) {
  return (
    <label className="check">
      <input
        type="checkbox"
        checked={props.checked}
        onChange={(e) => props.onChange(e.target.checked)}
      />
      {props.label}
    </label>
  );
}
