import { type ReactNode, useEffect, useRef } from "react";
import type { Step } from "./api";

/** A steady colour for a pack, so it is easy to spot in the library. */
export function hue(id: string) {
  let sum = 0;
  for (const c of id) sum = (sum * 31 + c.charCodeAt(0)) % 360;
  return sum;
}

export function Art({ id, name, size }: { id: string; name: string; size: "large" | "small" }) {
  return (
    <div className={`art ${size}`} style={{ "--hue": hue(id) } as React.CSSProperties} aria-hidden>
      {[...name][0]?.toUpperCase()}
    </div>
  );
}

export function Icon({ url, title }: { url: string | null; title: string }) {
  return url ? (
    <img className="icon" src={url} alt="" loading="lazy" />
  ) : (
    <div className="icon blank" aria-hidden>
      {[...title][0]?.toUpperCase()}
    </div>
  );
}

export function Progress({ label, step }: { label: string; step: Step | null }) {
  return (
    <div className="progress" role="status">
      <span>{step?.total ? `${label} (${step.done} of ${step.total})` : label}</span>
      <progress value={step?.total ? step.done : undefined} max={step?.total || undefined} />
    </div>
  );
}

/** A native dialog: it traps the keyboard focus and closes with Escape. */
export function Dialog(props: { title: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={props.title}
      onCancel={(e) => {
        e.preventDefault();
        props.onClose();
      }}
    >
      <h2>{props.title}</h2>
      {props.children}
    </dialog>
  );
}

export function Confirm(props: {
  title: string;
  text: string;
  action: string;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog title={props.title} onClose={props.onClose}>
      <p>{props.text}</p>
      <div className="buttons">
        <button onClick={props.onClose}>Cancel</button>
        <button className="danger" onClick={props.onConfirm}>
          {props.action}
        </button>
      </div>
    </Dialog>
  );
}
